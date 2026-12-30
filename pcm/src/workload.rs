//! Live voice status.
use crate::Pcm;
pub fn active_masked_voices(em: &Pcm<'_>, mask: u32) -> u32 {
    let enabled = em.state.voice_mask & em.state.voice_mask_pending & mask;
    // The firmware enables idle slots too. Count enabled slots with nonzero
    // amplitude envelopes, rather than treating the enable mask as polyphony.
    (0..28)
        .filter(|&slot| {
            enabled & (1 << slot) != 0
                && em.state.ram2[slot][9] & 0x7fff != 0
                && em.state.ram2[slot][10] & 0x7fff != 0
        })
        .count() as u32
}
