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
pub const INT8_MIN: i32 = (-128i32);
pub const INT8_MAX: i32 = 127i32;
pub const INT16_MIN: i32 = (-32768i32);
pub const INT16_MAX: i32 = 32767i32;
pub const UINT16_MAX: i32 = 65535i32;
pub const UINT8_MAX: i32 = 255i32;
pub const lcd_width: i32 = 820i32;
pub const lcd_height: i32 = 100i32;
pub const AUDIO_BUFFER_SIZE: u32 = 4096u32;
pub const AUDIO_BUFFER_MASK: u32 = (AUDIO_BUFFER_SIZE).wrapping_sub(1u32);
pub const DEV_P1DDR: i32 = 0;
pub const DEV_P5DDR: i32 = 8;
pub const DEV_P6DDR: i32 = 9;
pub const DEV_P7DDR: i32 = 12;
pub const DEV_P7DR: i32 = 14;
pub const DEV_FRT1_TCR: i32 = 16;
pub const DEV_FRT1_TCSR: i32 = 17;
pub const DEV_FRT1_FRCH: i32 = 18;
pub const DEV_FRT1_FRCL: i32 = 19;
pub const DEV_FRT1_OCRAH: i32 = 20;
pub const DEV_FRT1_OCRAL: i32 = 21;
pub const DEV_FRT2_TCR: i32 = 32;
pub const DEV_FRT2_TCSR: i32 = 33;
pub const DEV_FRT2_FRCH: i32 = 34;
pub const DEV_FRT2_FRCL: i32 = 35;
pub const DEV_FRT2_OCRAH: i32 = 36;
pub const DEV_FRT2_OCRAL: i32 = 37;
pub const DEV_FRT3_TCR: i32 = 48;
pub const DEV_FRT3_TCSR: i32 = 49;
pub const DEV_FRT3_FRCH: i32 = 50;
pub const DEV_FRT3_FRCL: i32 = 51;
pub const DEV_FRT3_OCRAH: i32 = 52;
pub const DEV_FRT3_OCRAL: i32 = 53;
pub const DEV_PWM1_TCR: i32 = 64;
pub const DEV_PWM1_DTR: i32 = 65;
pub const DEV_PWM2_TCR: i32 = 68;
pub const DEV_PWM2_DTR: i32 = 69;
pub const DEV_PWM3_TCR: i32 = 72;
pub const DEV_PWM3_DTR: i32 = 73;
pub const DEV_TMR_TCR: i32 = 80;
pub const DEV_TMR_TCSR: i32 = 81;
pub const DEV_TMR_TCORA: i32 = 82;
pub const DEV_TMR_TCORB: i32 = 83;
pub const DEV_TMR_TCNT: i32 = 84;
pub const DEV_SMR: i32 = 88;
pub const DEV_BRR: i32 = 89;
pub const DEV_SCR: i32 = 90;
pub const DEV_TDR: i32 = 91;
pub const DEV_SSR: i32 = 92;
pub const DEV_RDR: i32 = 93;
pub const DEV_ADDRAH: i32 = 96;
pub const DEV_ADDRAL: i32 = 97;
pub const DEV_ADDRBH: i32 = 98;
pub const DEV_ADDRBL: i32 = 99;
pub const DEV_ADDRCH: i32 = 100;
pub const DEV_ADDRCL: i32 = 101;
pub const DEV_ADDRDH: i32 = 102;
pub const DEV_ADDRDL: i32 = 103;
pub const DEV_ADCSR: i32 = 104;
pub const DEV_IPRA: i32 = 112;
pub const DEV_IPRB: i32 = 113;
pub const DEV_IPRC: i32 = 114;
pub const DEV_IPRD: i32 = 115;
pub const DEV_DTEA: i32 = 116;
pub const DEV_DTEB: i32 = 117;
pub const DEV_DTEC: i32 = 118;
pub const DEV_DTED: i32 = 119;
pub const DEV_WCR: i32 = 120;
pub const DEV_RAME: i32 = 121;
pub const DEV_P1CR: i32 = 124;
pub const DEV_P9DDR: i32 = 126;
pub const DEV_P9DR: i32 = 127;
pub const sr_mask: u16 = (34575i32 as u16);
pub const STATUS_T: i32 = 32768;
pub const STATUS_N: i32 = 8;
pub const STATUS_Z: i32 = 4;
pub const STATUS_V: i32 = 2;
pub const STATUS_C: i32 = 1;
pub const STATUS_INT_MASK: i32 = 1792;
pub const VECTOR_RESET: i32 = 0;
pub const VECTOR_RESERVED1: i32 = 1;
pub const VECTOR_INVALID_INSTRUCTION: i32 = 2;
pub const VECTOR_DIVZERO: i32 = 3;
pub const VECTOR_TRAP: i32 = 4;
pub const VECTOR_RESERVED2: i32 = 5;
pub const VECTOR_RESERVED3: i32 = 6;
pub const VECTOR_RESERVED4: i32 = 7;
pub const VECTOR_ADDRESS_ERROR: i32 = 8;
pub const VECTOR_TRACE: i32 = 9;
pub const VECTOR_RESERVED5: i32 = 10;
pub const VECTOR_NMI: i32 = 11;
pub const VECTOR_RESERVED6: i32 = 12;
pub const VECTOR_RESERVED7: i32 = 13;
pub const VECTOR_RESERVED8: i32 = 14;
pub const VECTOR_RESERVED9: i32 = 15;
pub const VECTOR_TRAPA_0: i32 = 16;
pub const VECTOR_TRAPA_1: i32 = 17;
pub const VECTOR_TRAPA_2: i32 = 18;
pub const VECTOR_TRAPA_3: i32 = 19;
pub const VECTOR_TRAPA_4: i32 = 20;
pub const VECTOR_TRAPA_5: i32 = 21;
pub const VECTOR_TRAPA_6: i32 = 22;
pub const VECTOR_TRAPA_7: i32 = 23;
pub const VECTOR_TRAPA_8: i32 = 24;
pub const VECTOR_TRAPA_9: i32 = 25;
pub const VECTOR_TRAPA_A: i32 = 26;
pub const VECTOR_TRAPA_B: i32 = 27;
pub const VECTOR_TRAPA_C: i32 = 28;
pub const VECTOR_TRAPA_D: i32 = 29;
pub const VECTOR_TRAPA_E: i32 = 30;
pub const VECTOR_TRAPA_F: i32 = 31;
pub const VECTOR_IRQ0: i32 = 32;
pub const VECTOR_IRQ1: i32 = 33;
pub const VECTOR_INTERNAL_INTERRUPT_88: i32 = 34;
pub const VECTOR_INTERNAL_INTERRUPT_8C: i32 = 35;
pub const VECTOR_INTERNAL_INTERRUPT_90: i32 = 36;
pub const VECTOR_INTERNAL_INTERRUPT_94: i32 = 37;
pub const VECTOR_INTERNAL_INTERRUPT_98: i32 = 38;
pub const VECTOR_INTERNAL_INTERRUPT_9C: i32 = 39;
pub const VECTOR_INTERNAL_INTERRUPT_A0: i32 = 40;
pub const VECTOR_INTERNAL_INTERRUPT_A4: i32 = 41;
pub const VECTOR_INTERNAL_INTERRUPT_A8: i32 = 42;
pub const VECTOR_INTERNAL_INTERRUPT_AC: i32 = 43;
pub const VECTOR_INTERNAL_INTERRUPT_B0: i32 = 44;
pub const VECTOR_INTERNAL_INTERRUPT_B4: i32 = 45;
pub const VECTOR_INTERNAL_INTERRUPT_B8: i32 = 46;
pub const VECTOR_INTERNAL_INTERRUPT_BC: i32 = 47;
pub const VECTOR_INTERNAL_INTERRUPT_C0: i32 = 48;
pub const VECTOR_INTERNAL_INTERRUPT_C4: i32 = 49;
pub const VECTOR_INTERNAL_INTERRUPT_C8: i32 = 50;
pub const VECTOR_INTERNAL_INTERRUPT_CC: i32 = 51;
pub const VECTOR_INTERNAL_INTERRUPT_D0: i32 = 52;
pub const VECTOR_INTERNAL_INTERRUPT_D4: i32 = 53;
pub const VECTOR_INTERNAL_INTERRUPT_D8: i32 = 54;
pub const VECTOR_INTERNAL_INTERRUPT_DC: i32 = 55;
pub const VECTOR_INTERNAL_INTERRUPT_E0: i32 = 56;
pub const INTERRUPT_SOURCE_NMI: i32 = 0;
pub const INTERRUPT_SOURCE_IRQ0: i32 = 1;
pub const INTERRUPT_SOURCE_IRQ1: i32 = 2;
pub const INTERRUPT_SOURCE_FRT0_ICI: i32 = 3;
pub const INTERRUPT_SOURCE_FRT0_OCIA: i32 = 4;
pub const INTERRUPT_SOURCE_FRT0_OCIB: i32 = 5;
pub const INTERRUPT_SOURCE_FRT0_FOVI: i32 = 6;
pub const INTERRUPT_SOURCE_FRT1_ICI: i32 = 7;
pub const INTERRUPT_SOURCE_FRT1_OCIA: i32 = 8;
pub const INTERRUPT_SOURCE_FRT1_OCIB: i32 = 9;
pub const INTERRUPT_SOURCE_FRT1_FOVI: i32 = 10;
pub const INTERRUPT_SOURCE_FRT2_ICI: i32 = 11;
pub const INTERRUPT_SOURCE_FRT2_OCIA: i32 = 12;
pub const INTERRUPT_SOURCE_FRT2_OCIB: i32 = 13;
pub const INTERRUPT_SOURCE_FRT2_FOVI: i32 = 14;
pub const INTERRUPT_SOURCE_TIMER_CMIA: i32 = 15;
pub const INTERRUPT_SOURCE_TIMER_CMIB: i32 = 16;
pub const INTERRUPT_SOURCE_TIMER_OVI: i32 = 17;
pub const INTERRUPT_SOURCE_ANALOG: i32 = 18;
pub const INTERRUPT_SOURCE_UART_RX: i32 = 19;
pub const INTERRUPT_SOURCE_UART_TX: i32 = 20;
pub const INTERRUPT_SOURCE_MAX: i32 = 21;
pub const EXCEPTION_SOURCE_ADDRESS_ERROR: i32 = 0;
pub const EXCEPTION_SOURCE_INVALID_INSTRUCTION: i32 = 1;
pub const EXCEPTION_SOURCE_TRACE: i32 = 2;
pub const MCU_BUTTON_CURSOR_L: i32 = 0;
pub const MCU_BUTTON_CURSOR_R: i32 = 1;
pub const MCU_BUTTON_TONE_SELECT: i32 = 2;
pub const MCU_BUTTON_MUTE: i32 = 3;
pub const MCU_BUTTON_DATA: i32 = 4;
pub const MCU_BUTTON_MONITOR: i32 = 5;
pub const MCU_BUTTON_COMPARE: i32 = 6;
pub const MCU_BUTTON_ENTER: i32 = 7;
pub const MCU_BUTTON_UTILITY: i32 = 8;
pub const MCU_BUTTON_PREVIEW: i32 = 9;
pub const MCU_BUTTON_PATCH_PERFORM: i32 = 10;
pub const MCU_BUTTON_EDIT: i32 = 11;
pub const MCU_BUTTON_SYSTEM: i32 = 12;
pub const MCU_BUTTON_RHYTHM: i32 = 13;
pub const ANALOG_LEVEL_BATTERY: u32 = (672i32 as u32);
pub const ROM1_SIZE: i32 = 32768i32;
pub const ROM2_SIZE: i32 = 262144i32;
pub const RAM_SIZE: i32 = 1024i32;
pub const SRAM_SIZE: i32 = 32768i32;
pub const NVRAM_SIZE: i32 = 32768i32;
pub const CARDRAM_SIZE: i32 = 32768i32;
pub const EXP_SIZE: i32 = 8388608i32;
pub const ROMSM_SIZE: i32 = 4096i32;
pub const uart_buffer_size: u32 = (8192i32 as u32);
pub const GENERAL_DIRECT: i32 = 0;
pub const GENERAL_INDIRECT: i32 = 1;
pub const GENERAL_ABSOLUTE: i32 = 2;
pub const GENERAL_IMMEDIATE: i32 = 3;
pub const OPERAND_BYTE: i32 = 0;
pub const OPERAND_WORD: i32 = 1;
pub const INCREASE_NONE: i32 = 0;
pub const INCREASE_DECREASE: i32 = 1;
pub const INCREASE_INCREASE: i32 = 2;
