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

//! H8 controller CPU, memory map and emulated peripherals.

pub mod constants;
mod lcd;
mod mcu;
mod opcodes;
mod pcm_bus;
mod scheduler;
pub mod state;

pub use state::H8;

impl H8<'_> {
    /// ROM slices are borrowed, never copied into the writable emulated state.
    pub fn reset(&mut self, nvram: &[u8]) {
        assert_eq!(self.rom1.len(), 0x8000);
        assert_eq!(self.rom2.len(), 0x40000);
        assert_eq!(nvram.len(), 0x8000);
        self.clear_state();
        self.rom2_mask = 0x3ffff;
        self.nvram.copy_from_slice(nvram);
        self.cardram.copy_from_slice(nvram);
        self.SC55_Reset();
        self.frames = 0;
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

    /// Run the controller and advance its PCM bus at chip-step boundaries.
    /// Each step accounts for two 64 kHz internal PCM frames.
    pub fn run_frames(&mut self, frames: u32, cycles_per_instruction: u32) {
        assert!(cycles_per_instruction > 0);
        let end = self.frames + frames as u64;
        while self.frames < end {
            self.run_to_event(cycles_per_instruction);
            self.step_pcm();
        }
    }
}

#[cfg(feature = "trace")]
impl H8<'_> {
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
        let pcm = self.pcm_cycles < self.mcu.cycles;
        if pcm {
            self.step_pcm();
        }
        executed.map(|(before, pc)| {
            let flags = u8::from(before != pc) | (u8::from(io) << 1) | (u8::from(pcm) << 2);
            (pc, exit, len, flags)
        })
    }
}
