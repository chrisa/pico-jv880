use std::{env, error::Error, fs, path::PathBuf, process::Command};

fn run(c: &mut Command) -> Result<(), Box<dyn Error>> {
    eprintln!("{c:?}");
    let status = c.status()?;
    if !status.success() {
        return Err(format!("command failed with {status}").into());
    }
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<_> = env::args().skip(1).collect();
    if args
        .iter()
        .any(|a| !matches!(a.as_str(), "--build-only" | "--waveforms"))
    {
        return Err("usage: cargo run -- [--build-only] [--waveforms]".into());
    }
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .to_path_buf();
    env::set_current_dir(&root)?;
    fs::create_dir_all("out")?;
    let target = "thumbv8m.main-none-eabihf";
    let cargo = env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let wave = root.join("out/pico2-pcm-waveforms.bin");
    let pcm = root.join("out/pico2-pcm-pair-400.bin");
    let build = |features: &str, bin: &str, mhz: &str, mv: &str| {
        let mut c = Command::new(&cargo);
        c.args([
            "build",
            "--release",
            "-p",
            "jv880-firmware",
            "--target",
            target,
            "--no-default-features",
            "--features",
            features,
            "--bin",
            bin,
        ])
        .env("JV_SYS_HZ", format!("{mhz}000000"))
        .env("JV_CORE_MV", mv)
        .env("JV_MCU_CYCLES", "12")
        .env("JV_WAVE_OUT", &wave)
        .env("JV_PCM_BIN", &pcm);
        c
    };
    run(&mut build("pcm-async", "jv880-pcm-ram", "400", "1500"))?;
    let source = root.join(format!("target/{target}/release"));
    fs::copy(source.join("jv880-pcm-ram"), "out/pico2-pcm-pair-400.elf")?;
    run(Command::new("arm-none-eabi-objcopy")
        .args(["-O", "binary"])
        .arg(source.join("jv880-pcm-ram"))
        .arg(&pcm))?;
    let mhz = env::var("JV_H8_MHZ").unwrap_or("360".into());
    let mv = env::var("JV_H8_MV").unwrap_or("1300".into());
    run(&mut build("h8-boot,h8-midi", "jv880-h8-live", &mhz, &mv))?;
    let image = root.join(format!("out/pico2-h8-pair-{}-{mhz}.elf", "midi"));
    fs::copy(source.join("jv880-h8-live"), &image)?;
    if args.iter().any(|a| a == "--build-only") {
        return Ok(());
    }
    if args.iter().any(|a| a == "--waveforms") {
        run(&mut build(
            "flash-programmer",
            "jv880-programmer",
            "150",
            "1100",
        ))?;
        let programmer = source.join("jv880-programmer");
        let script = root.join("out/program-waveforms.gdb");
        // GDB's Python API streams the local file through H8 SRAM, so the
        // entire 4 MiB waveform image never needs to fit on the H8 board.
        let done = root.join("out/flash-verified");
        let _ = fs::remove_file(&done);
        fs::write(&script, format!(
            "set pagination off\nset confirm off\nhbreak flash_ready\nhbreak flash_failed\nmonitor reset halt\npython\nimport gdb\nf = open({:?}, 'rb')\ndef wait_block(expected):\n    while True:\n        gdb.execute('continue')\n        gdb.execute('set language c')\n        if 'flash_ready' not in gdb.execute('bt', to_string=True):\n            raise RuntimeError('H8 programmer failed')\n        if int(gdb.parse_and_eval('*(unsigned int*)&FLASH_COMPLETED')) == expected:\n            return\nfor offset in range(0, 4194304, 65536):\n    wait_block(offset // 65536)\n    if 'flash_ready' not in gdb.execute('bt', to_string=True):\n        raise RuntimeError('H8 programmer stopped unexpectedly')\n    gdb.selected_inferior().write_memory(int(gdb.parse_and_eval('&FLASH_BLOCK')), f.read(65536))\n    gdb.selected_inferior().write_memory(int(gdb.parse_and_eval('&FLASH_OFFSET')), offset.to_bytes(4, 'little'))\n    print('PCM flash block', offset // 65536 + 1, '/ 64', flush=True)\nwait_block(64)\nif 'flash_ready' not in gdb.execute('bt', to_string=True):\n    raise RuntimeError('PCM final verification failed')\nopen({:?}, 'w').write('verified')\nprint('PCM waveform flash verified', flush=True)\nend\ndetach\nquit\n", wave.to_string_lossy(), done.to_string_lossy()
        ))?;
        run(Command::new("probe-rs")
            .args(["download", "--chip", "RP235x"])
            .arg(&programmer))?;
        run(Command::new("probe-rs")
            .args([
                "gdb",
                "--chip",
                "RP235x",
                "--speed",
                "4000",
                "--gdb",
                "gdb-multiarch",
            ])
            .arg(&programmer)
            .args(["--", "-batch", "-x"])
            .arg(&script))?;
        if !done.exists() {
            return Err("PCM waveform programming did not complete".into());
        }
    }
    run(Command::new("probe-rs")
        .args(["run", "--chip", "RP235x", "--speed", "4000"])
        .arg(image))
}
