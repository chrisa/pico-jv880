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
use crate::pcm_helpers::*;
use crate::{constants::*, state::*};
impl Emulator<'_> {
    // Almost all held-note execution is in ROM1. Keep the paged ROM2
    // mapping and intro patch out of the common instruction fetch.
    #[cold]
    #[inline(never)]
    fn fetch_rom2(&self, pc: u16) -> u8 {
        let address = (u32::from(self.mcu.cp) << 16) | u32::from(pc);
        self.read_rom2((address & self.rom2_mask as u32) as usize)
    }

    #[inline(always)]
    pub fn MCU_ReadCodeAdvance(&mut self) -> u8 {
        #[cfg(feature = "trace")]
        {
            self.trace_fetches += 1;
        }
        let pc = self.mcu.pc;
        let byte = if self.mcu.cp == 0 {
            self.rom1[pc as usize]
        } else {
            self.fetch_rom2(pc)
        };
        self.mcu.pc = pc.wrapping_add(1);
        byte
    }
    #[inline]
    pub fn MCU_SetRegisterByte(&mut self, mut reg: u8, mut val: u8) {
        self.mcu.r[reg as usize] = (val as u16);
    }
    #[inline]
    pub fn MCU_GetVectorAddress(&mut self, mut vector: u32) -> u32 {
        return self.MCU_Read32((vector).wrapping_mul((4i32 as u32)));
    }
    #[inline]
    pub fn MCU_GetPageForRegister(&mut self, mut reg: u32) -> u32 {
        if (reg >= (6i32 as u32)) {
            return (self.mcu.tp as u32);
        } else {
            if (reg >= (4i32 as u32)) {
                return (self.mcu.ep as u32);
            }
        }
        return (self.mcu.dp as u32);
    }
    #[inline]
    pub fn MCU_ControlRegisterWrite(&mut self, mut reg: u32, mut siz: u32, mut data: u32) {
        if (siz != 0) {
            if (reg == (0i32 as u32)) {
                self.mcu.sr = (data as u16);
                self.mcu.sr = (((self.mcu.sr as i32) & (sr_mask as i32)) as u16);
            } else {
                if (reg == (5i32 as u32)) {
                    self.mcu.dp = ((data & (255i32 as u32)) as u8);
                } else {
                    if (reg == (4i32 as u32)) {
                        self.mcu.ep = ((data & (255i32 as u32)) as u8);
                    } else {
                        if (reg == (3i32 as u32)) {
                            self.mcu.br = ((data & (255i32 as u32)) as u8);
                        } else {
                            self.MCU_ErrorTrap();
                            self.SC55_Reset();
                        }
                    }
                }
            }
        } else {
            if (reg == (1i32 as u32)) {
                self.mcu.sr = (((self.mcu.sr as i32) & !255i32) as u16);
                self.mcu.sr = (((self.mcu.sr as u32) | (data & (255i32 as u32))) as u16);
                self.mcu.sr = (((self.mcu.sr as i32) & (sr_mask as i32)) as u16);
            } else {
                if (reg == (3i32 as u32)) {
                    self.mcu.br = (data as u8);
                } else {
                    if (reg == (4i32 as u32)) {
                        self.mcu.ep = (data as u8);
                    } else {
                        if (reg == (5i32 as u32)) {
                            self.mcu.dp = (data as u8);
                        } else {
                            if (reg == (7i32 as u32)) {
                                self.mcu.tp = (data as u8);
                            } else {
                                self.MCU_ErrorTrap();
                                self.SC55_Reset();
                            }
                        }
                    }
                }
            }
        }
    }
    #[inline]
    pub fn MCU_ControlRegisterRead(&mut self, mut reg: u32, mut siz: u32) -> u32 {
        let mut ret: u32 = (0i32 as u32);
        if (siz != 0) {
            if (reg == (0i32 as u32)) {
                ret = (((self.mcu.sr as i32) & (sr_mask as i32)) as u32);
            } else {
                if (reg == (5i32 as u32)) {
                    ret = (((self.mcu.dp as i32) | ((self.mcu.dp as i32).wrapping_shl(8i32 as u32)))
                        as u32);
                } else {
                    if (reg == (4i32 as u32)) {
                        ret = (((self.mcu.ep as i32)
                            | ((self.mcu.ep as i32).wrapping_shl(8i32 as u32)))
                            as u32);
                    } else {
                        if (reg == (3i32 as u32)) {
                            ret = (((self.mcu.br as i32)
                                | ((self.mcu.br as i32).wrapping_shl(8i32 as u32)))
                                as u32);
                        } else {
                            self.MCU_ErrorTrap();
                            self.SC55_Reset();
                        }
                    }
                }
            }
            ret = (ret & (65535i32 as u32));
        } else {
            if (reg == (1i32 as u32)) {
                ret = (((self.mcu.sr as i32) & (sr_mask as i32)) as u32);
            } else {
                if (reg == (3i32 as u32)) {
                    ret = (self.mcu.br as u32);
                } else {
                    if (reg == (4i32 as u32)) {
                        ret = (self.mcu.ep as u32);
                    } else {
                        if (reg == (5i32 as u32)) {
                            ret = (self.mcu.dp as u32);
                        } else {
                            if (reg == (7i32 as u32)) {
                                ret = (self.mcu.tp as u32);
                            } else {
                                self.MCU_ErrorTrap();
                                self.SC55_Reset();
                            }
                        }
                    }
                }
            }
            ret = (ret & (255i32 as u32));
        }
        return ret;
    }
    #[inline]
    pub fn MCU_SetStatus(&mut self, mut condition: u32, mut mask: u32) {
        if (condition != 0) {
            self.mcu.sr = (((self.mcu.sr as u32) | mask) as u16);
        } else {
            self.mcu.sr = (((self.mcu.sr as u32) & !mask) as u16);
        }
    }
    #[inline]
    pub fn MCU_PushStack(&mut self, mut data: u16) {
        if (((self.mcu.r[7i32 as usize] as i32) & 1i32) != 0) {
            self.MCU_Interrupt_Exception((EXCEPTION_SOURCE_ADDRESS_ERROR as u32));
        }
        self.mcu.r[7i32 as usize] = ((self.mcu.r[7i32 as usize] as i32).wrapping_sub(2i32) as u16);
        self.MCU_Write16((self.mcu.r[7i32 as usize] as u32), data);
    }
    #[inline]
    pub fn MCU_PopStack(&mut self) -> u16 {
        let mut ret: u16 = 0;
        if (((self.mcu.r[7i32 as usize] as i32) & 1i32) != 0) {
            self.MCU_Interrupt_Exception((EXCEPTION_SOURCE_ADDRESS_ERROR as u32));
        }
        ret = self.MCU_Read16((self.mcu.r[7i32 as usize] as u32));
        self.mcu.r[7i32 as usize] = ((self.mcu.r[7i32 as usize] as i32).wrapping_add(2i32) as u16);
        return ret;
    }
    // The main work RAM and internal RAM each map complete, aligned words.
    // Keep all MMIO, ROM and read-only aliases on the byte bus.
    #[inline]
    fn ram_word(&mut self, address: u32) -> Option<&mut [u8; 2]> {
        let address = (address & 0xfffff) as usize;
        match address {
            0x8000..0xe000 | 0xa0000..0xb0000 => {
                Some(&mut self.sram.as_chunks_mut::<2>().0[(address & 0x7fff) >> 1])
            }
            0xfb80..0xff80 if self.dev_register[DEV_RAME as usize] & 128 != 0 => {
                Some(&mut self.ram.as_chunks_mut::<2>().0[(address - 0xfb80) >> 1])
            }
            _ => None,
        }
    }
    #[inline]
    pub fn MCU_Read16(&mut self, address: u32) -> u16 {
        let address = address & !1;
        if let Some(word) = self.ram_word(address) {
            return u16::from_be_bytes(*word);
        }
        u16::from_be_bytes([self.MCU_Read(address), self.MCU_Read(address + 1)])
    }
    #[inline]
    pub fn MCU_Read32(&mut self, mut address: u32) -> u32 {
        address = (address & (!3i32 as u32));
        let mut b0: u8 = 0;
        let mut b1: u8 = 0;
        let mut b2: u8 = 0;
        let mut b3: u8 = 0;
        b0 = self.MCU_Read(address);
        b1 = self.MCU_Read((address).wrapping_add((1i32 as u32)));
        b2 = self.MCU_Read((address).wrapping_add((2i32 as u32)));
        b3 = self.MCU_Read((address).wrapping_add((3i32 as u32)));
        return (((((b0 as i32).wrapping_shl(24i32 as u32))
            .wrapping_add(((b1 as i32).wrapping_shl(16i32 as u32))))
        .wrapping_add(((b2 as i32).wrapping_shl(8i32 as u32))))
        .wrapping_add((b3 as i32)) as u32);
    }
    #[inline]
    pub fn MCU_Write16(&mut self, address: u32, value: u16) {
        let address = address & !1;
        if let Some(word) = self.ram_word(address) {
            *word = value.to_be_bytes();
            return;
        }
        let [high, low] = value.to_be_bytes();
        self.MCU_Write(address, high);
        self.MCU_Write(address + 1, low);
    }
    #[inline]
    pub fn MCU_ReadInstruction(&mut self) {
        let mut operand: u8 = self.MCU_ReadCodeAdvance();
        self.dispatch_operand(operand as usize, operand);
        if (((self.mcu.sr as i32) & (STATUS_T as i32)) != 0) {
            self.MCU_Interrupt_Exception((EXCEPTION_SOURCE_TRACE as u32));
        }
    }
    #[inline]
    pub fn MCU_Interrupt_SetRequest(&mut self, interrupt: u32, value: u32) {
        debug_assert!(interrupt < INTERRUPT_SOURCE_MAX as u32);
        let bit = 1 << interrupt;
        if value as u8 != 0 {
            self.mcu.interrupt_pending |= bit;
        } else {
            self.mcu.interrupt_pending &= !bit;
        }
    }
    #[inline]
    pub fn MCU_Interrupt_Exception(&mut self, mut exception: u32) {
        self.mcu.exception_pending = (exception as i32);
    }
    #[inline]
    pub fn MCU_Interrupt_TRAPA(&mut self, vector: u32) {
        debug_assert!(vector < 16);
        self.mcu.trapa_pending |= 1 << vector;
    }
    #[inline]
    pub fn MCU_Interrupt_StartVector(&mut self, mut vector: u32, mut mask: i32) {
        let mut address: u32 = self.MCU_GetVectorAddress(vector);
        self.MCU_PushStack(self.mcu.pc);
        self.MCU_PushStack((self.mcu.cp as u16));
        self.MCU_PushStack(self.mcu.sr);
        self.mcu.sr = (((self.mcu.sr as i32) & !(STATUS_T as i32)) as u16);
        if (mask >= 0i32) {
            self.mcu.sr = (((self.mcu.sr as i32) & !(STATUS_INT_MASK as i32)) as u16);
            self.mcu.sr = (((self.mcu.sr as i32) | (mask).wrapping_shl(8i32 as u32)) as u16);
        }
        self.mcu.sleep = (0i32 as u8);
        self.mcu.cp = ((address).wrapping_shr(16i32 as u32) as u8);
        self.mcu.pc = (address as u16);
    }
    #[inline]
    pub fn MCU_ErrorTrap(&mut self) {
        self.traps = self.traps.wrapping_add(1);
    }
    #[inline]
    pub fn MCU_AnalogReadPin(&mut self, mut pin: u32) -> u16 {
        if (pin == (1i32 as u32)) {
            return (ANALOG_LEVEL_BATTERY as u16);
        }
        return (1023i32 as u16);
    }
    #[inline]
    pub fn MCU_AnalogSample(&mut self, mut channel: i32) {
        let mut value: i32 = (self.MCU_AnalogReadPin((channel as u32)) as i32);
        let mut dest: i32 = (((channel).wrapping_shl(1i32 as u32)) & 6i32);
        self.dev_register[(DEV_ADDRAH as i32).wrapping_add(dest) as usize] =
            ((value).wrapping_shr(2i32 as u32) as u8);
        self.dev_register[(DEV_ADDRAL as i32).wrapping_add(dest) as usize] =
            ((((value).wrapping_shl(6i32 as u32)) & 192i32) as u8);
    }
    #[inline]
    pub fn MCU_DeviceWrite(&mut self, mut address: u32, mut data: u8) {
        // The write takes effect before this instruction's peripheral tick.
        self.finish_deferred_ticks();
        address = (address & (127i32 as u32));
        if ((address >= (16i32 as u32)) && (address < (64i32 as u32))) {
            self.TIMER_Write(address, data);
            return;
        }
        if ((address >= (80i32 as u32)) && (address < (85i32 as u32))) {
            self.TIMER2_Write(address, data);
            return;
        }
        'switch1: {
            match address {
                v if v == (DEV_P1DDR as u32) => {
                    break 'switch1;
                }
                v if v == (DEV_P5DDR as u32) => {
                    break 'switch1;
                }
                v if v == (DEV_P6DDR as u32) => {
                    break 'switch1;
                }
                v if v == (DEV_P7DDR as u32) => {
                    break 'switch1;
                }
                v if v == (DEV_SCR as u32) => {
                    break 'switch1;
                }
                v if v == (DEV_WCR as u32) => {
                    break 'switch1;
                }
                v if v == (DEV_P9DDR as u32) => {
                    break 'switch1;
                }
                v if v == (DEV_RAME as u32) => {
                    break 'switch1;
                }
                v if v == (DEV_P1CR as u32) => {
                    break 'switch1;
                }
                v if v == (DEV_DTEA as u32) => {
                    break 'switch1;
                }
                v if v == (DEV_DTEB as u32) => {
                    break 'switch1;
                }
                v if v == (DEV_DTEC as u32) => {
                    break 'switch1;
                }
                v if v == (DEV_DTED as u32) => {
                    break 'switch1;
                }
                v if v == (DEV_SMR as u32) => {
                    break 'switch1;
                }
                v if v == (DEV_BRR as u32) => {
                    break 'switch1;
                }
                v if v == (DEV_IPRA as u32) => {
                    break 'switch1;
                }
                v if v == (DEV_IPRB as u32) => {
                    break 'switch1;
                }
                v if v == (DEV_IPRC as u32) => {
                    break 'switch1;
                }
                v if v == (DEV_IPRD as u32) => {
                    break 'switch1;
                }
                v if v == (DEV_PWM1_DTR as u32) => {
                    break 'switch1;
                }
                v if v == (DEV_PWM1_TCR as u32) => {
                    break 'switch1;
                }
                v if v == (DEV_PWM2_DTR as u32) => {
                    break 'switch1;
                }
                v if v == (DEV_PWM2_TCR as u32) => {
                    break 'switch1;
                }
                v if v == (DEV_PWM3_DTR as u32) => {
                    break 'switch1;
                }
                v if v == (DEV_PWM3_TCR as u32) => {
                    break 'switch1;
                }
                v if v == (DEV_P7DR as u32) => {
                    if (((self.mcu.pc as i32) & 65280i32) == 13824i32) {
                        if (((self.io_sd as i32) & 1i32) == 0i32) {
                            self.jv880_led_state =
                                (((self.jv880_led_state as i32) & !31i32) as u16);
                            if (((data as i32) & 16i32) != 0i32) {
                                self.jv880_led_state =
                                    (((self.jv880_led_state as i32) | 1i32) as u16);
                            }
                            if (((data as i32) & 8i32) != 0i32) {
                                self.jv880_led_state =
                                    (((self.jv880_led_state as i32) | 2i32) as u16);
                            }
                            if (((data as i32) & 4i32) != 0i32) {
                                self.jv880_led_state =
                                    (((self.jv880_led_state as i32) | 4i32) as u16);
                            }
                            if (((data as i32) & 2i32) != 0i32) {
                                self.jv880_led_state =
                                    (((self.jv880_led_state as i32) | 8i32) as u16);
                            }
                            if (((data as i32) & 1i32) != 0i32) {
                                self.jv880_led_state =
                                    (((self.jv880_led_state as i32) | 16i32) as u16);
                            }
                        }
                        if (((self.io_sd as i32) & 2i32) == 0i32) {
                            self.jv880_led_state =
                                (((self.jv880_led_state as i32) & !992i32) as u16);
                            if (((data as i32) & 16i32) != 0i32) {
                                self.jv880_led_state =
                                    (((self.jv880_led_state as i32) | 32i32) as u16);
                            }
                            if (((data as i32) & 8i32) != 0i32) {
                                self.jv880_led_state =
                                    (((self.jv880_led_state as i32) | 64i32) as u16);
                            }
                            if (((data as i32) & 4i32) != 0i32) {
                                self.jv880_led_state =
                                    (((self.jv880_led_state as i32) | 128i32) as u16);
                            }
                            if (((data as i32) & 2i32) != 0i32) {
                                self.jv880_led_state =
                                    (((self.jv880_led_state as i32) | 256i32) as u16);
                            }
                            if (((data as i32) & 1i32) != 0i32) {
                                self.jv880_led_state =
                                    (((self.jv880_led_state as i32) | 512i32) as u16);
                            }
                        }
                    }
                    break 'switch1;
                }
                v if v == (DEV_TMR_TCNT as u32) => {
                    break 'switch1;
                }
                v if v == (DEV_TMR_TCR as u32) => {
                    break 'switch1;
                }
                v if v == (DEV_TMR_TCSR as u32) => {
                    break 'switch1;
                }
                v if v == (DEV_TMR_TCORA as u32) => {
                    break 'switch1;
                }
                v if v == (DEV_TDR as u32) => {
                    break 'switch1;
                }
                v if v == (DEV_ADCSR as u32) => {
                    self.dev_register[address as usize] =
                        (((self.dev_register[address as usize] as i32) & !127i32) as u8);
                    self.dev_register[address as usize] =
                        (((self.dev_register[address as usize] as i32) | ((data as i32) & 127i32))
                            as u8);
                    if ((((data as i32) & 128i32) == 0i32) && (self.adf_rd != 0)) {
                        self.dev_register[address as usize] =
                            (((self.dev_register[address as usize] as i32) & !128i32) as u8);
                        self.MCU_Interrupt_SetRequest(
                            (INTERRUPT_SOURCE_ANALOG as u32),
                            (0i32 as u32),
                        );
                    }
                    if (((data as i32) & 64i32) == 0i32) {
                        self.MCU_Interrupt_SetRequest(
                            (INTERRUPT_SOURCE_ANALOG as u32),
                            (0i32 as u32),
                        );
                    }
                    return;
                }
                v if v == (DEV_SSR as u32) => {
                    if ((((data as i32) & 128i32) == 0i32) && ((self.ssr_rd & 128i32) != 0i32)) {
                        self.dev_register[address as usize] =
                            (((self.dev_register[address as usize] as i32) & !128i32) as u8);
                        self.uart_tx_delay = (self.mcu.cycles).wrapping_add((3000i32 as u64));
                        self.MCU_Interrupt_SetRequest(
                            (INTERRUPT_SOURCE_UART_TX as u32),
                            (0i32 as u32),
                        );
                    }
                    if ((((data as i32) & 64i32) == 0i32) && ((self.ssr_rd & 64i32) != 0i32)) {
                        self.uart_rx_delay = (self.mcu.cycles).wrapping_add((3000i32 as u64));
                        self.dev_register[address as usize] =
                            (((self.dev_register[address as usize] as i32) & !64i32) as u8);
                        self.MCU_Interrupt_SetRequest(
                            (INTERRUPT_SOURCE_UART_RX as u32),
                            (0i32 as u32),
                        );
                    }
                    if ((((data as i32) & 32i32) == 0i32) && ((self.ssr_rd & 32i32) != 0i32)) {
                        self.dev_register[address as usize] =
                            (((self.dev_register[address as usize] as i32) & !32i32) as u8);
                    }
                    if ((((data as i32) & 16i32) == 0i32) && ((self.ssr_rd & 16i32) != 0i32)) {
                        self.dev_register[address as usize] =
                            (((self.dev_register[address as usize] as i32) & !16i32) as u8);
                    }
                    break 'switch1;
                }
                _ => {
                    address = (address).wrapping_add((0i32 as u32));
                    break 'switch1;
                }
            }
        }
        self.dev_register[address as usize] = data;
    }
    #[inline]
    pub fn MCU_DeviceRead(&mut self, mut address: u32) -> u8 {
        address = (address & (127i32 as u32));
        if ((address >= (16i32 as u32)) && (address < (64i32 as u32))) {
            return self.TIMER_Read(address);
        }
        if ((address >= (80i32 as u32)) && (address < (85i32 as u32))) {
            return self.TIMER_Read2(address);
        }
        'switch2: {
            match address {
                v if v == (DEV_ADDRAH as u32)
                    || v == (DEV_ADDRAL as u32)
                    || v == (DEV_ADDRBH as u32)
                    || v == (DEV_ADDRBL as u32)
                    || v == (DEV_ADDRCH as u32)
                    || v == (DEV_ADDRCL as u32)
                    || v == (DEV_ADDRDH as u32)
                    || v == (DEV_ADDRDL as u32) =>
                {
                    return self.dev_register[address as usize];
                }
                v if v == (DEV_ADCSR as u32) => {
                    self.adf_rd =
                        ((((self.dev_register[address as usize] as i32) & 128i32) != 0i32) as i32);
                    return self.dev_register[address as usize];
                }
                v if v == (DEV_SSR as u32) => {
                    self.ssr_rd = (self.dev_register[address as usize] as i32);
                    return self.dev_register[address as usize];
                }
                v if v == (DEV_RDR as u32) => {
                    return self.uart_rx_byte;
                }
                v if v == (0i32 as u32) => {
                    return (255i32 as u8);
                }
                v if v == (DEV_P7DR as u32) => {
                    let mut data: u8 = (255i32 as u8);
                    let mut button_pressed: u32 = self.mcu_button_pressed;
                    if ((self.io_sd as i32) == 251i32) {
                        data = (((data as u32)
                            & ((((button_pressed).wrapping_shr(0i32 as u32)) & (31i32 as u32))
                                ^ (255i32 as u32))) as u8);
                    }
                    if ((self.io_sd as i32) == 247i32) {
                        data = (((data as u32)
                            & ((((button_pressed).wrapping_shr(5i32 as u32)) & (31i32 as u32))
                                ^ (255i32 as u32))) as u8);
                    }
                    if ((self.io_sd as i32) == 239i32) {
                        data = (((data as u32)
                            & ((((button_pressed).wrapping_shr(10i32 as u32)) & (15i32 as u32))
                                ^ (255i32 as u32))) as u8);
                    }
                    data = (((data as i32) | 128i32) as u8);
                    return data;
                }
                v if v == (DEV_P9DR as u32) => {
                    let mut cfg: i32 = 2i32;
                    let mut dir: i32 = (self.dev_register[DEV_P9DDR as usize] as i32);
                    let mut val: i32 = (cfg & (dir ^ 255i32));
                    val = (val | ((self.dev_register[DEV_P9DR as usize] as i32) & dir));
                    return (val as u8);
                }
                v if v == (DEV_SCR as u32) => {
                    if ((self.dev_register[address as usize] as i32) == 48i32) {
                        self.midi_ready = true;
                    }
                    return self.dev_register[address as usize];
                }
                v if v == (DEV_TDR as u32) => {
                    return self.dev_register[address as usize];
                }
                v if v == (DEV_SMR as u32) => {
                    return self.dev_register[address as usize];
                }
                v if v == (DEV_IPRC as u32)
                    || v == (DEV_IPRD as u32)
                    || v == (DEV_DTEC as u32)
                    || v == (DEV_DTED as u32)
                    || v == (DEV_FRT2_TCSR as u32)
                    || v == (DEV_FRT1_TCSR as u32)
                    || v == (DEV_FRT1_TCR as u32)
                    || v == (DEV_FRT1_FRCH as u32)
                    || v == (DEV_FRT1_FRCL as u32)
                    || v == (DEV_FRT3_TCSR as u32)
                    || v == (DEV_FRT3_OCRAH as u32)
                    || v == (DEV_FRT3_OCRAL as u32) =>
                {
                    return self.dev_register[address as usize];
                }
                _ => {}
            }
        }
        return self.dev_register[address as usize];
    }
    #[inline]
    pub fn MCU_DeviceReset(&mut self) {
        self.dev_register[DEV_RAME as usize] = (128i32 as u8);
        self.dev_register[DEV_SSR as usize] = (128i32 as u8);
    }
    #[inline]
    pub fn MCU_UpdateAnalog(&mut self, mut cycles: u64) {
        let mut ctrl: i32 = (self.dev_register[DEV_ADCSR as usize] as i32);
        let mut isscan: i32 = (((ctrl & 16i32) != 0i32) as i32);
        if ((ctrl & 32i32) != 0) {
            if (self.analog_end_time == (0i32 as u64)) {
                self.analog_end_time = (cycles).wrapping_add((200i32 as u64));
            } else {
                if (self.analog_end_time < cycles) {
                    if (isscan != 0) {
                        let mut base: i32 = (ctrl & 4i32);
                        {
                            let mut i: i32 = 0i32;
                            'loop1: while (i <= (ctrl & 3i32)) {
                                self.MCU_AnalogSample((base).wrapping_add(i));
                                {
                                    let old = i;
                                    i = i.wrapping_add(1);
                                    old
                                };
                            }
                        }
                        self.analog_end_time = (cycles).wrapping_add((200i32 as u64));
                    } else {
                        self.MCU_AnalogSample((ctrl & 7i32));
                        self.dev_register[DEV_ADCSR as usize] =
                            (((self.dev_register[DEV_ADCSR as usize] as i32) & !32i32) as u8);
                        self.analog_end_time = (0i32 as u64);
                    }
                    self.dev_register[DEV_ADCSR as usize] =
                        (((self.dev_register[DEV_ADCSR as usize] as i32) | 128i32) as u8);
                    if ((ctrl & 64i32) != 0) {
                        self.MCU_Interrupt_SetRequest(
                            (INTERRUPT_SOURCE_ANALOG as u32),
                            (1i32 as u32),
                        );
                    }
                }
            }
        } else {
            self.analog_end_time = (0i32 as u64);
        }
    }
    #[inline]
    pub fn MCU_Read(&mut self, mut address: u32) -> u8 {
        #[cfg(feature = "trace")]
        {
            self.trace_io |= matches!(address & 0xfffff, 0xf000..=0xf7ff | 0xff80..=0xffff);
        }
        let mut address_rom: u32 = (address & (262143i32 as u32));
        let mut page: u8 = ((((address).wrapping_shr(16i32 as u32)) & (15i32 as u32)) as u8);
        address = (address & (65535i32 as u32));
        let mut ret: u8 = (255i32 as u8);
        'switch3: {
            match (page as i32) {
                v if v == (0i32 as i32) => {
                    if !((address & (32768i32 as u32)) != 0) {
                        ret = self.rom1[(address & (32767i32 as u32)) as usize];
                    } else {
                        if (((address >= (64384i32 as u32)) && (address < (65408i32 as u32)))
                            && (((self.dev_register[DEV_RAME as usize] as i32) & 128i32) != 0i32))
                        {
                            ret = self.ram[(((address).wrapping_sub((64384i32 as u32)))
                                & (1023i32 as u32))
                                as usize];
                        } else {
                            if ((address >= (32768i32 as u32)) && (address < (57344i32 as u32))) {
                                ret = self.sram[(address & (32767i32 as u32)) as usize];
                            } else {
                                if (address >= (65408i32 as u32)) {
                                    ret = self.MCU_DeviceRead((address & (127i32 as u32)));
                                } else {
                                    if ((address >= (61440i32 as u32))
                                        && (address < (62464i32 as u32)))
                                    {
                                        ret = self.pcm_bus_read((address & 63) as u8);
                                    } else {
                                        if (address == (62466i32 as u32)) {
                                            ret = (self.ga_int_trigger as u8);
                                            self.ga_int_trigger = 0i32;
                                            self.MCU_Interrupt_SetRequest(
                                                (INTERRUPT_SOURCE_IRQ0 as u32),
                                                (0i32 as u32),
                                            );
                                        } else {
                                            self.unknown_accesses =
                                                self.unknown_accesses.wrapping_add(1);
                                        }
                                    }
                                }
                            }
                        }
                    }
                    break 'switch3;
                }
                v if v == (1i32 as i32) => {
                    ret = self.read_rom2((address_rom & (self.rom2_mask as u32)) as usize);
                    break 'switch3;
                }
                v if v == (2i32 as i32) => {
                    ret = self.read_rom2((address_rom & (self.rom2_mask as u32)) as usize);
                    break 'switch3;
                }
                v if v == (3i32 as i32) => {
                    ret = self.read_rom2((address_rom & (self.rom2_mask as u32)) as usize);
                    break 'switch3;
                }
                v if v == (4i32 as i32) => {
                    ret = self.read_rom2((address_rom & (self.rom2_mask as u32)) as usize);
                    break 'switch3;
                }
                v if v == (14i32 as i32) || v == (15i32 as i32) => {
                    ret = self.cardram[(address & (32767i32 as u32)) as usize];
                    break 'switch3;
                }
                v if v == (10i32 as i32) || v == (11i32 as i32) => {
                    ret = self.sram[(address & (32767i32 as u32)) as usize];
                    break 'switch3;
                }
                v if v == (12i32 as i32) || v == (13i32 as i32) => {
                    ret = self.nvram[(address & (32767i32 as u32)) as usize];
                    break 'switch3;
                }
                _ => {
                    self.unknown_accesses = self.unknown_accesses.wrapping_add(1);
                }
            }
        }
        return ret;
    }
    #[inline]
    pub fn MCU_Write(&mut self, mut address: u32, mut value: u8) {
        #[cfg(feature = "trace")]
        {
            self.trace_io |= matches!(address & 0xfffff, 0xf000..=0xf7ff | 0xff80..=0xffff);
        }
        let mut page: u8 = ((((address).wrapping_shr(16i32 as u32)) & (15i32 as u32)) as u8);
        address = (address & (65535i32 as u32));
        if (((page as i32) == 0i32) && ((address & (32768i32 as u32)) != 0)) {
            if (((address >= (64384i32 as u32)) && (address < (65408i32 as u32)))
                && (((self.dev_register[DEV_RAME as usize] as i32) & 128i32) != 0i32))
            {
                self.ram
                    [(((address).wrapping_sub((64384i32 as u32))) & (1023i32 as u32)) as usize] =
                    value;
            } else {
                if (address < (57344i32 as u32)) {
                    self.sram[(address & (32767i32 as u32)) as usize] = value;
                } else {
                    if ((address >= (62464i32 as u32)) && (address < (63488i32 as u32))) {
                        if ((address == (62468i32 as u32)) || (address == (62469i32 as u32))) {
                            self.LCD_Write((address & (1i32 as u32)), value);
                        } else {
                            if (address == (62465i32 as u32)) {
                                self.io_sd = value;
                                self.LCD_Enable(((((value as i32) & 1i32) == 0i32) as u32));
                            } else {
                                if (address == (62466i32 as u32)) {
                                    self.ga_int_enable = ((value as i32).wrapping_shl(1i32 as u32));
                                }
                            }
                        }
                    } else {
                        if ((address >= (61440i32 as u32)) && (address < (62464i32 as u32))) {
                            self.pcm_bus_write((address & 63) as u8, value);
                        } else {
                            if (address >= (65408i32 as u32)) {
                                self.MCU_DeviceWrite((address & (127i32 as u32)), value);
                            } else {
                                self.unknown_accesses = self.unknown_accesses.wrapping_add(1);
                                return;
                            }
                        }
                    }
                }
            }
        } else {
            if ((((page as i32) == 0i32) && (address >= (24982i32 as u32)))
                && (address <= (24985i32 as u32)))
            {
                return;
            } else {
                if ((page as i32) == 10i32) {
                    self.sram[(address & (32767i32 as u32)) as usize] = value;
                } else {
                    if ((page as i32) == 12i32) {
                        self.nvram[(address & (32767i32 as u32)) as usize] = value;
                    } else {
                        if ((page as i32) == 14i32) {
                            self.cardram[(address & (32767i32 as u32)) as usize] = value;
                        } else {
                            self.unknown_accesses = self.unknown_accesses.wrapping_add(1);
                            return;
                        }
                    }
                }
            }
        }
    }
    #[inline]
    pub fn MCU_Init(&mut self) {
        self.mcu = CpuState::ZERO;
    }
    #[inline]
    pub fn MCU_Reset(&mut self) {
        self.mcu.r[0i32 as usize] = (0i32 as u16);
        self.mcu.r[1i32 as usize] = (0i32 as u16);
        self.mcu.r[2i32 as usize] = (0i32 as u16);
        self.mcu.r[3i32 as usize] = (0i32 as u16);
        self.mcu.r[4i32 as usize] = (0i32 as u16);
        self.mcu.r[5i32 as usize] = (0i32 as u16);
        self.mcu.r[6i32 as usize] = (0i32 as u16);
        self.mcu.r[7i32 as usize] = (0i32 as u16);
        self.mcu.pc = (0i32 as u16);
        self.mcu.sr = (1792i32 as u16);
        self.mcu.cp = (0i32 as u8);
        self.mcu.dp = (0i32 as u8);
        self.mcu.ep = (0i32 as u8);
        self.mcu.tp = (0i32 as u8);
        self.mcu.br = (0i32 as u8);
        let mut reset_address: u32 = self.MCU_GetVectorAddress((VECTOR_RESET as u32));
        self.mcu.cp = ((((reset_address).wrapping_shr(16i32 as u32)) & (255i32 as u32)) as u8);
        self.mcu.pc = ((reset_address & (65535i32 as u32)) as u16);
        self.mcu.exception_pending = (-1i32);
        self.MCU_DeviceReset();
    }
    #[inline]
    pub fn MCU_PostUART(&mut self, mut data: u8) {
        if !self.midi_ready {
            return;
        }
        self.uart_buffer[self.uart_write_ptr as usize] = data;
        self.uart_write_ptr =
            (((self.uart_write_ptr).wrapping_add((1i32 as u32))) % uart_buffer_size);
    }
    #[inline]
    pub fn MCU_UpdateUART_RX(&mut self) {
        if (((self.dev_register[DEV_SCR as usize] as i32) & 16i32) == 0i32) {
            return;
        }
        if (self.uart_write_ptr == self.uart_read_ptr) {
            return;
        }
        if (((self.dev_register[DEV_SSR as usize] as i32) & 64i32) != 0) {
            return;
        }
        if (self.mcu.cycles < self.uart_rx_delay) {
            return;
        }
        self.uart_rx_byte = self.uart_buffer[self.uart_read_ptr as usize];
        self.uart_read_ptr =
            (((self.uart_read_ptr).wrapping_add((1i32 as u32))) % uart_buffer_size);
        self.dev_register[DEV_SSR as usize] =
            (((self.dev_register[DEV_SSR as usize] as i32) | 64i32) as u8);
        self.MCU_Interrupt_SetRequest(
            (INTERRUPT_SOURCE_UART_RX as u32),
            ((((self.dev_register[DEV_SCR as usize] as i32) & 64i32) != 0i32) as u32),
        );
    }
    #[inline]
    pub fn MCU_UpdateUART_TX(&mut self) {
        if (((self.dev_register[DEV_SCR as usize] as i32) & 32i32) == 0i32) {
            return;
        }
        if (((self.dev_register[DEV_SSR as usize] as i32) & 128i32) != 0) {
            return;
        }
        if (self.mcu.cycles < self.uart_tx_delay) {
            return;
        }
        self.dev_register[DEV_SSR as usize] =
            (((self.dev_register[DEV_SSR as usize] as i32) | 128i32) as u8);
        self.MCU_Interrupt_SetRequest(
            (INTERRUPT_SOURCE_UART_TX as u32),
            ((((self.dev_register[DEV_SCR as usize] as i32) & 128i32) != 0i32) as u32),
        );
    }
    #[inline]
    pub fn MCU_GA_SetGAInt(&mut self, mut line: i32, mut value: i32) {
        if (((value != 0) && !(self.ga_int[line as usize] != 0))
            && ((self.ga_int_enable & ((1i32).wrapping_shl(line as u32))) != 0i32))
        {
            self.ga_int_trigger = line;
        }
        self.ga_int[line as usize] = value;
        self.MCU_Interrupt_SetRequest(
            (INTERRUPT_SOURCE_IRQ0 as u32),
            ((self.ga_int_trigger != 0i32) as u32),
        );
    }
    #[inline]
    pub fn MCU_EncoderTrigger(&mut self, mut dir: i32) {
        self.MCU_GA_SetGAInt((if (dir == 0i32) { 3i32 } else { 4i32 }), 0i32);
        self.MCU_GA_SetGAInt((if (dir == 0i32) { 3i32 } else { 4i32 }), 1i32);
    }
    #[inline(never)]
    pub fn MCU_Interrupt_Handle(&mut self) {
        // The original interpreter services TRAPA 0..=8 before device IRQs.
        let traps = self.mcu.trapa_pending & 0x01ff;
        if traps != 0 {
            let vector = traps.trailing_zeros();
            self.mcu.trapa_pending &= !(1 << vector);
            self.MCU_Interrupt_StartVector(VECTOR_TRAPA_0 as u32 + vector, -1);
            return;
        }

        let mask = (self.mcu.sr >> 8) & 7;
        if mask == 7 {
            return;
        }

        // Each bit stands for one source. Enumerate asserted lines in the
        // same order as the original scan. NMI was skipped by that scan.
        let mut pending = self.mcu.interrupt_pending & !1;
        while pending != 0 {
            let source = pending.trailing_zeros() as i32;
            pending &= pending - 1;
            let (vector, priority, shift) = match source {
                INTERRUPT_SOURCE_IRQ0 if self.dev_register[DEV_P1CR as usize] & 0x20 != 0 => {
                    (VECTOR_IRQ0, DEV_IPRA, 4)
                }
                INTERRUPT_SOURCE_IRQ1 if self.dev_register[DEV_P1CR as usize] & 0x40 != 0 => {
                    (VECTOR_IRQ1, DEV_IPRA, 0)
                }
                INTERRUPT_SOURCE_FRT0_OCIA => (VECTOR_INTERNAL_INTERRUPT_94, DEV_IPRB, 4),
                INTERRUPT_SOURCE_FRT0_OCIB => (VECTOR_INTERNAL_INTERRUPT_98, DEV_IPRB, 4),
                INTERRUPT_SOURCE_FRT0_FOVI => (VECTOR_INTERNAL_INTERRUPT_9C, DEV_IPRB, 4),
                INTERRUPT_SOURCE_FRT1_OCIA => (VECTOR_INTERNAL_INTERRUPT_A4, DEV_IPRB, 0),
                INTERRUPT_SOURCE_FRT1_OCIB => (VECTOR_INTERNAL_INTERRUPT_A8, DEV_IPRB, 0),
                INTERRUPT_SOURCE_FRT1_FOVI => (VECTOR_INTERNAL_INTERRUPT_AC, DEV_IPRB, 0),
                INTERRUPT_SOURCE_FRT2_OCIA => (VECTOR_INTERNAL_INTERRUPT_B4, DEV_IPRC, 4),
                INTERRUPT_SOURCE_FRT2_OCIB => (VECTOR_INTERNAL_INTERRUPT_B8, DEV_IPRC, 4),
                INTERRUPT_SOURCE_FRT2_FOVI => (VECTOR_INTERNAL_INTERRUPT_BC, DEV_IPRC, 4),
                INTERRUPT_SOURCE_TIMER_CMIA => (VECTOR_INTERNAL_INTERRUPT_C0, DEV_IPRC, 0),
                INTERRUPT_SOURCE_TIMER_CMIB => (VECTOR_INTERNAL_INTERRUPT_C4, DEV_IPRC, 0),
                INTERRUPT_SOURCE_TIMER_OVI => (VECTOR_INTERNAL_INTERRUPT_C8, DEV_IPRC, 0),
                INTERRUPT_SOURCE_ANALOG => (VECTOR_INTERNAL_INTERRUPT_E0, DEV_IPRD, 0),
                INTERRUPT_SOURCE_UART_RX => (VECTOR_INTERNAL_INTERRUPT_D4, DEV_IPRD, 4),
                INTERRUPT_SOURCE_UART_TX => (VECTOR_INTERNAL_INTERRUPT_D8, DEV_IPRD, 4),
                _ => continue,
            };
            let level = (self.dev_register[priority as usize] >> shift) & 7;
            if u16::from(level) > mask {
                self.MCU_Interrupt_StartVector(vector as u32, level as i32);
                return;
            }
        }
    }
    #[inline]
    pub fn TIMER_Reset(&mut self) {
        self.deferred_ticks = None;
        self.timer_tempreg = (0i32 as u8);
        self.timer8_enabled = false;
        self.timer8_cmiea = false;
        self.timer8_cmfa = false;
        self.timer8_cmfa_read = false;
        self.timer8_tcora = (0i32 as u8);
        self.timer8_tcnt = (0i32 as u8);
        self.timer0_ocra = (0i32 as u16);
        self.timer1_ocra = (0i32 as u16);
        self.timer2_ocra = (0i32 as u16);
        self.timer0_frc = (0i32 as u16);
        self.timer1_frc = (0i32 as u16);
        self.timer2_frc = (0i32 as u16);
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
    #[inline]
    pub fn TIMER_Write(&mut self, mut address: u32, mut data: u8) {
        'switch5: {
            match address {
                v if v == (DEV_FRT1_TCR as u32) => {
                    self.timer0_ociea = ((data as i32) == 32i32);
                    break 'switch5;
                }
                v if v == (DEV_FRT2_TCR as u32) => {
                    self.timer1_ociea = ((data as i32) == 32i32);
                    break 'switch5;
                }
                v if v == (DEV_FRT3_TCR as u32) => {
                    self.timer2_ociea = ((data as i32) == 32i32);
                    break 'switch5;
                }
                v if v == (DEV_FRT1_TCSR as u32) => {
                    if ((((data as i32) & 32i32) == 0i32) && self.timer0_ocfa_read) {
                        self.timer0_ocfa = false;
                        self.timer0_ocfa_read = false;
                        self.MCU_Interrupt_SetRequest(
                            (INTERRUPT_SOURCE_FRT0_OCIA as u32),
                            (0i32 as u32),
                        );
                    }
                    break 'switch5;
                }
                v if v == (DEV_FRT2_TCSR as u32) => {
                    if ((((data as i32) & 32i32) == 0i32) && self.timer1_ocfa_read) {
                        self.timer1_ocfa = false;
                        self.timer1_ocfa_read = false;
                        self.MCU_Interrupt_SetRequest(
                            (INTERRUPT_SOURCE_FRT1_OCIA as u32),
                            (0i32 as u32),
                        );
                    }
                    break 'switch5;
                }
                v if v == (DEV_FRT3_TCSR as u32) => {
                    if ((((data as i32) & 32i32) == 0i32) && self.timer2_ocfa_read) {
                        self.timer2_ocfa = false;
                        self.timer2_ocfa_read = false;
                        self.MCU_Interrupt_SetRequest(
                            (INTERRUPT_SOURCE_FRT2_OCIA as u32),
                            (0i32 as u32),
                        );
                    }
                    break 'switch5;
                }
                v if v == (DEV_FRT1_OCRAH as u32)
                    || v == (DEV_FRT2_OCRAH as u32)
                    || v == (DEV_FRT3_OCRAH as u32) =>
                {
                    self.timer_tempreg = data;
                    break 'switch5;
                }
                v if v == (DEV_FRT1_OCRAL as u32) => {
                    self.timer0_ocra = ((((self.timer_tempreg as i32).wrapping_shl(8i32 as u32))
                        | (data as i32)) as u16);
                    break 'switch5;
                }
                v if v == (DEV_FRT2_OCRAL as u32) => {
                    self.timer1_ocra = ((((self.timer_tempreg as i32).wrapping_shl(8i32 as u32))
                        | (data as i32)) as u16);
                    break 'switch5;
                }
                v if v == (DEV_FRT3_OCRAL as u32) => {
                    self.timer2_ocra = ((((self.timer_tempreg as i32).wrapping_shl(8i32 as u32))
                        | (data as i32)) as u16);
                    break 'switch5;
                }
                _ => {}
            }
        }
    }
    #[inline]
    pub fn TIMER_Read(&mut self, mut address: u32) -> u8 {
        let mut ret: u8 = 0;
        'switch6: {
            match address {
                v if v == (DEV_FRT1_TCSR as u32) => {
                    ret = (113i32 as u8);
                    self.timer0_ocfa_read =
                        (((self.timer0_ocfa_read as i32) | (self.timer0_ocfa as i32)) != 0);
                    return ret;
                }
                v if v == (DEV_FRT2_TCSR as u32) => {
                    ret = (113i32 as u8);
                    self.timer1_ocfa_read =
                        (((self.timer1_ocfa_read as i32) | (self.timer1_ocfa as i32)) != 0);
                    return ret;
                }
                v if v == (DEV_FRT3_TCSR as u32) => {
                    ret = (113i32 as u8);
                    self.timer2_ocfa_read =
                        (((self.timer2_ocfa_read as i32) | (self.timer2_ocfa as i32)) != 0);
                    return ret;
                }
                _ => {}
            }
        }
        return (255i32 as u8);
    }
    #[inline]
    pub fn TIMER2_Write(&mut self, mut address: u32, mut data: u8) {
        'switch7: {
            match address {
                v if v == (DEV_TMR_TCR as u32) => {
                    self.timer8_enabled = (((data as i32) & 1i32) != 0);
                    self.timer8_cmiea = ((data as i32).wrapping_shr(6i32 as u32) != 0);
                    break 'switch7;
                }
                v if v == (DEV_TMR_TCSR as u32) => {
                    if ((((data as i32) & 64i32) == 0i32) && self.timer8_cmfa) {
                        self.timer8_cmfa = false;
                        self.timer8_cmfa_read = false;
                        self.MCU_Interrupt_SetRequest(
                            (INTERRUPT_SOURCE_TIMER_CMIA as u32),
                            (0i32 as u32),
                        );
                    }
                    break 'switch7;
                }
                v if v == (DEV_TMR_TCORA as u32) => {
                    self.timer8_tcora = data;
                    break 'switch7;
                }
                v if v == (DEV_TMR_TCNT as u32) => {
                    self.timer8_tcnt = data;
                    break 'switch7;
                }
                _ => {}
            }
        }
    }
    #[inline]
    pub fn TIMER_Read2(&mut self, mut address: u32) -> u8 {
        if (address == (DEV_TMR_TCSR as u32)) {
            let mut ret: u8 = ((if self.timer8_cmfa { 224i32 } else { 160i32 }) as u8);
            self.timer8_cmfa_read =
                (((self.timer8_cmfa_read as i32) | (self.timer8_cmfa as i32)) != 0);
            return ret;
        }
        return (255i32 as u8);
    }
    #[inline]
    pub fn TIMER_Clock(&mut self, mut cycles: u64) {
        if (self.timer8_enabled && ((cycles & (63i32 as u64)) == (0i32 as u64))) {
            self.timer8_cmfa = true;
            if self.timer8_cmiea {
                self.MCU_Interrupt_SetRequest((INTERRUPT_SOURCE_TIMER_CMIA as u32), (1i32 as u32));
            }
        }
        {
            let mut matcha: bool =
                (((self.timer0_frc as i32).wrapping_shr(2i32 as u32)) >= (self.timer0_ocra as i32));
            if matcha {
                self.timer0_frc = (0i32 as u16);
            } else {
                self.timer0_frc = ((self.timer0_frc as i32).wrapping_add(6i32) as u16);
            }
            if matcha {
                self.timer0_ocfa = (((self.timer0_ocfa as i32) | 32i32) != 0);
            }
            if (self.timer0_ociea && matcha) {
                self.MCU_Interrupt_SetRequest((INTERRUPT_SOURCE_FRT0_OCIA as u32), (1i32 as u32));
            }
        }
        {
            let mut matcha: bool =
                (((self.timer1_frc as i32).wrapping_shr(2i32 as u32)) >= (self.timer1_ocra as i32));
            if matcha {
                self.timer1_frc = (0i32 as u16);
            } else {
                self.timer1_frc = ((self.timer1_frc as i32).wrapping_add(6i32) as u16);
            }
            if matcha {
                self.timer1_ocfa = (((self.timer1_ocfa as i32) | 32i32) != 0);
            }
            if (self.timer1_ociea && matcha) {
                self.MCU_Interrupt_SetRequest((INTERRUPT_SOURCE_FRT1_OCIA as u32), (1i32 as u32));
            }
        }
        {
            let mut matcha: bool =
                (((self.timer2_frc as i32).wrapping_shr(2i32 as u32)) >= (self.timer2_ocra as i32));
            if matcha {
                self.timer2_frc = (0i32 as u16);
            } else {
                self.timer2_frc = ((self.timer2_frc as i32).wrapping_add(6i32) as u16);
            }
            if matcha {
                self.timer2_ocfa = (((self.timer2_ocfa as i32) | 32i32) != 0);
            }
            if (self.timer2_ociea && matcha) {
                self.MCU_Interrupt_SetRequest((INTERRUPT_SOURCE_FRT2_OCIA as u32), (1i32 as u32));
            }
        }
    }
    #[inline]
    pub fn SC55_Reset(&mut self) {
        self.mcu_button_pressed = (0i32 as u32);
        self.ga_int.fill(0i32 as _);
        self.ga_int_enable = 0i32;
        self.ga_int_trigger = 0i32;
        self.ga_lcd_counter = 0i32;
        self.io_sd = (0i32 as u8);
        self.adf_rd = 0i32;
        self.analog_end_time = (0i32 as u64);
        self.ssr_rd = 0i32;
        self.midi_ready = false;
        self.uart_write_ptr = (0i32 as u32);
        self.uart_read_ptr = (0i32 as u32);
        self.uart_buffer.fill(0i32 as _);
        self.uart_rx_byte = (0i32 as u8);
        self.uart_rx_delay = (0i32 as u64);
        self.uart_tx_delay = (0i32 as u64);
        self.dev_register.fill(0i32 as _);
        self.MCU_Init();

        self.MCU_Reset();
        self.PCM_Reset();
        #[cfg(feature = "pcm-link")]
        self.remote_pcm_command(crate::pcm_link::Command::Reset);
        self.TIMER_Reset();
    }
}
