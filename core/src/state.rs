/*
 * Copyright (C) 2021, 2024 nukeykt
 *
 *  Redistribution and use of this code or any derivative works are permitted
 *  provided that the following conditions are met:
 *
 *   - Redistributions may not be sold, nor may they be used in a commercial
 *     product or activity.
 *
 *   - Redistributions that are modified from the original source must include
 * the complete source code, including the source code for all components used
 * by a binary built from the modified sources. However, as a special exception,
 * the source code distributed need not include anything that is normally
 * distributed (in either source or binary form) with the major components
 * (compiler, kernel, and so on) of the operating system on which the executable
 * runs, unless that component itself accompanies the executable.
 *
 *   - Redistributions must reproduce the above copyright notice, this list of
 *     conditions and the following disclaimer in the documentation and/or other
 *     materials provided with the distribution.
 *
 *  THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS"
 *  AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE
 *  IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE
 *  ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT OWNER OR CONTRIBUTORS BE
 *  LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR
 *  CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF
 *  SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS
 *  INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN
 *  CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE)
 *  ARISING IN ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE
 *  POSSIBILITY OF SUCH DAMAGE.
 */
// PCM implementation also includes the 2026 refactoring by Gene J.B. (Sterr1).
// Initial translation from the local C++ core; see tools/port_core.py.
use crate::constants::*;
#[derive(Clone, Copy)]
pub struct CpuState {
    pub r: [u16; 8],
    pub pc: u16,
    pub sr: u16,
    pub cp: u8,
    pub dp: u8,
    pub ep: u8,
    pub tp: u8,
    pub br: u8,
    pub sleep: u8,
    pub ex_ignore: u8,
    pub exception_pending: i32,
    pub interrupt_pending: u32,
    pub trapa_pending: u16,
    pub cycles: u64,
}
impl CpuState {
    pub const ZERO: Self = Self {
        r: [0; 8],
        pc: 0,
        sr: 0,
        cp: 0,
        dp: 0,
        ep: 0,
        tp: 0,
        br: 0,
        sleep: 0,
        ex_ignore: 0,
        exception_pending: 0,
        interrupt_pending: 0,
        trapa_pending: 0,
        cycles: 0,
    };
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PcmState {
    pub ram1: [[u32; 8]; 32],
    pub ram2: [[u16; 16]; 32],
    pub select_channel: u32,
    pub voice_mask: u32,
    pub voice_mask_pending: u32,
    pub voice_mask_updating: u32,
    pub write_latch: u32,
    pub wave_read_address: u32,
    pub wave_byte_latch: u8,
    pub read_latch: u32,
    pub config_reg_3c: u8,
    pub config_reg_3d: u8,
    pub irq_channel: u32,
    pub irq_assert: u32,
    pub nfs: u32,
    pub tv_counter: u32,
    pub cycles: u64,
    pub eram: [u16; 16384],
    pub accum_l: i32,
    pub accum_r: i32,
    pub rcsum: [i32; 2],
}
impl PcmState {
    pub const ZERO: Self = Self {
        ram1: [[0; 8]; 32],
        ram2: [[0; 16]; 32],
        select_channel: 0,
        voice_mask: 0,
        voice_mask_pending: 0,
        voice_mask_updating: 0,
        write_latch: 0,
        wave_read_address: 0,
        wave_byte_latch: 0,
        read_latch: 0,
        config_reg_3c: 0,
        config_reg_3d: 0,
        irq_channel: 0,
        irq_assert: 0,
        nfs: 0,
        tv_counter: 0,
        cycles: 0,
        eram: [0; 16384],
        accum_l: 0,
        accum_r: 0,
        rcsum: [0; 2],
    };
}
#[derive(Clone, Copy)]
pub struct LcdState {
    pub LCD_DL: u32,
    pub LCD_N: u32,
    pub LCD_F: u32,
    pub LCD_D: u32,
    pub LCD_C: u32,
    pub LCD_B: u32,
    pub LCD_ID: u32,
    pub LCD_S: u32,
    pub LCD_DD_RAM: u32,
    pub LCD_AC: u32,
    pub LCD_CG_RAM: u32,
    pub LCD_RAM_MODE: u32,
    pub LCD_Data: [u8; 80],
    pub LCD_CG: [u8; 64],
    pub lcd_enable: u8,
}
impl LcdState {
    pub const ZERO: Self = Self {
        LCD_DL: 0,
        LCD_N: 0,
        LCD_F: 0,
        LCD_D: 0,
        LCD_C: 0,
        LCD_B: 0,
        LCD_ID: 0,
        LCD_S: 0,
        LCD_DD_RAM: 0,
        LCD_AC: 0,
        LCD_CG_RAM: 0,
        LCD_RAM_MODE: 0,
        LCD_Data: [0; 80],
        LCD_CG: [0; 64],
        lcd_enable: 0,
    };
}
// Keep the H8 registers, timers and operand scratch within immediate-offset
// load/store range on Thumb-2. The default Rust layout can put the large
// arrays first, requiring synthesized addresses on every instruction.
#[repr(C)]
pub struct Emulator<'a> {
    #[cfg(feature = "pcm-link")]
    pub(crate) pcm_link: Option<&'a mut dyn crate::pcm_link::PcmLink>,
    #[cfg(feature = "trace")]
    pub(crate) trace_fetches: u8,
    #[cfg(feature = "trace")]
    pub(crate) trace_io: bool,
    pub mcu: CpuState,
    pub rom1: &'a [u8],
    pub rom2: &'a [u8],
    pub waves: &'a [u8],
    pub frames: u64,
    /// Most recent chip step, two packed signed 16-bit stereo frames.
    #[cfg(feature = "pcm-output")]
    pub output: [u32; 2],
    pub checksum: u32,
    pub traps: u32,
    pub unknown_accesses: u32,
    pub mcu_button_pressed: u32,
    pub rom2_mask: i32,
    pub ga_int: [i32; 8],
    pub ga_int_enable: i32,
    pub ga_int_trigger: i32,
    pub ga_lcd_counter: i32,
    pub dev_register: [u8; 128],
    pub io_sd: u8,
    pub jv880_led_state: u16,
    pub adf_rd: i32,
    pub analog_end_time: u64,
    pub ssr_rd: i32,
    pub midi_ready: bool,
    pub uart_write_ptr: u32,
    pub uart_read_ptr: u32,
    pub uart_rx_byte: u8,
    pub uart_rx_delay: u64,
    pub uart_tx_delay: u64,
    pub operand_type: u32,
    pub operand_ea: u16,
    pub operand_ep: u8,
    pub operand_size: u8,
    pub operand_reg: u8,
    pub operand_status: u8,
    pub operand_data: u16,
    pub opcode_extended: u8,
    pub(crate) deferred_ticks: Option<u16>,
    pub timer_tempreg: u8,
    pub timer8_enabled: bool,
    pub timer8_cmiea: bool,
    pub timer8_cmfa: bool,
    pub timer8_cmfa_read: bool,
    pub timer8_tcora: u8,
    pub timer8_tcnt: u8,
    pub timer0_ocra: u16,
    pub timer1_ocra: u16,
    pub timer2_ocra: u16,
    pub timer0_frc: u16,
    pub timer1_frc: u16,
    pub timer2_frc: u16,
    pub timer0_ocfa: bool,
    pub timer1_ocfa: bool,
    pub timer2_ocfa: bool,
    pub timer0_ocfa_read: bool,
    pub timer1_ocfa_read: bool,
    pub timer2_ocfa_read: bool,
    pub timer0_ociea: bool,
    pub timer1_ociea: bool,
    pub timer2_ociea: bool,
    #[cfg(feature = "pcm-batched")]
    pub(crate) live: crate::pcm::LiveVoices,
    pub pcm: PcmState,
    pub lcd: LcdState,
    pub ram: [u8; 1024],
    pub sram: [u8; 32768],
    pub nvram: [u8; 32768],
    pub cardram: [u8; 32768],
    pub uart_buffer: [u8; 8192],
}
impl<'a> Emulator<'a> {
    pub const fn new(rom1: &'a [u8], rom2: &'a [u8], waves: &'a [u8]) -> Self {
        Self {
            #[cfg(feature = "pcm-link")]
            pcm_link: None,
            #[cfg(feature = "trace")]
            trace_fetches: 0,
            #[cfg(feature = "trace")]
            trace_io: false,
            mcu: CpuState::ZERO,
            #[cfg(feature = "pcm-batched")]
            live: crate::pcm::LiveVoices::EMPTY,
            pcm: PcmState::ZERO,
            lcd: LcdState::ZERO,
            rom1,
            rom2,
            waves,
            frames: 0,
            #[cfg(feature = "pcm-output")]
            output: [0; 2],
            checksum: 0,
            traps: 0,
            unknown_accesses: 0,
            mcu_button_pressed: 0,
            ram: [0; 1024],
            sram: [0; 32768],
            nvram: [0; 32768],
            cardram: [0; 32768],
            rom2_mask: 0,
            ga_int: [0; 8],
            ga_int_enable: 0,
            ga_int_trigger: 0,
            ga_lcd_counter: 0,
            dev_register: [0; 128],
            io_sd: 0,
            jv880_led_state: 0,
            adf_rd: 0,
            analog_end_time: 0,
            ssr_rd: 0,
            midi_ready: false,
            uart_write_ptr: 0,
            uart_read_ptr: 0,
            uart_buffer: [0; 8192],
            uart_rx_byte: 0,
            uart_rx_delay: 0,
            uart_tx_delay: 0,
            operand_type: 0,
            operand_ea: 0,
            operand_ep: 0,
            operand_size: 0,
            operand_reg: 0,
            operand_status: 0,
            operand_data: 0,
            opcode_extended: 0,
            deferred_ticks: None,
            timer_tempreg: 0,
            timer8_enabled: false,
            timer8_cmiea: false,
            timer8_cmfa: false,
            timer8_cmfa_read: false,
            timer8_tcora: 0,
            timer8_tcnt: 0,
            timer0_ocra: 0,
            timer1_ocra: 0,
            timer2_ocra: 0,
            timer0_frc: 0,
            timer1_frc: 0,
            timer2_frc: 0,
            timer0_ocfa: false,
            timer1_ocfa: false,
            timer2_ocfa: false,
            timer0_ocfa_read: false,
            timer1_ocfa_read: false,
            timer2_ocfa_read: false,
            timer0_ociea: false,
            timer1_ociea: false,
            timer2_ociea: false,
        }
    }
    pub fn clear_state(&mut self) {
        self.mcu = CpuState::ZERO;
        self.PCM_Reset();
        self.lcd = LcdState::ZERO;
        self.frames = 0;
        self.checksum = 0;
        self.traps = 0;
        self.unknown_accesses = 0;
        self.mcu_button_pressed = 0;
        self.ram = [0; 1024];
        self.sram = [0; 32768];
        self.nvram = [0; 32768];
        self.cardram = [0; 32768];
        self.rom2_mask = 0;
        self.ga_int = [0; 8];
        self.ga_int_enable = 0;
        self.ga_int_trigger = 0;
        self.ga_lcd_counter = 0;
        self.dev_register = [0; 128];
        self.io_sd = 0;
        self.jv880_led_state = 0;
        self.adf_rd = 0;
        self.analog_end_time = 0;
        self.ssr_rd = 0;
        self.midi_ready = false;
        self.uart_write_ptr = 0;
        self.uart_read_ptr = 0;
        self.uart_buffer = [0; 8192];
        self.uart_rx_byte = 0;
        self.uart_rx_delay = 0;
        self.uart_tx_delay = 0;
        self.operand_type = 0;
        self.operand_ea = 0;
        self.operand_ep = 0;
        self.operand_size = 0;
        self.operand_reg = 0;
        self.operand_status = 0;
        self.operand_data = 0;
        self.opcode_extended = 0;
        self.deferred_ticks = None;
        self.timer_tempreg = 0;
        self.timer8_enabled = false;
        self.timer8_cmiea = false;
        self.timer8_cmfa = false;
        self.timer8_cmfa_read = false;
        self.timer8_tcora = 0;
        self.timer8_tcnt = 0;
        self.timer0_ocra = 0;
        self.timer1_ocra = 0;
        self.timer2_ocra = 0;
        self.timer0_frc = 0;
        self.timer1_frc = 0;
        self.timer2_frc = 0;
        self.timer0_ocfa = false;
        self.timer1_ocfa = false;
        self.timer2_ocfa = false;
        self.timer0_ocfa_read = false;
        self.timer1_ocfa_read = false;
        self.timer2_ocfa_read = false;
        self.timer0_ociea = false;
        self.timer1_ociea = false;
        self.timer2_ociea = false;
    }
}
