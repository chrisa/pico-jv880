mod stream;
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
    let pcm_features = if env::var_os("JV_PCM_WINDOW").is_some() {
        "pcm-async,pcm-window,pcm-m33-dsp"
    } else {
        "pcm-async,pcm-m33-dsp"
    };
    run(&mut build(pcm_features, "jv880-pcm-ram", "400", "1500"))?;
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
    if args.iter().any(|a| a == "--waveforms") {
        run(&mut build(
            "pcm-programmer",
            "jv880-pcm-programmer",
            "150",
            "1100",
        ))?;
        let worker = root.join("out/pico2-pcm-programmer.bin");
        run(Command::new("arm-none-eabi-objcopy")
            .args(["-O", "binary"])
            .arg(source.join("jv880-pcm-programmer"))
            .arg(&worker))?;
        let mut programmer_build = build("flash-programmer", "jv880-programmer", "150", "1100");
        programmer_build.env("JV_PCM_WORKER_BIN", &worker);
        run(&mut programmer_build)?;
        let programmer = source.join("jv880-programmer");
        if !args.iter().any(|a| a == "--build-only") {
            stream::program(&programmer, &wave)?;
        }
    }
    if args.iter().any(|a| a == "--build-only") {
        return Ok(());
    }
    run(Command::new("probe-rs")
        .args(["run", "--chip", "RP235x", "--speed", "4000"])
        .arg(image))
}
