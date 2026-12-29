use std::{env, fs, path::PathBuf};

#[cfg(feature = "pcm-picoem")]
#[path = "../bench/picoem/chord.rs"]
mod chord;

fn main() {
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let full = env::var_os("CARGO_FEATURE_FULL_ROM").is_some();
    let plus = env::var_os("CARGO_FEATURE_PICO_PLUS2").is_some();
    let ram_boot = env::var_os("CARGO_FEATURE_PCM_RAM").is_some();
    let pcm_programmer = env::var_os("CARGO_FEATURE_PCM_PROGRAMMER").is_some();
    let pico = env::var_os("CARGO_FEATURE_PICO2").is_some();
    assert!(
        plus != pico,
        "Select exactly one board: pico2 or pico-plus2"
    );
    assert!(
        !full || plus || ram_boot,
        "Full waveform ROMs require the Pico Plus 2's larger flash"
    );
    if pcm_programmer {
        // Worker code/data and stack cannot overlap its SWD transfer regions.
        let script = include_str!("link.x")
            .replace("} > RAM AT>FLASH", "} > RAM")
            .replace("INCLUDE memory.x", "INCLUDE pcm-programmer-memory.x");
        fs::write(out.join("pcm-programmer.x"), script).unwrap();
        fs::write(
            out.join("pcm-programmer-memory.x"),
            include_str!("pcm-programmer-memory.x"),
        )
        .unwrap();
        println!("cargo:rerun-if-changed=pcm-programmer-memory.x");
        println!("cargo:rustc-link-search={}", out.display());
        println!("cargo:rustc-link-arg-bin=jv880-pcm-programmer=-Tpcm-programmer.x");
        println!("cargo:rustc-link-arg-bin=jv880-pcm-programmer=--nmagic");
        println!("cargo:rerun-if-changed=link.x");
        return;
    }
    let romdir = env::var_os("JV_ROM_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap()).join("../roms")
        });
    let read = |name: &str, size: usize| {
        let path = romdir.join(name);
        println!("cargo:rerun-if-changed={}", path.display());
        let bytes =
            fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}; set JV_ROM_DIR", path.display()));
        assert_eq!(bytes.len(), size, "{}", path.display());
        bytes
    };
    let mut assets = String::new();
    for (name, file, size) in [
        ("ROM1", "jv880_rom1.bin", 0x8000),
        ("ROM2", "jv880_rom2.bin", 0x40000),
        ("NVRAM", "jv880_nvram.bin", 0x8000),
    ] {
        fs::write(out.join(file), read(file, size)).unwrap();
        assets += &format!("#[link_section = \".rom_assets\"]\nstatic {name}_DATA: [u8; {size}] = *include_bytes!(concat!(env!(\"OUT_DIR\"), \"/{file}\"));\npub static {name}: &[u8] = &{name}_DATA;\n");
    }
    let mut waves = Vec::new();
    if full {
        for file in ["jv880_waverom1.bin", "jv880_waverom2.bin"] {
            let raw = read(file, 0x200000);
            for i in 0..raw.len() {
                let mut address = i & !0xfffff;
                for (j, bit) in [
                    2, 0, 3, 4, 1, 9, 13, 10, 18, 17, 6, 15, 11, 16, 8, 5, 12, 7, 14, 19,
                ]
                .iter()
                .enumerate()
                {
                    address |= ((i >> j) & 1) << bit;
                }
                let mut byte = 0;
                for (j, bit) in [2, 0, 4, 5, 7, 6, 3, 1].iter().enumerate() {
                    byte |= ((raw[address] >> bit) & 1) << j;
                }
                waves.push(byte);
            }
        }
    } else {
        let mut rng = 0x1234_5678u32;
        for _ in 0..65536 {
            rng ^= rng << 13;
            rng ^= rng >> 17;
            rng ^= rng << 5;
            waves.push(rng as u8);
        }
    }
    fs::write(out.join("waves.bin"), &waves).unwrap();
    assets += &format!("#[link_section = \".rom_assets\"]\nstatic WAVE_DATA: [u8; {}] = *include_bytes!(concat!(env!(\"OUT_DIR\"), \"/waves.bin\"));\npub static WAVES: &[u8] = &WAVE_DATA;\n", waves.len());
    assets += &format!("pub const FULL_ROM: bool = {full};\n");
    let hz: u32 = env::var("JV_SYS_HZ")
        .unwrap_or("150000000".into())
        .parse()
        .unwrap();
    let mv: u32 = env::var("JV_CORE_MV")
        .unwrap_or("1100".into())
        .parse()
        .unwrap();
    let cycles: u32 = env::var("JV_MCU_CYCLES")
        .unwrap_or("12".into())
        .parse()
        .unwrap();
    assert!((150_000_000..=500_000_000).contains(&hz));
    assert!([1100, 1150, 1200, 1250, 1300, 1350, 1400, 1500, 1600].contains(&mv));
    assert!((1..=64).contains(&cycles));
    if ram_boot {
        #[cfg(feature = "pcm-picoem")]
        {
            println!("cargo:rerun-if-env-changed=JV_PCM_CHORD_NOTES");
            println!("cargo:rerun-if-env-changed=JV_PCM_RELEASE_MS");
            let pcm = chord::chord(&romdir, &waves);
            fs::write(out.join("chord.rs"), format!("{pcm:?}")).unwrap();
        }
        println!("cargo:rerun-if-env-changed=JV_PCM_SLOTS");
        let slots: usize = env::var("JV_PCM_SLOTS")
            .unwrap_or_else(|_| "12".into())
            .parse()
            .unwrap();
        assert!((1..=28).contains(&slots));
        if let Some(path) = env::var_os("JV_WAVE_OUT") {
            fs::write(path, &waves).unwrap();
        }
        println!("cargo:rerun-if-env-changed=JV_WAVE_OUT");
        let flash_hash = waves.iter().fold(0x811c9dc5u32, |hash, &byte| {
            (hash ^ u32::from(byte)).wrapping_mul(0x01000193)
        });
        fs::write(out.join("pcm_snapshot.rs"), format!("pub const PCM_SLOTS: usize = {slots};\npub const FLASH_HASH: u32 = {flash_hash};\npub const SYS_HZ: u32 = {hz};\npub const CORE_MV: u32 = {mv};\n")).unwrap();
        #[cfg(feature = "pcm-picoem")]
        println!("cargo:rustc-link-arg-bin=jv880-pcm-ram=--undefined=benchmark");
        let script = include_str!("link.x").replace("} > RAM AT>FLASH", "} > RAM");
        fs::write(
            out.join("pcm-ram.x"),
            script.replace("INCLUDE memory.x", "INCLUDE pcm-ram-memory.x"),
        )
        .unwrap();
        fs::write(
            out.join("pcm-ram-memory.x"),
            include_str!("pcm-ram-memory.x"),
        )
        .unwrap();
        println!("cargo:rerun-if-changed=pcm-ram-memory.x");
        println!("cargo:rustc-link-arg-bin=jv880-pcm-ram=-Tpcm-ram.x");
        println!("cargo:rustc-link-arg-bin=jv880-pcm-ram=--nmagic");
    }
    assets += &format!("pub const SYS_HZ: u32 = {hz};\npub const CORE_MV: u32 = {mv};\npub const MCU_CYCLES: u32 = {cycles};\n");
    fs::write(out.join("assets.rs"), assets).unwrap();
    let flash_k = if plus { 16 * 1024 } else { 4 * 1024 };
    fs::write(out.join("memory.x"), format!("MEMORY {{ FLASH : ORIGIN = 0x10000000, LENGTH = {flash_k}K\nRAM : ORIGIN = 0x20000000, LENGTH = 512K }}\n_stack_start = ORIGIN(RAM) + LENGTH(RAM);\n")).unwrap();
    fs::write(out.join("link.x"), include_str!("link.x")).unwrap();
    println!("cargo:rustc-link-search={}", out.display());
    for bin in ["jv880-h8-live", "jv880-programmer"] {
        println!("cargo:rustc-link-arg-bin={bin}=-Tlink.x");
        println!("cargo:rustc-link-arg-bin={bin}=--nmagic");
    }
    for var in ["JV_ROM_DIR", "JV_SYS_HZ", "JV_CORE_MV", "JV_MCU_CYCLES"] {
        println!("cargo:rerun-if-env-changed={var}");
    }
    println!("cargo:rerun-if-changed=link.x");
}
