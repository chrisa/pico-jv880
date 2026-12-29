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
    let build = |features: &str, bin: &str| {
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
        .env("JV_WAVE_OUT", &wave)
        .env("JV_PCM_BIN", &pcm);
        c
    };
    run(&mut build("pcm", "jv880-pcm-ram"))?;
    let source = root.join(format!("target/{target}/release"));
    fs::copy(source.join("jv880-pcm-ram"), "out/pico2-pcm-pair-400.elf")?;
    run(Command::new("arm-none-eabi-objcopy")
        .args(["-O", "binary"])
        .arg(source.join("jv880-pcm-ram"))
        .arg(&pcm))?;
    run(&mut build("h8", "jv880-h8-live"))?;
    let image = root.join("out/pico2-h8-pair-midi-360.elf");
    fs::copy(source.join("jv880-h8-live"), &image)?;
    if args.iter().any(|a| a == "--waveforms") {
        run(&mut build("pcm-programmer", "jv880-pcm-programmer"))?;
        let worker = root.join("out/pico2-pcm-programmer.bin");
        run(Command::new("arm-none-eabi-objcopy")
            .args(["-O", "binary"])
            .arg(source.join("jv880-pcm-programmer"))
            .arg(&worker))?;
        let mut programmer_build = build("flash-programmer", "jv880-programmer");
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
