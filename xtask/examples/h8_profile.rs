//! Sample the running H8 core through DWT PCSR without halting either core.
//! Usage: cargo run -p jv880 --example h8_profile -- ELF SECONDS OUTPUT.csv [CORE]
use object::{Object, ObjectSymbol};
use probe_rs::{MemoryInterface, Session, SessionConfig};
use std::{collections::BTreeMap, error::Error, fs, io::Write, time::Instant};
fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if !(3..=4).contains(&args.len()) {
        return Err("usage: h8_profile ELF SECONDS OUTPUT.csv [CORE]".into());
    }
    let seconds: f64 = args[1].parse()?;
    if !seconds.is_finite() || seconds <= 0.0 {
        return Err("sampling duration must be positive and finite".into());
    }
    let id: usize = args.get(3).map_or(Ok(1), |s| s.parse())?;
    if id > 1 {
        return Err("core must be 0 or 1".into());
    }
    let bytes = fs::read(&args[0])?;
    let elf = object::File::parse(&*bytes)?;
    let mut symbols: Vec<_> = elf
        .symbols()
        .filter(|s| s.kind() == object::SymbolKind::Text && s.size() != 0)
        .map(|s| {
            (
                s.address() as u32 & !1,
                s.size() as u32,
                s.name().unwrap_or("?").to_owned(),
            )
        })
        .collect();
    // The project already uses ARM binutils. Prefer their readable Rust
    // symbol names, with the ELF names as a fallback.
    if let Ok(output) = std::process::Command::new("arm-none-eabi-nm")
        .args(["-nC", &args[0]])
        .output()
    {
        if output.status.success() {
            let names: BTreeMap<u32, String> = String::from_utf8_lossy(&output.stdout)
                .lines()
                .filter_map(|line| {
                    let mut fields = line.split_whitespace();
                    let address = u32::from_str_radix(fields.next()?, 16).ok()? & !1;
                    fields.next()?;
                    Some((address, fields.collect::<Vec<_>>().join(" ")))
                })
                .collect();
            for (address, _, name) in &mut symbols {
                if let Some(pretty) = names.get(address) {
                    *name = pretty.clone();
                }
            }
        }
    }
    symbols.sort_by_key(|s| s.0);
    let mut session = Session::auto_attach(
        "RP235x",
        SessionConfig {
            speed: Some(4000),
            ..Default::default()
        },
    )?;
    let mut core = session.core(id)?;
    let demcr = core.read_word_32(0xe000_edfc)?;
    core.write_word_32(0xe000_edfc, demcr | (1 << 24))?;
    eprintln!(
        "DWT CTRL={:#010x}, sampling core {id} PCSR",
        core.read_word_32(0xe000_1000)?
    );
    let started = Instant::now();
    let mut counts = BTreeMap::<u32, u64>::new();
    while started.elapsed().as_secs_f64() < seconds {
        let pc = core.read_word_32(0xe000_101c)? & !1;
        *counts.entry(pc).or_default() += 1;
    }
    let total: u64 = counts.values().sum();
    let valid: u64 = counts
        .iter()
        .filter(|(pc, _)| **pc >= 0x20000000 && **pc < 0x20082000)
        .map(|(_, n)| n)
        .sum();
    core.write_word_32(0xe000_edfc, demcr)?;
    eprintln!("{total} samples, {valid} in SRAM");
    let mut csv = fs::File::create(&args[2])?;
    writeln!(csv, "pc,samples,function")?;
    let mut totals = BTreeMap::<String, u64>::new();
    for (pc, n) in counts {
        let name = symbols
            .iter()
            .rev()
            .find(|(a, size, _)| pc >= *a && pc < a + size)
            .map_or("unknown", |s| s.2.as_str());
        writeln!(csv, "{pc:08x},{n},\"{}\"", name.replace('"', "\"\""))?;
        *totals.entry(name.to_string()).or_default() += n;
    }
    let mut ranked: Vec<_> = totals.into_iter().collect();
    ranked.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
    for (name, n) in ranked.into_iter().take(25) {
        println!("{:6.2}% {n:7} {name}", 100. * n as f64 / total as f64);
    }
    Ok(())
}
