#![no_std]
// The register-level translation retains the original names and integer promotions.
#![allow(
    non_snake_case,
    non_upper_case_globals,
    unused_mut,
    unused_variables,
    unused_imports,
    unused_assignments,
    unused_parens,
    unused_labels,
    unused_braces,
    dead_code
)]

//! PCM synthesis, register interface and waveform rendering.

mod constants;
mod link;
mod pcm;
mod pcm_helpers;
pub mod state;
mod wave_window;
pub mod workload;

pub use link::{serve, LocalPcm};
pub use pcm::PcmVoiceBatch;
pub use state::PcmState;

/// PCM chip state and renderer, independent of the controller and hardware.
pub struct Pcm<'a> {
    pub state: PcmState,
    pub waves: &'a [u8],
    pub frames: u64,
    /// Most recent chip step: two packed signed 16-bit stereo frames.
    pub output: [u32; 2],
    pub checksum: u32,
    pub(crate) live: pcm::LiveVoices,
}

impl<'a> Pcm<'a> {
    pub const fn new(waves: &'a [u8]) -> Self {
        Self {
            state: PcmState::ZERO,
            waves,
            frames: 0,
            output: [0; 2],
            checksum: 0,
            live: pcm::LiveVoices::EMPTY,
        }
    }

    pub fn irq(&self) -> bool {
        self.state.irq_assert != 0
    }
}

impl Pcm<'_> {
    #[inline]
    pub fn PCM_ReadROM(&self, address: u32) -> u8 {
        read_wave(self.waves, address)
    }

    #[inline]
    fn post_sample(&mut self, sample: [i32; 2]) {
        let left = (sample[0] >> 16).clamp(-32768, 32767) as i16;
        let right = (sample[1] >> 16).clamp(-32768, 32767) as i16;
        self.checksum = self.checksum.rotate_left(5) ^ left as u16 as u32;
        self.checksum = self.checksum.rotate_left(5) ^ right as u16 as u32;

        {
            self.output[self.frames as usize & 1] =
                (u32::from(left as u16) << 16) | u32::from(right as u16);
        }
        self.frames += 1;
    }
}

#[inline]
fn read_wave(waves: &[u8], address: u32) -> u8 {
    // Banks 0 and 1 are the base 4 MiB ROMs. No expansion or PCM card.
    if ((address >> 21) & 7) < 2 {
        waves[address as usize & (waves.len() - 1)]
    } else {
        0
    }
}

/// Simulator phase markers. Enabled only for instrumented builds.
#[cfg(feature = "pcm-profile")]
#[no_mangle]
pub static PCM_TRACE: [core::sync::atomic::AtomicU32; 2] = [
    core::sync::atomic::AtomicU32::new(0),
    core::sync::atomic::AtomicU32::new(0),
];

#[cfg(feature = "pcm-profile")]
#[inline(always)]
pub fn pcm_trace_stage(core: usize, stage: u32) {
    PCM_TRACE[core].store(stage, core::sync::atomic::Ordering::Relaxed);
}
