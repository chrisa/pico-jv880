//! Direct SWD memory streaming; H8 runs throughout the data transfer.
use object::{Object, ObjectSymbol};
use probe_rs::{
    flashing::{download_file_with_options, DownloadOptions, Format},
    Core, MemoryInterface, Session, SessionConfig,
};
use std::{
    error::Error,
    fs,
    path::Path,
    thread,
    time::{Duration, Instant},
};
#[path = "../../firmware/src/flash_protocol.rs"]
mod protocol;
use protocol::*;

type Result<T> = std::result::Result<T, Box<dyn Error>>;

fn mailbox_address(elf: &[u8]) -> Result<u64> {
    let file = object::File::parse(elf)?;
    let symbol = file
        .symbols()
        .find(|s| s.name() == Ok("FLASH_MAILBOX") && s.is_definition())
        .ok_or("programmer ELF has no FLASH_MAILBOX symbol")?;
    let address = symbol.address();
    if address % 4 != 0
        || address < 0x2000_0000
        || address + symbol.size() > 0x2008_0000
        || symbol.size() != (MAILBOX_WORDS * 4) as u64
    {
        return Err("programmer mailbox does not fit H8 SRAM or has the wrong size".into());
    }
    Ok(address)
}
fn addr(base: u64, word: usize) -> u64 {
    base + (word * 4) as u64
}
fn failure(header: &[u32]) -> String {
    let stage = match header[STAGE] {
        STAGE_INIT => "H8 initialization",
        STAGE_CONNECT => "PCM SWD connection",
        STAGE_WORKER => "PCM worker startup",
        STAGE_HOST => "waiting for host data",
        STAGE_UPLOAD => "H8 → PCM transfer",
        STAGE_FLASH => "PCM erase/program/verify",
        _ => "unknown stage",
    };
    let error = match header[ERROR] {
        ERR_PANIC => "firmware panic (see RTT)",
        ERR_TIMEOUT => "timeout",
        ERR_COMMAND => "invalid block command",
        ERR_CRC => "transfer CRC mismatch",
        ERR_VERIFY => "flash readback mismatch",
        ERR_WORKER => "unexpected worker state",
        _ => "unknown error",
    };
    format!(
        "{stage}: {error}, flash offset {:#08x}, detail {:#010x}, completed {} blocks",
        header[OFFSET], header[DETAIL], header[COMPLETED]
    )
}
fn read_controls(core: &mut Core<'_>, base: u64) -> Result<[u32; CONTROL_WORDS]> {
    let mut words = [0; CONTROL_WORDS];
    core.read_32(base, &mut words)?;
    if words[MAGIC] != MAGIC_VALUE {
        return Err("H8 mailbox disappeared (unexpected reset or wrong image)".into());
    }
    if words[STATUS] == FAILED {
        return Err(failure(&words).into());
    }
    if core.core_halted()? {
        return Err("H8 halted unexpectedly while streaming".into());
    }
    Ok(words)
}

fn stream(session: &mut Session, base: u64, bytes: &[u8]) -> Result<()> {
    let mut core = session.core(0)?;
    let startup = Instant::now();
    loop {
        // BSS may still be initializing before MAGIC appears.
        let mut header = [0; HEADER_WORDS];
        core.read_32(base, &mut header)?;
        if header[MAGIC] == MAGIC_VALUE {
            if header[STATUS] == FAILED {
                return Err(failure(&header).into());
            }
            if header[STATUS] == RUNNING {
                break;
            }
        }
        if core.core_halted()? {
            return Err("H8 halted during programmer startup".into());
        }
        if startup.elapsed() > Duration::from_secs(20) {
            return Err(format!("H8/PCM startup timed out; mailbox {header:08x?}").into());
        }
        thread::sleep(Duration::from_millis(10));
    }
    eprintln!(
        "PCM worker ready in {:.2}s; streaming {} KiB through H8",
        startup.elapsed().as_secs_f64(),
        bytes.len() / 1024
    );
    let started = Instant::now();
    let mut last_progress = Instant::now();
    let mut queued = 0;
    let mut completed = 0;
    let mut inflight = [None; SLOTS];
    let mut host_seconds = 0.0;
    let mut upload_us = 0u64;
    let mut flash_us = 0u64;
    let mut erase_us = 0u64;
    let mut program_us = 0u64;
    let mut verify_us = 0u64;
    loop {
        let words = read_controls(&mut core, base)?;
        for (index, pending) in inflight.iter_mut().enumerate() {
            let slot = slot(index);
            if let Some(sequence) = *pending {
                if words[slot + SLOT_STATE] == DONE {
                    if words[slot + SLOT_SEQUENCE] != sequence as u32
                        || words[slot + SLOT_ERROR] != 0
                    {
                        return Err(format!("invalid completion for block {sequence}").into());
                    }
                    upload_us += u64::from(words[slot + SLOT_UPLOAD_US]);
                    flash_us += u64::from(words[slot + SLOT_FLASH_US]);
                    erase_us += u64::from(words[slot + SLOT_ERASE_US]);
                    program_us += u64::from(words[slot + SLOT_PROGRAM_US]);
                    verify_us += u64::from(words[slot + SLOT_VERIFY_US]);
                    core.write_word_32(addr(base, slot + SLOT_STATE), FREE)?;
                    core.flush()?;
                    *pending = None;
                    completed += 1;
                    last_progress = Instant::now();
                    eprintln!(
                        "PCM verified {completed}/{BLOCKS} ({:.1}s)",
                        started.elapsed().as_secs_f64()
                    );
                }
            }
        }
        if completed == BLOCKS && words[STATUS] == FINISHED {
            if words[COMPLETED] != BLOCKS as u32 {
                return Err("H8 finished with an incorrect verified block count".into());
            }
            break;
        }
        if words[STATUS] == FINISHED && queued != BLOCKS {
            return Err("H8 finished before all data was queued".into());
        }
        while queued < BLOCKS {
            let index = queued % SLOTS;
            if inflight[index].is_some() {
                break;
            }
            let slot = slot(index);
            let start = queued * BLOCK_BYTES;
            let block = &bytes[start..start + BLOCK_BYTES];
            let data: Vec<u32> = block
                .chunks_exact(4)
                .map(|b| u32::from_le_bytes(b.try_into().unwrap()))
                .collect();
            let transfer = Instant::now();
            core.write_32(addr(base, buffer(index)), &data)?;
            let mut descriptor = [0; SLOT_WORDS - 1];
            descriptor[SLOT_SEQUENCE - 1] = queued as u32;
            descriptor[SLOT_OFFSET - 1] = start as u32;
            descriptor[SLOT_LENGTH - 1] = BLOCK_BYTES as u32;
            descriptor[SLOT_CRC - 1] = crc32(block);
            core.write_32(addr(base, slot + 1), &descriptor)?;
            core.flush()?; // Complete data/descriptor writes before ownership transfer.
            core.write_word_32(addr(base, slot + SLOT_STATE), READY)?;
            core.flush()?;
            host_seconds += transfer.elapsed().as_secs_f64();
            inflight[index] = Some(queued);
            queued += 1;
        }
        if last_progress.elapsed() > Duration::from_secs(45) {
            return Err(format!("no verified block for 45s; {}", failure(&words)).into());
        }
        thread::sleep(Duration::from_millis(5));
    }
    let elapsed = started.elapsed().as_secs_f64();
    eprintln!(
        "PCM waveform flash verified: {:.2}s, {:.1} KiB/s",
        elapsed,
        bytes.len() as f64 / 1024.0 / elapsed
    );
    eprintln!("Stage totals (overlap): host → H8 {host_seconds:.2}s, H8 → PCM {:.2}s, flash worker {:.2}s (erase {:.2}s, program {:.2}s, verify {:.2}s)",
        upload_us as f64 / 1e6, flash_us as f64 / 1e6, erase_us as f64 / 1e6, program_us as f64 / 1e6, verify_us as f64 / 1e6);
    Ok(())
}

pub fn program(programmer: &Path, waveforms: &Path) -> Result<()> {
    let bytes = fs::read(waveforms)?;
    if bytes.len() != FLASH_BYTES {
        return Err(format!("expected {FLASH_BYTES} waveform bytes, got {}", bytes.len()).into());
    }
    let base = mailbox_address(&fs::read(programmer)?)?;
    let mut session = Session::auto_attach(
        "RP235x",
        SessionConfig {
            speed: Some(4000),
            ..Default::default()
        },
    )?;
    eprintln!("Loading H8 flash programmer (mailbox at {base:#010x})");
    let mut options = DownloadOptions::default();
    options.verify = true;
    download_file_with_options(
        &mut session,
        programmer,
        Format::Elf(Default::default()),
        options,
    )?;
    {
        let mut core = session.core(0)?;
        core.reset_and_halt(Duration::from_secs(2))?;
        core.clear_all_hw_breakpoints()?;
        // A reset doesn't clear SRAM; avoid interpreting stale completion.
        core.write_32(base, &[0; CONTROL_WORDS])?;
        core.flush()?;
        core.run()?;
    }
    let result = stream(&mut session, base, &bytes);
    if result.is_err() {
        // Keep the useful panic text without requiring an RTT/GDB subprocess.
        if let Ok(mut core) = session.core(0) {
            if let Ok(mut rtt) = probe_rs::rtt::Rtt::attach(&mut core) {
                let mut text = [0u8; 4096];
                for channel in rtt.up_channels() {
                    if let Ok(n) = channel.read(&mut core, &mut text) {
                        eprint!("{}", String::from_utf8_lossy(&text[..n]));
                    }
                }
            }
        }
    }
    result
}
