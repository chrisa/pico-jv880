use jv880_core::Emulator;

// A PcmState snapshot excludes the live renderer's cached pitches and coefficients.
// Replay the pitch and pan/send commits, preserving the chip's bus latches.
pub fn live_registers(em: &mut Emulator<'_>) {
    let channel = em.pcm.select_channel;
    let latch = em.pcm.write_latch;
    for slot in 0..32 {
        em.pcm.select_channel = slot as u32;
        for index in 0..=if slot < 28 { 2 } else { 0 } {
            let value = em.pcm.ram2[slot][index];
            let address = 0x10 + 2 * index as u32;
            em.PCM_Write(address, (value >> 8) as u8);
            em.PCM_Write(address + 1, value as u8);
        }
    }
    em.pcm.select_channel = channel;
    em.pcm.write_latch = latch;
}
