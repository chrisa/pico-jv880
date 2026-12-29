#![no_std]
// The register-level translation keeps the original names and integer promotions
// to make comparison with src/emulator straightforward.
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

pub mod constants;

mod lcd;
mod mcu;
mod opcodes;
mod pcm;
#[cfg(feature = "pcm-link")]
pub mod pcm_link;
mod scheduler;
#[cfg(feature = "pcm-batched")]
pub use pcm::PcmVoiceBatch;
mod pcm_helpers;
#[cfg(feature = "pcm-window")]
mod wave_window;

pub mod state;
pub mod workload;

pub use state::Emulator;

impl Emulator<'_> {
    /// ROM slices are borrowed, never copied into the writable emulated state.
    pub fn reset(&mut self, nvram: &[u8]) {
        assert_eq!(self.rom1.len(), 0x8000);
        assert_eq!(self.rom2.len(), 0x40000);
        assert_eq!(nvram.len(), 0x8000);
        assert!(!self.waves.is_empty() && self.waves.len().is_power_of_two());
        self.clear_state();
        self.rom2_mask = 0x3ffff;
        self.nvram.copy_from_slice(nvram);
        self.cardram.copy_from_slice(nvram);
        self.SC55_Reset();
        self.frames = 0;
        self.checksum = 0;
        self.traps = 0;
        self.unknown_accesses = 0;
    }

    #[inline]
    fn read_rom2(&self, address: usize) -> u8 {
        // Original MCU_PatchROM: skip the intro without a 256 KiB RAM copy.
        if address == 0x318f7 {
            0x19
        } else {
            self.rom2[address]
        }
    }

    #[inline]
    fn MCU_GetAddress(&self, page: u8, address: u16) -> u32 {
        ((page as u32) << 16) | address as u32
    }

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
        #[cfg(feature = "pcm-output")]
        {
            self.output[self.frames as usize & 1] =
                (u32::from(left as u16) << 16) | u32::from(right as u16);
        }
        self.frames += 1;
    }

    /// Execute one CPU instruction (or sleeping time slice) and peripherals.
    #[inline]
    pub fn cpu_step(&mut self, cycles_per_instruction: u32) {
        self.step_instruction();
        self.tick_peripherals(cycles_per_instruction);
    }

    #[inline]
    fn step_instruction(&mut self) -> Option<(u32, u32)> {
        let before = (u32::from(self.mcu.cp) << 16) | u32::from(self.mcu.pc);
        if self.mcu.ex_ignore != 0 {
            self.mcu.ex_ignore = 0;
        } else if self.mcu.interrupt_pending != 0 || self.mcu.trapa_pending != 0 {
            self.MCU_Interrupt_Handle();
        }
        if self.mcu.sleep != 0 {
            return None;
        }
        let pc = (u32::from(self.mcu.cp) << 16) | u32::from(self.mcu.pc);
        self.MCU_ReadInstruction();
        Some((before, pc))
    }

    #[inline]
    fn tick_peripherals(&mut self, cycles_per_instruction: u32) {
        self.mcu.cycles += cycles_per_instruction as u64;
        self.TIMER_Clock(self.mcu.cycles);
        self.MCU_UpdateUART_RX();
        self.MCU_UpdateUART_TX();
        self.MCU_UpdateAnalog(self.mcu.cycles);
    }

    /// CPU and PCM execute sequentially on the calling core, without locks.
    /// PCM internally generates two 64 kHz frames per 625 emulated cycles.
    pub fn run_frames(&mut self, frames: u32, cycles_per_instruction: u32) {
        assert!(cycles_per_instruction > 0);
        let end = self.frames + frames as u64;
        while self.frames < end {
            self.run_to_event(cycles_per_instruction);
            if self.pcm.cycles < self.mcu.cycles {
                #[cfg(feature = "pcm-link")]
                if self.remote_pcm_step() {
                    continue;
                }
                self.PCM_Update(self.mcu.cycles);
            }
        }
    }
}

#[cfg(feature = "trace")]
impl Emulator<'_> {
    /// The fetch PC is captured after interrupt handling, with the full code page.
    /// Returns (entry PC, exit PC, bytes fetched, boundary flags) for an instruction.
    pub fn trace_step(&mut self, cycles: u32) -> Option<(u32, u32, u8, u8)> {
        self.trace_fetches = 0;
        self.trace_io = false;
        let executed = self.step_instruction();
        let exit = (u32::from(self.mcu.cp) << 16) | u32::from(self.mcu.pc);
        let len = self.trace_fetches;
        let io = self.trace_io;
        self.tick_peripherals(cycles);
        let pcm = self.pcm.cycles < self.mcu.cycles;
        if pcm {
            self.PCM_Update(self.mcu.cycles);
        }
        executed.map(|(before, pc)| {
            let flags = u8::from(before != pc) | (u8::from(io) << 1) | (u8::from(pcm) << 2);
            (pc, exit, len, flags)
        })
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
