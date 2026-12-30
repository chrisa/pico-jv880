use jv880_h8::H8;
use jv880_pcm::{workload::active_masked_voices, LocalPcm, PcmState};
use std::{fs, path::Path};

pub fn notes() -> usize {
    let count = std::env::var("JV_PCM_CHORD_NOTES")
        .unwrap_or_else(|_| "4".into())
        .parse()
        .unwrap();
    assert!((4..=7).contains(&count), "expected 4 to 7 notes");
    count
}

pub fn chord(roms: &Path, waves: &[u8]) -> PcmState {
    let read = |name| fs::read(roms.join(name)).unwrap();
    let rom1 = read("jv880_rom1.bin");
    let rom2 = read("jv880_rom2.bin");
    let mut bus = LocalPcm::new(waves);
    let mut em = H8::new(&rom1, &rom2);
    em.attach_pcm_link(&mut bus);
    em.reset(&read("jv880_nvram.bin"));
    em.run_frames(128_000, 12);
    assert!(em.midi_ready);
    let count = notes();
    let notes = [48, 52, 55, 59, 62, 65, 69];
    for &note in &notes[..count] {
        for byte in [0x90, note, 40] {
            em.MCU_PostUART(byte);
        }
    }
    if let Ok(ms) = std::env::var("JV_PCM_RELEASE_MS") {
        // Match the 1.5 s hardware hold. Each PCM step emits two 64 kHz frames.
        em.run_frames(96_000, 12);
        for &note in &notes[..count] {
            for byte in [0x80, note, 0] {
                em.MCU_PostUART(byte);
            }
        }
        let ms = ms.parse::<u32>().expect("release time in milliseconds");
        em.run_frames(ms.checked_mul(64).unwrap(), 12);
    } else {
        em.run_frames(8192, 12);
    }
    assert_eq!(em.traps, 0);
    drop(em);
    assert_eq!(active_masked_voices(&bus.pcm, !0), count as u32 * 4);
    bus.pcm.state
}
