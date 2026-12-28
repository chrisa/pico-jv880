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
    #[inline]
    pub fn MCU_SUB_Common(
        &mut self,
        mut t1: i32,
        mut t2: i32,
        mut c_bit: i32,
        mut siz: u32,
    ) -> i32 {
        let mut st1: i32 = 0;
        let mut st2: i32 = 0;
        let mut N: i32 = 0;
        let mut Z: i32 = 0;
        let mut C: i32 = 0;
        let mut V: i32 = 0i32;
        if (siz != 0) {
            st1 = ((t1 as i16) as i32);
            st2 = ((t2 as i16) as i32);
            t1 = ((t1 as u16) as i32);
            t2 = ((t2 as u16) as i32);
            t1 = (t1).wrapping_sub(t2);
            t1 = (t1).wrapping_sub(c_bit);
            C = (((t1).wrapping_shr(16i32 as u32)) & 1i32);
            t1 = (t1 & 65535i32);
            N = (((t1 & 32768i32) != 0i32) as i32);
            Z = ((t1 == 0i32) as i32);
            st1 = (st1).wrapping_sub(st2);
            st1 = (st1).wrapping_sub(c_bit);
            if ((st1 < INT16_MIN) || (st1 > INT16_MAX)) {
                V = 1i32;
            }
        } else {
            st1 = ((t1 as i8) as i32);
            st2 = ((t2 as i8) as i32);
            t1 = ((t1 as u8) as i32);
            t2 = ((t2 as u8) as i32);
            t1 = (t1).wrapping_sub(t2);
            t1 = (t1).wrapping_sub(c_bit);
            C = (((t1).wrapping_shr(8i32 as u32)) & 1i32);
            t1 = (t1 & 255i32);
            N = (((t1 & 128i32) != 0i32) as i32);
            Z = ((t1 == 0i32) as i32);
            st1 = (st1).wrapping_sub(st2);
            st1 = (st1).wrapping_sub(c_bit);
            if ((st1 < INT8_MIN) || (st1 > INT8_MAX)) {
                V = 1i32;
            }
        }
        self.MCU_SetStatus((N as u32), (STATUS_N as u32));
        self.MCU_SetStatus((Z as u32), (STATUS_Z as u32));
        self.MCU_SetStatus((C as u32), (STATUS_C as u32));
        self.MCU_SetStatus((V as u32), (STATUS_V as u32));
        return t1;
    }
    #[inline]
    pub fn MCU_ADD_Common(
        &mut self,
        mut t1: i32,
        mut t2: i32,
        mut c_bit: i32,
        mut siz: u32,
    ) -> i32 {
        let mut st1: i32 = 0;
        let mut st2: i32 = 0;
        let mut N: i32 = 0;
        let mut Z: i32 = 0;
        let mut C: i32 = 0;
        let mut V: i32 = 0i32;
        if (siz != 0) {
            st1 = ((t1 as i16) as i32);
            st2 = ((t2 as i16) as i32);
            t1 = ((t1 as u16) as i32);
            t2 = ((t2 as u16) as i32);
            t1 = (t1).wrapping_add(t2);
            t1 = (t1).wrapping_add(c_bit);
            C = (((t1).wrapping_shr(16i32 as u32)) & 1i32);
            t1 = (t1 & 65535i32);
            N = (((t1 & 32768i32) != 0i32) as i32);
            Z = ((t1 == 0i32) as i32);
            st1 = (st1).wrapping_add(st2);
            st1 = (st1).wrapping_add(c_bit);
            if ((st1 < INT16_MIN) || (st1 > INT16_MAX)) {
                V = 1i32;
            }
        } else {
            st1 = ((t1 as i8) as i32);
            st2 = ((t2 as i8) as i32);
            t1 = ((t1 as u8) as i32);
            t2 = ((t2 as u8) as i32);
            t1 = (t1).wrapping_add(t2);
            t1 = (t1).wrapping_add(c_bit);
            C = (((t1).wrapping_shr(8i32 as u32)) & 1i32);
            t1 = (t1 & 255i32);
            N = (((t1 & 128i32) != 0i32) as i32);
            Z = ((t1 == 0i32) as i32);
            st1 = (st1).wrapping_add(st2);
            st1 = (st1).wrapping_add(c_bit);
            if ((st1 < INT8_MIN) || (st1 > INT8_MAX)) {
                V = 1i32;
            }
        }
        self.MCU_SetStatus((N as u32), (STATUS_N as u32));
        self.MCU_SetStatus((Z as u32), (STATUS_Z as u32));
        self.MCU_SetStatus((C as u32), (STATUS_C as u32));
        self.MCU_SetStatus((V as u32), (STATUS_V as u32));
        return t1;
    }
    #[inline]
    pub fn MCU_Operand_Nop(&mut self, mut operand: u8) {}
    #[inline]
    pub fn MCU_Operand_Sleep(&mut self, mut operand: u8) {
        self.mcu.sleep = (1i32 as u8);
    }
    #[inline]
    pub fn MCU_Operand_NotImplemented(&mut self, mut operand: u8) {
        self.MCU_ErrorTrap();
    }
    #[inline]
    pub fn MCU_LDM(&mut self, mut operand: u8) {
        let mut rlist: u8 = self.MCU_ReadCodeAdvance();
        let mut i: i32 = 0;
        {
            i = 0i32;
            'loop4: while (i < 8i32) {
                if (((rlist as i32) & ((1i32).wrapping_shl(i as u32))) != 0) {
                    let mut data: u16 = self.MCU_PopStack();
                    if (i != 7i32) {
                        self.mcu.r[i as usize] = data;
                    }
                }
                {
                    let old = i;
                    i = i.wrapping_add(1);
                    old
                };
            }
        }
    }
    #[inline]
    pub fn MCU_STM(&mut self, mut operand: u8) {
        let mut rlist: u8 = self.MCU_ReadCodeAdvance();
        let mut i: i32 = 0;
        {
            i = 7i32;
            'loop5: while (i >= 0i32) {
                if (((rlist as i32) & ((1i32).wrapping_shl(i as u32))) != 0) {
                    let mut data: u16 = self.mcu.r[i as usize];
                    if (i == 7i32) {
                        data = ((data as i32).wrapping_sub(2i32) as u16);
                    }
                    self.MCU_PushStack(data);
                }
                {
                    let old = i;
                    i = i.wrapping_sub(1);
                    old
                };
            }
        }
    }
    #[inline]
    pub fn MCU_TRAPA(&mut self, mut operand: u8) {
        let mut opcode: u32 = (self.MCU_ReadCodeAdvance() as u32);
        if ((opcode & (240i32 as u32)) == (16i32 as u32)) {
            self.MCU_Interrupt_TRAPA((opcode & (15i32 as u32)));
        } else {
            self.MCU_ErrorTrap();
        }
    }
    #[inline]
    pub fn MCU_LINK(&mut self, mut operand: u8) {
        if ((operand as i32) == 23i32) {
            let mut data: i16 = ((self.MCU_ReadCodeAdvance() as i8) as i16);
            self.MCU_PushStack(self.mcu.r[6i32 as usize]);
            self.mcu.r[6i32 as usize] = self.mcu.r[7i32 as usize];
            self.mcu.r[7i32 as usize] =
                ((self.mcu.r[7i32 as usize] as i32).wrapping_add((data as i32)) as u16);
        } else {
            if ((operand as i32) == 31i32) {
                let mut dataH: u32 = (self.MCU_ReadCodeAdvance() as u32);
                let mut dataL: u32 = (self.MCU_ReadCodeAdvance() as u32);
                self.MCU_ErrorTrap();
            } else {
                self.MCU_ErrorTrap();
            }
        }
    }
    #[inline]
    pub fn MCU_UNLK(&mut self, mut operand: u8) {
        self.mcu.r[7i32 as usize] = self.mcu.r[6i32 as usize];
        self.mcu.r[6i32 as usize] = self.MCU_PopStack();
    }
    #[inline]
    pub fn MCU_Jump_PJSR(&mut self, mut operand: u8) {
        let mut ocp: u32 = (self.mcu.cp as u32);
        let mut opc: u32 = (self.mcu.pc as u32);
        let mut page: u8 = self.MCU_ReadCodeAdvance();
        let mut address: u16 = 0;
        address = ((self.MCU_ReadCodeAdvance() as i32).wrapping_shl(8i32 as u32) as u16);
        address = (((address as i32) | (self.MCU_ReadCodeAdvance() as i32)) as u16);
        self.MCU_PushStack(self.mcu.pc);
        self.MCU_PushStack((self.mcu.cp as u16));
        self.mcu.cp = page;
        if ((self.mcu.cp as i32) == 39i32) {
            self.mcu.cp = ((self.mcu.cp as i32).wrapping_add(0i32) as u8);
        }
        self.mcu.pc = address;
    }
    #[inline]
    pub fn MCU_Jump_JSR(&mut self, mut operand: u8) {
        let mut address: u16 = 0;
        address = ((self.MCU_ReadCodeAdvance() as i32).wrapping_shl(8i32 as u32) as u16);
        address = (((address as i32) | (self.MCU_ReadCodeAdvance() as i32)) as u16);
        self.MCU_PushStack(self.mcu.pc);
        self.mcu.pc = address;
    }
    #[inline]
    pub fn MCU_Jump_RTE(&mut self, mut operand: u8) {
        self.mcu.sr = self.MCU_PopStack();
        self.mcu.cp = (self.MCU_PopStack() as u8);
        self.mcu.pc = self.MCU_PopStack();
        self.mcu.ex_ignore = (1i32 as u8);
    }
    #[inline]
    pub fn MCU_Jump_Bcc(&mut self, operand: u8) {
        // Each pair of condition codes tests a predicate and its inverse.
        // Precompute one mask of taken branches per N/Z/V/C combination.
        const TAKEN: [u16; 16] = {
            let mut masks = [0; 16];
            let mut sr = 0;
            while sr < 16 {
                let n = sr & STATUS_N != 0;
                let z = sr & STATUS_Z != 0;
                let v = sr & STATUS_V != 0;
                let c = sr & STATUS_C != 0;
                let even = [true, !(c || z), !c, !z, !v, !n, n == v, !z && n == v];
                let mut pair = 0;
                while pair < 8 {
                    masks[sr as usize] |= 1 << (2 * pair + !even[pair] as usize);
                    pair += 1;
                }
                sr += 1;
            }
            masks
        };

        let first = self.MCU_ReadCodeAdvance();
        let disp = if operand & 16 != 0 {
            u16::from_be_bytes([first, self.MCU_ReadCodeAdvance()])
        } else {
            first as i8 as u16
        };
        if TAKEN[(self.mcu.sr & 15) as usize] & (1 << (operand & 15)) != 0 {
            self.mcu.pc = self.mcu.pc.wrapping_add(disp);
        }
    }
    #[inline]
    pub fn MCU_Jump_RTS(&mut self, mut operand: u8) {
        self.mcu.pc = self.MCU_PopStack();
    }
    #[inline]
    pub fn MCU_Jump_RTD(&mut self, mut operand: u8) {
        let mut imm: i16 = ((self.MCU_ReadCodeAdvance() as i8) as i16);
        self.mcu.pc = self.MCU_PopStack();
        if ((operand as i32) == 20i32) {
            self.mcu.r[7i32 as usize] =
                ((self.mcu.r[7i32 as usize] as i32).wrapping_add((imm as i32)) as u16);
            if (((self.mcu.r[7i32 as usize] as i32) & 1i32) != 0) {
                self.MCU_ErrorTrap();
            }
        } else {
            if ((operand as i32) == 28i32) {
                self.MCU_ErrorTrap();
            } else {
                self.MCU_ErrorTrap();
            }
        }
    }
    #[inline]
    pub fn MCU_Jump_JMP(&mut self, mut operand: u8) {
        if ((operand as i32) == 17i32) {
            let mut opcode: u8 = self.MCU_ReadCodeAdvance();
            let mut opcode_h: u8 = ((opcode as i32).wrapping_shr(3i32 as u32) as u8);
            let mut opcode_l: u8 = (((opcode as i32) & 7i32) as u8);
            if ((opcode as i32) == 25i32) {
                self.mcu.cp = (self.MCU_PopStack() as u8);
                self.mcu.pc = self.MCU_PopStack();
            } else {
                if ((opcode_h as i32) == 24i32) {
                    self.mcu.cp = (((self.mcu.r[opcode_l as usize] as i32) & 255i32) as u8);
                    self.mcu.pc = self.mcu.r[(opcode_l as i32).wrapping_add(1i32) as usize];
                } else {
                    if ((opcode_h as i32) == 25i32) {
                        self.MCU_PushStack(self.mcu.pc);
                        self.MCU_PushStack((self.mcu.cp as u16));
                        opcode_l = (((opcode_l as i32) & !1i32) as u8);
                        self.mcu.cp = (((self.mcu.r[opcode_l as usize] as i32) & 255i32) as u8);
                        self.mcu.pc = self.mcu.r[(opcode_l as i32).wrapping_add(1i32) as usize];
                    } else {
                        if ((opcode_h as i32) == 26i32) {
                            self.mcu.pc = self.mcu.r[opcode_l as usize];
                        } else {
                            if ((opcode_h as i32) == 27i32) {
                                self.MCU_PushStack(self.mcu.pc);
                                self.mcu.pc = self.mcu.r[opcode_l as usize];
                            } else {
                                if ((opcode_h as i32) == 28i32) {
                                    self.mcu.pc = ((self.mcu.r[opcode_l as usize] as i32)
                                        .wrapping_add((self.MCU_ReadCodeAdvance() as i32))
                                        as u16);
                                } else {
                                    if ((opcode_h as i32) == 30i32) {
                                        let mut addr: u32 = 0;
                                        addr = ((self.MCU_ReadCodeAdvance() as i32)
                                            .wrapping_shl(8i32 as u32)
                                            as u32);
                                        addr = (addr | (self.MCU_ReadCodeAdvance() as u32));
                                        self.mcu.pc = ((self.mcu.r[opcode_l as usize] as u32)
                                            .wrapping_add(addr)
                                            as u16);
                                    } else {
                                        self.MCU_ErrorTrap();
                                    }
                                }
                            }
                        }
                    }
                }
            }
        } else {
            if ((operand as i32) == 1i32) {
                let mut opcode: u8 = self.MCU_ReadCodeAdvance();
                let mut reg: u8 = (((opcode as i32) & 7i32) as u8);
                opcode = ((opcode as i32).wrapping_shr(3i32 as u32) as u8);
                if ((opcode as i32) == 23i32) {
                    let mut disp: u16 = ((self.MCU_ReadCodeAdvance() as i8) as u16);
                    {
                        let old = self.mcu.r[reg as usize];
                        self.mcu.r[reg as usize] = self.mcu.r[reg as usize].wrapping_sub(1);
                        old
                    };
                    if ((self.mcu.r[reg as usize] as i32) != 65535i32) {
                        self.mcu.pc = ((self.mcu.pc as i32).wrapping_add((disp as i32)) as u16);
                    }
                } else {
                    self.MCU_ErrorTrap();
                }
            } else {
                if ((operand as i32) == 16i32) {
                    let mut addr: u32 = 0;
                    addr = ((self.MCU_ReadCodeAdvance() as i32).wrapping_shl(8i32 as u32) as u32);
                    addr = (addr | (self.MCU_ReadCodeAdvance() as u32));
                    self.mcu.pc = (addr as u16);
                } else {
                    if ((operand as i32) == 6i32) {
                        let mut opcode: u8 = self.MCU_ReadCodeAdvance();
                        let mut reg: u8 = (((opcode as i32) & 7i32) as u8);
                        opcode = ((opcode as i32).wrapping_shr(3i32 as u32) as u8);
                        if ((opcode as i32) == 23i32) {
                            let mut disp: u16 = ((self.MCU_ReadCodeAdvance() as i8) as u16);
                            let mut Z: u32 =
                                ((((self.mcu.sr as i32) & (STATUS_Z as i32)) != 0i32) as u32);
                            if (Z != 0) {
                                {
                                    let old = self.mcu.r[reg as usize];
                                    self.mcu.r[reg as usize] =
                                        self.mcu.r[reg as usize].wrapping_sub(1);
                                    old
                                };
                                if ((self.mcu.r[reg as usize] as i32) != 65535i32) {
                                    self.mcu.pc =
                                        ((self.mcu.pc as i32).wrapping_add((disp as i32)) as u16);
                                }
                            }
                        } else {
                            self.MCU_ErrorTrap();
                        }
                    } else {
                        if ((operand as i32) == 7i32) {
                            let mut opcode: u8 = self.MCU_ReadCodeAdvance();
                            let mut reg: u8 = (((opcode as i32) & 7i32) as u8);
                            opcode = ((opcode as i32).wrapping_shr(3i32 as u32) as u8);
                            if ((opcode as i32) == 23i32) {
                                let mut disp: u16 = ((self.MCU_ReadCodeAdvance() as i8) as u16);
                                let mut Z: u32 =
                                    ((((self.mcu.sr as i32) & (STATUS_Z as i32)) != 0i32) as u32);
                                if !(Z != 0) {
                                    {
                                        let old = self.mcu.r[reg as usize];
                                        self.mcu.r[reg as usize] =
                                            self.mcu.r[reg as usize].wrapping_sub(1);
                                        old
                                    };
                                    if ((self.mcu.r[reg as usize] as i32) != 65535i32) {
                                        self.mcu.pc = ((self.mcu.pc as i32)
                                            .wrapping_add((disp as i32))
                                            as u16);
                                    }
                                }
                            } else {
                                self.MCU_ErrorTrap();
                            }
                        } else {
                            self.MCU_ErrorTrap();
                        }
                    }
                }
            }
        }
    }
    #[inline]
    pub fn MCU_Jump_BSR(&mut self, mut operand: u8) {
        let mut disp: u16 = 0;
        if ((operand as i32) == 14i32) {
            disp = ((self.MCU_ReadCodeAdvance() as i8) as u16);
        } else {
            disp = ((self.MCU_ReadCodeAdvance() as i32).wrapping_shl(8i32 as u32) as u16);
            disp = (((disp as i32) | (self.MCU_ReadCodeAdvance() as i32)) as u16);
        }
        self.MCU_PushStack(self.mcu.pc);
        self.mcu.pc = ((self.mcu.pc as i32).wrapping_add((disp as i32)) as u16);
    }
    #[inline]
    pub fn MCU_Jump_PJMP(&mut self, mut operand: u8) {
        let mut page: u8 = 0;
        let mut address: u16 = 0;
        page = self.MCU_ReadCodeAdvance();
        address = ((self.MCU_ReadCodeAdvance() as i32).wrapping_shl(8i32 as u32) as u16);
        address = (((address as i32) | (self.MCU_ReadCodeAdvance() as i32)) as u16);
        self.mcu.cp = page;
        self.mcu.pc = address;
    }
    #[inline]
    pub fn MCU_Operand_Read(&mut self) -> u32 {
        'switch9: {
            match self.operand_type {
                v if v == (GENERAL_DIRECT as u32) => {
                    if (self.operand_size != 0) {
                        return (self.mcu.r[self.operand_reg as usize] as u32);
                    }
                    return (((self.mcu.r[self.operand_reg as usize] as i32) & 255i32) as u32);
                }
                v if v == (GENERAL_INDIRECT as u32) || v == (GENERAL_ABSOLUTE as u32) => {
                    if (self.operand_size != 0) {
                        if (((self.operand_ea as i32) & 1i32) != 0) {
                            self.MCU_Interrupt_Exception((EXCEPTION_SOURCE_ADDRESS_ERROR as u32));
                        }
                        return (self
                            .MCU_Read16(self.MCU_GetAddress(self.operand_ep, self.operand_ea))
                            as u32);
                    }
                    return (self.MCU_Read(self.MCU_GetAddress(self.operand_ep, self.operand_ea))
                        as u32);
                }
                v if v == (GENERAL_IMMEDIATE as u32) => {
                    return (self.operand_data as u32);
                }
                _ => {}
            }
        }
        return (0i32 as u32);
    }
    #[inline]
    pub fn MCU_Operand_Write(&mut self, mut data: u32) {
        'switch10: {
            match self.operand_type {
                v if v == (GENERAL_DIRECT as u32) => {
                    if (self.operand_size != 0) {
                        self.mcu.r[self.operand_reg as usize] = (data as u16);
                    } else {
                        self.mcu.r[self.operand_reg as usize] =
                            (((self.mcu.r[self.operand_reg as usize] as i32) & !255i32) as u16);
                        self.mcu.r[self.operand_reg as usize] =
                            (((self.mcu.r[self.operand_reg as usize] as u32)
                                | (data & (255i32 as u32))) as u16);
                    }
                    break 'switch10;
                }
                v if v == (GENERAL_INDIRECT as u32) || v == (GENERAL_ABSOLUTE as u32) => {
                    if (self.operand_size != 0) {
                        if (((self.operand_ea as i32) & 1i32) != 0) {
                            self.MCU_Interrupt_Exception((EXCEPTION_SOURCE_ADDRESS_ERROR as u32));
                        }
                        self.MCU_Write16(
                            self.MCU_GetAddress(self.operand_ep, self.operand_ea),
                            (data as u16),
                        );
                    } else {
                        self.MCU_Write(
                            self.MCU_GetAddress(self.operand_ep, self.operand_ea),
                            (data as u8),
                        );
                    }
                    break 'switch10;
                }
                v if v == (GENERAL_IMMEDIATE as u32) => {
                    self.MCU_Interrupt_Exception((EXCEPTION_SOURCE_INVALID_INSTRUCTION as u32));
                    break 'switch10;
                }
                _ => {}
            }
        }
    }
    #[inline]
    pub fn MCU_Operand_General(&mut self, mut operand: u8) {
        let mut kind: u32 = (GENERAL_DIRECT as u32);
        let mut disp: u32 = (0i32 as u32);
        let mut increase: u32 = (INCREASE_NONE as u32);
        let mut reg: u32 = (0i32 as u32);
        let mut siz: u32 = (OPERAND_BYTE as u32);
        let mut data: u32 = (0i32 as u32);
        let mut addr: u32 = (0i32 as u32);
        let mut addrpage: u32 = (0i32 as u32);
        let mut ea: u32 = (0i32 as u32);
        let mut ep: u32 = (0i32 as u32);
        let mut opcode: u8 = 0;
        let mut opcode_reg: u8 = 0;
        if (((operand as i32) & 8i32) != 0) {
            siz = (OPERAND_WORD as u32);
        } else {
            siz = (OPERAND_BYTE as u32);
        }
        reg = (((operand as i32) & 7i32) as u32);
        'switch11: {
            match ((operand as i32) & 240i32) {
                v if v == (160i32 as i32) => {
                    kind = (GENERAL_DIRECT as u32);
                    break 'switch11;
                }
                v if v == (208i32 as i32) => {
                    kind = (GENERAL_INDIRECT as u32);
                    break 'switch11;
                }
                v if v == (224i32 as i32) => {
                    kind = (GENERAL_INDIRECT as u32);
                    disp = ((self.MCU_ReadCodeAdvance() as i8) as u32);
                    break 'switch11;
                }
                v if v == (240i32 as i32) => {
                    kind = (GENERAL_INDIRECT as u32);
                    disp = (self.MCU_ReadCodeAdvance() as u32);
                    disp = (disp).wrapping_shl((8i32 as u32) as u32);
                    disp = (disp | (self.MCU_ReadCodeAdvance() as u32));
                    break 'switch11;
                }
                v if v == (176i32 as i32) => {
                    kind = (GENERAL_INDIRECT as u32);
                    increase = (INCREASE_DECREASE as u32);
                    break 'switch11;
                }
                v if v == (192i32 as i32) => {
                    kind = (GENERAL_INDIRECT as u32);
                    increase = (INCREASE_INCREASE as u32);
                    break 'switch11;
                }
                v if v == (0i32 as i32) => {
                    if (reg == (5i32 as u32)) {
                        kind = (GENERAL_ABSOLUTE as u32);
                        addr = ((self.mcu.br as i32).wrapping_shl(8i32 as u32) as u32);
                        addr = (addr | (self.MCU_ReadCodeAdvance() as u32));
                        addrpage = (0i32 as u32);
                    } else {
                        if (reg == (4i32 as u32)) {
                            kind = (GENERAL_IMMEDIATE as u32);
                            data = (self.MCU_ReadCodeAdvance() as u32);
                            if (siz != 0) {
                                data = (data).wrapping_shl((8i32 as u32) as u32);
                                data = (data | (self.MCU_ReadCodeAdvance() as u32));
                            }
                        }
                    }
                    break 'switch11;
                }
                v if v == (16i32 as i32) => {
                    if (reg == (5i32 as u32)) {
                        kind = (GENERAL_ABSOLUTE as u32);
                        addr =
                            ((self.MCU_ReadCodeAdvance() as i32).wrapping_shl(8i32 as u32) as u32);
                        addr = (addr | (self.MCU_ReadCodeAdvance() as u32));
                        addrpage = (self.mcu.dp as u32);
                    }
                    break 'switch11;
                }
                _ => {}
            }
        }
        if (kind == (GENERAL_INDIRECT as u32)) {
            if (increase == (INCREASE_DECREASE as u32)) {
                if ((siz != 0) || (reg == (7i32 as u32))) {
                    self.mcu.r[reg as usize] =
                        ((self.mcu.r[reg as usize] as i32).wrapping_sub(2i32) as u16);
                } else {
                    self.mcu.r[reg as usize] =
                        ((self.mcu.r[reg as usize] as i32).wrapping_sub(1i32) as u16);
                }
            }
            ea = (self.mcu.r[reg as usize] as u32).wrapping_add(disp);
            if (increase == (INCREASE_INCREASE as u32)) {
                if ((siz != 0) || (reg == (7i32 as u32))) {
                    self.mcu.r[reg as usize] =
                        ((self.mcu.r[reg as usize] as i32).wrapping_add(2i32) as u16);
                } else {
                    self.mcu.r[reg as usize] =
                        ((self.mcu.r[reg as usize] as i32).wrapping_add(1i32) as u16);
                }
            }
            ea = (ea & (65535i32 as u32));
            ep = (self.MCU_GetPageForRegister(reg) & (255i32 as u32));
        } else {
            if (kind == (GENERAL_ABSOLUTE as u32)) {
                ea = (addr & (65535i32 as u32));
                ep = (addrpage & (255i32 as u32));
            }
        }
        opcode = self.MCU_ReadCodeAdvance();
        self.opcode_extended = (((opcode as i32) == 0i32) as u8);
        if (self.opcode_extended != 0) {
            opcode = self.MCU_ReadCodeAdvance();
        }
        opcode_reg = (((opcode as i32) & 7i32) as u8);
        opcode = ((opcode as i32).wrapping_shr(3i32 as u32) as u8);
        self.operand_type = kind;
        self.operand_ea = (ea as u16);
        self.operand_ep = (ep as u8);
        self.operand_size = (siz as u8);
        self.operand_reg = (reg as u8);
        self.operand_data = (data as u16);
        self.operand_status = (0i32 as u8);
        self.dispatch_opcode(opcode as usize, opcode, opcode_reg);
    }
    #[inline]
    pub fn MCU_SetStatusCommon(&mut self, mut val: u32, mut siz: u32) {
        if (siz != 0) {
            val = (val & (65535i32 as u32));
        } else {
            val = (val & (255i32 as u32));
        }
        if (siz != 0) {
            self.MCU_SetStatus((val & (32768i32 as u32)), (STATUS_N as u32));
        } else {
            self.MCU_SetStatus((val & (128i32 as u32)), (STATUS_N as u32));
        }
        self.MCU_SetStatus(((val == (0i32 as u32)) as u32), (STATUS_Z as u32));
        self.MCU_SetStatus((0i32 as u32), (STATUS_V as u32));
    }
    #[inline]
    pub fn MCU_Opcode_Short_NotImplemented(&mut self, mut opcode: u8) {
        self.MCU_ErrorTrap();
    }
    #[inline]
    pub fn MCU_Opcode_Short_MOVE(&mut self, mut opcode: u8) {
        let mut reg: u32 = (((opcode as i32) & 7i32) as u32);
        let mut data: u8 = self.MCU_ReadCodeAdvance();
        self.mcu.r[reg as usize] = (((self.mcu.r[reg as usize] as i32) & !255i32) as u16);
        self.mcu.r[reg as usize] = (((self.mcu.r[reg as usize] as i32) | (data as i32)) as u16);
        self.MCU_SetStatusCommon((data as u32), (0i32 as u32));
    }
    #[inline]
    pub fn MCU_Opcode_Short_MOVI(&mut self, mut opcode: u8) {
        let mut reg: u32 = (((opcode as i32) & 7i32) as u32);
        let mut data: u16 = 0;
        data = ((self.MCU_ReadCodeAdvance() as i32).wrapping_shl(8i32 as u32) as u16);
        data = (((data as i32) | (self.MCU_ReadCodeAdvance() as i32)) as u16);
        self.mcu.r[reg as usize] = data;
        self.MCU_SetStatusCommon((data as u32), (1i32 as u32));
    }
    #[inline]
    pub fn MCU_Opcode_Short_MOVF(&mut self, mut opcode: u8) {
        let mut reg: u32 = (((opcode as i32) & 7i32) as u32);
        let mut siz: u32 = ((((opcode as i32) & 8i32) != 0i32) as u32);
        let mut disp: i8 = (self.MCU_ReadCodeAdvance() as i8);
        let mut addr: u32 =
            ((((self.mcu.r[6i32 as usize] as i32).wrapping_add((disp as i32))) & 65535i32) as u32);
        addr = (addr | ((self.mcu.tp as i32).wrapping_shl(16i32 as u32) as u32));
        if (((opcode as i32) & 16i32) == 0i32) {
            let mut data: u16 = 0;
            if (siz != 0) {
                data = self.MCU_Read16(addr);
                self.mcu.r[reg as usize] = (((self.mcu.r[reg as usize] as i32) & !255i32) as u16);
                self.mcu.r[reg as usize] =
                    (((self.mcu.r[reg as usize] as i32) | (data as i32)) as u16);
                self.MCU_SetStatusCommon((data as u32), (0i32 as u32));
            } else {
                data = (self.MCU_Read(addr) as u16);
                self.mcu.r[reg as usize] = data;
                self.MCU_SetStatusCommon((data as u32), (1i32 as u32));
            }
        } else {
            let mut data: u16 = 0;
            if (siz != 0) {
                data = (((self.mcu.r[reg as usize] as i32) & 255i32) as u16);
                self.MCU_Write(addr, (data as u8));
                self.MCU_SetStatusCommon((data as u32), (0i32 as u32));
            } else {
                data = self.mcu.r[reg as usize];
                self.MCU_Write16(addr, data);
                self.MCU_SetStatusCommon((data as u32), (1i32 as u32));
            }
        }
    }
    #[inline]
    pub fn MCU_Opcode_Short_MOVL(&mut self, mut opcode: u8) {
        let mut reg: u32 = (((opcode as i32) & 7i32) as u32);
        let mut siz: u32 = ((((opcode as i32) & 8i32) != 0i32) as u32);
        let mut addr: u16 = ((self.mcu.br as i32).wrapping_shl(8i32 as u32) as u16);
        let mut data: u32 = 0;
        addr = (((addr as i32) | (self.MCU_ReadCodeAdvance() as i32)) as u16);
        if (siz != 0) {
            if (((addr as i32) & 1i32) != 0) {
                self.MCU_Interrupt_Exception((EXCEPTION_SOURCE_ADDRESS_ERROR as u32));
            }
            data = (self.MCU_Read16((addr as u32)) as u32);
            self.mcu.r[reg as usize] = (data as u16);
            self.MCU_SetStatusCommon(data, (1i32 as u32));
        } else {
            data = (self.MCU_Read((addr as u32)) as u32);
            self.mcu.r[reg as usize] = (((self.mcu.r[reg as usize] as i32) & !255i32) as u16);
            self.mcu.r[reg as usize] = (((self.mcu.r[reg as usize] as u32) | data) as u16);
            self.MCU_SetStatusCommon(data, (0i32 as u32));
        }
    }
    #[inline]
    pub fn MCU_Opcode_Short_MOVS(&mut self, mut opcode: u8) {
        let mut reg: u32 = (((opcode as i32) & 7i32) as u32);
        let mut siz: u32 = ((((opcode as i32) & 8i32) != 0i32) as u32);
        let mut addr: u16 = ((self.mcu.br as i32).wrapping_shl(8i32 as u32) as u16);
        let mut data: u32 = 0;
        addr = (((addr as i32) | (self.MCU_ReadCodeAdvance() as i32)) as u16);
        if (siz != 0) {
            if (((addr as i32) & 1i32) != 0) {
                self.MCU_Interrupt_Exception((EXCEPTION_SOURCE_ADDRESS_ERROR as u32));
            }
            data = (self.mcu.r[reg as usize] as u32);
            self.MCU_Write16((addr as u32), (data as u16));
            self.MCU_SetStatusCommon(data, (1i32 as u32));
        } else {
            data = (((self.mcu.r[reg as usize] as i32) & 255i32) as u32);
            self.MCU_Write((addr as u32), (data as u8));
            self.MCU_SetStatusCommon(data, (0i32 as u32));
        }
    }
    #[inline]
    pub fn MCU_Opcode_Short_CMP(&mut self, mut opcode: u8) {
        let mut reg: u32 = (((opcode as i32) & 7i32) as u32);
        let mut siz: u32 = ((((opcode as i32) & 8i32) != 0i32) as u32);
        let mut t1: i32 = 0;
        let mut t2: i32 = 0;
        if (siz != 0) {
            t2 = (self.MCU_ReadCodeAdvance() as i32).wrapping_shl(8i32 as u32);
            t2 = (t2 | (self.MCU_ReadCodeAdvance() as i32));
        } else {
            t2 = (self.MCU_ReadCodeAdvance() as i32);
        }
        t1 = (self.mcu.r[reg as usize] as i32);
        self.MCU_SUB_Common(t1, t2, 0i32, siz);
    }
    #[inline]
    pub fn MCU_Opcode_NotImplemented(&mut self, mut opcode: u8, mut opcode_reg: u8) {
        self.MCU_ErrorTrap();
    }
    #[inline]
    pub fn MCU_Opcode_MOVG_Immediate(&mut self, mut opcode: u8, mut opcode_reg: u8) {
        let mut data: u32 = 0;
        if (((opcode_reg as i32) == 6i32)
            && ((self.operand_type == (GENERAL_INDIRECT as u32))
                || (self.operand_type == (GENERAL_ABSOLUTE as u32))))
        {
            data = ((self.MCU_ReadCodeAdvance() as i8) as u32);
            self.MCU_Operand_Write(data);
            self.MCU_SetStatusCommon(data, (self.operand_size as u32));
        } else {
            if (((opcode_reg as i32) == 7i32)
                && ((self.operand_type == (GENERAL_INDIRECT as u32))
                    || (self.operand_type == (GENERAL_ABSOLUTE as u32))))
            {
                data = ((self.MCU_ReadCodeAdvance() as i32).wrapping_shl(8i32 as u32) as u32);
                data = (data | (self.MCU_ReadCodeAdvance() as u32));
                self.MCU_Operand_Write(data);
                self.MCU_SetStatusCommon(data, (self.operand_size as u32));
            } else {
                if ((((opcode_reg as i32) == 4i32)
                    && ((self.operand_type == (GENERAL_INDIRECT as u32))
                        || (self.operand_type == (GENERAL_ABSOLUTE as u32))))
                    && ((self.operand_size as i32) == (OPERAND_BYTE as i32)))
                {
                    let mut t1: u32 = self.MCU_Operand_Read();
                    let mut t2: u32 = (self.MCU_ReadCodeAdvance() as u32);
                    self.MCU_SUB_Common((t1 as i32), (t2 as i32), 0i32, (OPERAND_BYTE as u32));
                } else {
                    if ((((opcode_reg as i32) == 4i32)
                        && ((self.operand_type == (GENERAL_INDIRECT as u32))
                            || (self.operand_type == (GENERAL_ABSOLUTE as u32))))
                        && ((self.operand_size as i32) == (OPERAND_WORD as i32)))
                    {
                        let mut t1: u32 = self.MCU_Operand_Read();
                        let mut t2: u32 = (((self.MCU_ReadCodeAdvance() as i8) as u16) as u32);
                        self.MCU_SUB_Common((t1 as i32), (t2 as i32), 0i32, (OPERAND_WORD as u32));
                    } else {
                        if ((((opcode_reg as i32) == 5i32)
                            && ((self.operand_type == (GENERAL_INDIRECT as u32))
                                || (self.operand_type == (GENERAL_ABSOLUTE as u32))))
                            && ((self.operand_size as i32) == (OPERAND_WORD as i32)))
                        {
                            let mut t1: u32 = 0;
                            let mut t2: u32 = 0;
                            t1 = self.MCU_Operand_Read();
                            t2 = ((self.MCU_ReadCodeAdvance() as i32).wrapping_shl(8i32 as u32)
                                as u32);
                            t2 = (t2 | (self.MCU_ReadCodeAdvance() as u32));
                            self.MCU_SUB_Common(
                                (t1 as i32),
                                (t2 as i32),
                                0i32,
                                (OPERAND_WORD as u32),
                            );
                        } else {
                            if ((((opcode_reg as i32) == 5i32)
                                && ((self.operand_type == (GENERAL_INDIRECT as u32))
                                    || (self.operand_type == (GENERAL_ABSOLUTE as u32))))
                                && ((self.operand_size as i32) == (OPERAND_BYTE as i32)))
                            {
                                let mut t1: u32 = 0;
                                let mut t2: u32 = 0;
                                t1 = self.MCU_Operand_Read();
                                t2 = ((self.MCU_ReadCodeAdvance() as i32).wrapping_shl(8i32 as u32)
                                    as u32);
                                t2 = (t2 | (self.MCU_ReadCodeAdvance() as u32));
                                self.MCU_SUB_Common(
                                    (t1 as i32),
                                    (t2 as i32),
                                    0i32,
                                    (OPERAND_BYTE as u32),
                                );
                            } else {
                                self.MCU_ErrorTrap();
                            }
                        }
                    }
                }
            }
        }
    }
    #[inline]
    pub fn MCU_Opcode_BSET_ORC(&mut self, mut opcode: u8, mut opcode_reg: u8) {
        if (self.operand_type == (GENERAL_IMMEDIATE as u32)) {
            let mut data: u32 = self.MCU_Operand_Read();
            let mut val: u32 =
                self.MCU_ControlRegisterRead((opcode_reg as u32), (self.operand_size as u32));
            val = (val | data);
            self.MCU_ControlRegisterWrite((opcode_reg as u32), (self.operand_size as u32), val);
            if ((opcode_reg as i32) >= 2i32) {
                self.MCU_SetStatusCommon(val, (self.operand_size as u32));
            }
            self.mcu.ex_ignore = (1i32 as u8);
        } else {
            let mut data: u32 = self.MCU_Operand_Read();
            let mut bit: u32 = (((self.mcu.r[opcode_reg as usize] as i32) & 15i32) as u32);
            self.MCU_SetStatus(
                (((data & (((1i32).wrapping_shl(bit as u32)) as u32)) == (0i32 as u32)) as u32),
                (STATUS_Z as u32),
            );
            data = (data | ((1i32).wrapping_shl(bit as u32) as u32));
            self.MCU_Operand_Write(data);
        }
    }
    #[inline]
    pub fn MCU_Opcode_BCLR_ANDC(&mut self, mut opcode: u8, mut opcode_reg: u8) {
        if (self.operand_type == (GENERAL_IMMEDIATE as u32)) {
            let mut data: u32 = self.MCU_Operand_Read();
            let mut val: u32 =
                self.MCU_ControlRegisterRead((opcode_reg as u32), (self.operand_size as u32));
            val = (val & data);
            self.MCU_ControlRegisterWrite((opcode_reg as u32), (self.operand_size as u32), val);
            if ((opcode_reg as i32) >= 2i32) {
                self.MCU_SetStatusCommon(val, (self.operand_size as u32));
            }
            self.mcu.ex_ignore = (1i32 as u8);
        } else {
            let mut data: u32 = self.MCU_Operand_Read();
            let mut bit: u32 = (((self.mcu.r[opcode_reg as usize] as i32) & 15i32) as u32);
            self.MCU_SetStatus(
                (((data & (((1i32).wrapping_shl(bit as u32)) as u32)) == (0i32 as u32)) as u32),
                (STATUS_Z as u32),
            );
            data = (data & (!((1i32).wrapping_shl(bit as u32)) as u32));
            self.MCU_Operand_Write(data);
        }
    }
    #[inline]
    pub fn MCU_Opcode_BTST(&mut self, mut opcode: u8, mut opcode_reg: u8) {
        if (self.operand_type != (GENERAL_IMMEDIATE as u32)) {
            let mut data: u32 = self.MCU_Operand_Read();
            let mut bit: u32 = (((self.mcu.r[opcode_reg as usize] as i32) & 15i32) as u32);
            self.MCU_SetStatus(
                (((data & (((1i32).wrapping_shl(bit as u32)) as u32)) == (0i32 as u32)) as u32),
                (STATUS_Z as u32),
            );
        } else {
            self.MCU_ErrorTrap();
        }
    }
    #[inline]
    pub fn MCU_Opcode_CLR(&mut self, mut opcode: u8, mut opcode_reg: u8) {
        if (((opcode_reg as i32) == 3i32) && (self.operand_type != (GENERAL_IMMEDIATE as u32))) {
            self.MCU_Operand_Write((0i32 as u32));
            self.MCU_SetStatus((0i32 as u32), (STATUS_N as u32));
            self.MCU_SetStatus((1i32 as u32), (STATUS_Z as u32));
            self.MCU_SetStatus((0i32 as u32), (STATUS_V as u32));
            self.MCU_SetStatus((0i32 as u32), (STATUS_C as u32));
        } else {
            if (((opcode_reg as i32) == 6i32) && (self.operand_type != (GENERAL_IMMEDIATE as u32)))
            {
                let mut data: u32 = self.MCU_Operand_Read();
                self.MCU_SetStatusCommon(data, (self.operand_size as u32));
                self.MCU_SetStatus((0i32 as u32), (STATUS_C as u32));
            } else {
                if ((((opcode_reg as i32) == 2i32)
                    && (self.operand_type == (GENERAL_DIRECT as u32)))
                    && ((self.operand_size as i32) == 0i32))
                {
                    let mut data: u32 = ((self.mcu.r[self.operand_reg as usize] as u8) as u32);
                    self.mcu.r[self.operand_reg as usize] = (data as u16);
                    self.MCU_SetStatus((0i32 as u32), (STATUS_N as u32));
                    self.MCU_SetStatus(((data == (0i32 as u32)) as u32), (STATUS_Z as u32));
                    self.MCU_SetStatus((0i32 as u32), (STATUS_V as u32));
                    self.MCU_SetStatus((0i32 as u32), (STATUS_C as u32));
                } else {
                    if ((((opcode_reg as i32) == 0i32)
                        && (self.operand_type == (GENERAL_DIRECT as u32)))
                        && ((self.operand_size as i32) == 0i32))
                    {
                        let mut data: u32 = (self.mcu.r[self.operand_reg as usize] as u32);
                        let mut data_h: u32 = (data).wrapping_shr(8i32 as u32);
                        let mut data_l: u32 = (data & (255i32 as u32));
                        data = (((data_l).wrapping_shl(8i32 as u32)) | data_h);
                        self.mcu.r[self.operand_reg as usize] = (data as u16);
                        self.MCU_SetStatusCommon(data, (OPERAND_WORD as u32));
                    } else {
                        if (((opcode_reg as i32) == 5i32)
                            && (self.operand_type != (GENERAL_IMMEDIATE as u32)))
                        {
                            let mut data: u32 = self.MCU_Operand_Read();
                            data = !data;
                            self.MCU_Operand_Write(data);
                            self.MCU_SetStatusCommon(data, (self.operand_size as u32));
                        } else {
                            if (((opcode_reg as i32) == 4i32)
                                && (self.operand_type != (GENERAL_IMMEDIATE as u32)))
                            {
                                let mut data: u32 = self.MCU_Operand_Read();
                                data = (self.MCU_SUB_Common(
                                    0i32,
                                    (data as i32),
                                    0i32,
                                    (self.operand_size as u32),
                                ) as u32);
                                self.MCU_Operand_Write(data);
                            } else {
                                if ((((opcode_reg as i32) == 1i32)
                                    && (self.operand_type == (GENERAL_DIRECT as u32)))
                                    && ((self.operand_size as i32) == 0i32))
                                {
                                    let mut data: u32 =
                                        (self.mcu.r[self.operand_reg as usize] as u32);
                                    self.mcu.r[self.operand_reg as usize] = ((data as i8) as u16);
                                    self.MCU_SetStatusCommon(data, (OPERAND_WORD as u32));
                                } else {
                                    self.MCU_ErrorTrap();
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    #[inline]
    pub fn MCU_Opcode_LDC(&mut self, mut opcode: u8, mut opcode_reg: u8) {
        if (((self.operand_reg as i32) == 7i32) && ((opcode_reg as i32) == 4i32)) {
            self.operand_size = (1i32 as u8);
            let mut data: u32 = self.MCU_Operand_Read();
            self.MCU_ControlRegisterWrite((4i32 as u32), (0i32 as u32), (data & (255i32 as u32)));
            self.MCU_ControlRegisterWrite(
                (5i32 as u32),
                (0i32 as u32),
                (data).wrapping_shr(8i32 as u32),
            );
        } else {
            let mut data: u32 = self.MCU_Operand_Read();
            self.MCU_ControlRegisterWrite((opcode_reg as u32), (self.operand_size as u32), data);
        }
        self.mcu.ex_ignore = (1i32 as u8);
    }
    #[inline]
    pub fn MCU_Opcode_STC(&mut self, mut opcode: u8, mut opcode_reg: u8) {
        if (((self.operand_reg as i32) == 7i32) && ((opcode_reg as i32) == 4i32)) {
            self.operand_size = (1i32 as u8);
            let mut dataL: u32 = self.MCU_ControlRegisterRead((4i32 as u32), (0i32 as u32));
            let mut dataH: u32 = self.MCU_ControlRegisterRead((5i32 as u32), (0i32 as u32));
            self.MCU_Operand_Write((dataL | (dataH).wrapping_shl(8i32 as u32)));
        } else {
            let mut data: u32 =
                self.MCU_ControlRegisterRead((opcode_reg as u32), (self.operand_size as u32));
            self.MCU_Operand_Write(data);
        }
    }
    #[inline]
    pub fn MCU_Opcode_BSET(&mut self, mut opcode: u8, mut opcode_reg: u8) {
        if (self.operand_type != (GENERAL_IMMEDIATE as u32)) {
            let mut data: u32 = self.MCU_Operand_Read();
            let mut bit: u32 = (((opcode_reg as i32)
                | (((opcode as i32) & 1i32).wrapping_shl(3i32 as u32)))
                as u32);
            self.MCU_SetStatus(
                (((data & (((1i32).wrapping_shl(bit as u32)) as u32)) == (0i32 as u32)) as u32),
                (STATUS_Z as u32),
            );
            data = (data | ((1i32).wrapping_shl(bit as u32) as u32));
            self.MCU_Operand_Write(data);
        } else {
            self.MCU_ErrorTrap();
        }
    }
    #[inline]
    pub fn MCU_Opcode_BCLR(&mut self, mut opcode: u8, mut opcode_reg: u8) {
        if (self.operand_type != (GENERAL_IMMEDIATE as u32)) {
            let mut data: u32 = self.MCU_Operand_Read();
            let mut bit: u32 = (((opcode_reg as i32)
                | (((opcode as i32) & 1i32).wrapping_shl(3i32 as u32)))
                as u32);
            self.MCU_SetStatus(
                (((data & (((1i32).wrapping_shl(bit as u32)) as u32)) == (0i32 as u32)) as u32),
                (STATUS_Z as u32),
            );
            data = (data & (!((1i32).wrapping_shl(bit as u32)) as u32));
            self.MCU_Operand_Write(data);
        } else {
            self.MCU_ErrorTrap();
        }
    }
    #[inline]
    pub fn MCU_Opcode_MOVG(&mut self, mut opcode: u8, mut opcode_reg: u8) {
        if (self.opcode_extended != 0) {
            if ((opcode as i32) == 18i32) {
                self.MCU_ErrorTrap();
            } else {
                self.MCU_ErrorTrap();
            }
        } else {
            let mut d: u8 = ((((opcode as i32) & 2i32) != 0i32) as u8);
            let mut data: u32 = 0;
            if (d != 0) {
                if (self.operand_type == (GENERAL_DIRECT as u32)) {
                    if (self.operand_size != 0) {
                        let mut r1: u32 = (self.mcu.r[opcode_reg as usize] as u32);
                        let mut r2: u32 = (self.mcu.r[self.operand_reg as usize] as u32);
                        self.mcu.r[opcode_reg as usize] = (r2 as u16);
                        self.mcu.r[self.operand_reg as usize] = (r1 as u16);
                    } else {
                        self.MCU_ErrorTrap();
                    }
                } else {
                    data = (self.mcu.r[opcode_reg as usize] as u32);
                    self.MCU_Operand_Write(data);
                    self.MCU_SetStatusCommon(data, (self.operand_size as u32));
                }
            } else {
                data = self.MCU_Operand_Read();
                if (self.operand_size != 0) {
                    self.mcu.r[opcode_reg as usize] = (data as u16);
                } else {
                    self.mcu.r[opcode_reg as usize] =
                        (((self.mcu.r[opcode_reg as usize] as i32) & !255i32) as u16);
                    self.mcu.r[opcode_reg as usize] = (((self.mcu.r[opcode_reg as usize] as u32)
                        | (data & (255i32 as u32)))
                        as u16);
                }
                self.MCU_SetStatusCommon(data, (self.operand_size as u32));
            }
        }
    }
    #[inline]
    pub fn MCU_Opcode_BTSTI(&mut self, mut opcode: u8, mut opcode_reg: u8) {
        if (self.operand_type != (GENERAL_IMMEDIATE as u32)) {
            let mut data: u32 = self.MCU_Operand_Read();
            let mut bit: u32 = (((opcode_reg as i32)
                | (((opcode as i32) & 1i32).wrapping_shl(3i32 as u32)))
                as u32);
            self.MCU_SetStatus(
                (((data & (((1i32).wrapping_shl(bit as u32)) as u32)) == (0i32 as u32)) as u32),
                (STATUS_Z as u32),
            );
        } else {
            self.MCU_ErrorTrap();
        }
    }
    #[inline]
    pub fn MCU_Opcode_BNOTI(&mut self, mut opcode: u8, mut opcode_reg: u8) {
        if (self.operand_type != (GENERAL_IMMEDIATE as u32)) {
            let mut data: u32 = self.MCU_Operand_Read();
            let mut bit: u32 = (((opcode_reg as i32)
                | (((opcode as i32) & 1i32).wrapping_shl(3i32 as u32)))
                as u32);
            self.MCU_SetStatus(
                (((data & (((1i32).wrapping_shl(bit as u32)) as u32)) == (0i32 as u32)) as u32),
                (STATUS_Z as u32),
            );
            data = (data ^ (((1i32).wrapping_shl(bit as u32)) as u32));
            self.MCU_Operand_Write(data);
        } else {
            self.MCU_ErrorTrap();
        }
    }
    #[inline]
    pub fn MCU_Opcode_OR(&mut self, mut opcode: u8, mut opcode_reg: u8) {
        let mut data: u32 = self.MCU_Operand_Read();
        self.mcu.r[opcode_reg as usize] =
            (((self.mcu.r[opcode_reg as usize] as u32) | data) as u16);
        self.MCU_SetStatusCommon(
            (self.mcu.r[opcode_reg as usize] as u32),
            (self.operand_size as u32),
        );
    }
    #[inline]
    pub fn MCU_Opcode_CMP(&mut self, mut opcode: u8, mut opcode_reg: u8) {
        let mut t1: i32 = (self.mcu.r[opcode_reg as usize] as i32);
        let mut t2: i32 = (self.MCU_Operand_Read() as i32);
        self.MCU_SUB_Common(t1, t2, 0i32, (self.operand_size as u32));
    }
    #[inline]
    pub fn MCU_Opcode_ADDQ(&mut self, mut opcode: u8, mut opcode_reg: u8) {
        let mut t1: i32 = (self.MCU_Operand_Read() as i32);
        let mut t2: i32 = 0i32;
        'switch12: {
            match (opcode_reg as i32) {
                v if v == (0i32 as i32) => {
                    t2 = 1i32;
                    break 'switch12;
                }
                v if v == (1i32 as i32) => {
                    t2 = 2i32;
                    break 'switch12;
                }
                v if v == (4i32 as i32) => {
                    t2 = (-1i32);
                    break 'switch12;
                }
                v if v == (5i32 as i32) => {
                    t2 = (-2i32);
                    break 'switch12;
                }
                _ => {
                    self.MCU_ErrorTrap();
                    break 'switch12;
                }
            }
        }
        t1 = self.MCU_ADD_Common(t1, t2, 0i32, (self.operand_size as u32));
        self.MCU_Operand_Write((t1 as u32));
    }
    #[inline]
    pub fn MCU_Opcode_ADD(&mut self, mut opcode: u8, mut opcode_reg: u8) {
        let mut t1: i32 = (self.mcu.r[opcode_reg as usize] as i32);
        let mut t2: i32 = (self.MCU_Operand_Read() as i32);
        t1 = self.MCU_ADD_Common(t1, t2, 0i32, (self.operand_size as u32));
        if (self.operand_size != 0) {
            self.mcu.r[opcode_reg as usize] = (t1 as u16);
        } else {
            self.mcu.r[opcode_reg as usize] =
                (((self.mcu.r[opcode_reg as usize] as i32) & !255i32) as u16);
            self.mcu.r[opcode_reg as usize] =
                (((self.mcu.r[opcode_reg as usize] as i32) | (t1 & 255i32)) as u16);
        }
    }
    #[inline]
    pub fn MCU_Opcode_SUB(&mut self, mut opcode: u8, mut opcode_reg: u8) {
        let mut t1: i32 = (self.mcu.r[opcode_reg as usize] as i32);
        let mut t2: i32 = (self.MCU_Operand_Read() as i32);
        t1 = self.MCU_SUB_Common(t1, t2, 0i32, (self.operand_size as u32));
        if (self.operand_size != 0) {
            self.mcu.r[opcode_reg as usize] = (t1 as u16);
        } else {
            self.mcu.r[opcode_reg as usize] =
                (((self.mcu.r[opcode_reg as usize] as i32) & !255i32) as u16);
            self.mcu.r[opcode_reg as usize] =
                (((self.mcu.r[opcode_reg as usize] as i32) | (t1 & 255i32)) as u16);
        }
    }
    #[inline]
    pub fn MCU_Opcode_SUBS(&mut self, mut opcode: u8, mut opcode_reg: u8) {
        let mut t1: i32 = (self.mcu.r[opcode_reg as usize] as i32);
        let mut t2: i32 = (self.MCU_Operand_Read() as i32);
        if (self.operand_size != 0) {
            self.mcu.r[opcode_reg as usize] = ((t1).wrapping_sub(t2) as u16);
        } else {
            self.mcu.r[opcode_reg as usize] = ((t1).wrapping_sub(((t2 as i8) as i32)) as u16);
        }
    }
    #[inline]
    pub fn MCU_Opcode_AND(&mut self, mut opcode: u8, mut opcode_reg: u8) {
        let mut data: u32 = (self.mcu.r[opcode_reg as usize] as u32);
        data = (data & self.MCU_Operand_Read());
        if (self.operand_size != 0) {
            self.mcu.r[opcode_reg as usize] = (data as u16);
        } else {
            self.mcu.r[opcode_reg as usize] =
                (((self.mcu.r[opcode_reg as usize] as i32) & !255i32) as u16);
            self.mcu.r[opcode_reg as usize] =
                (((self.mcu.r[opcode_reg as usize] as u32) | (data & (255i32 as u32))) as u16);
        }
        self.MCU_SetStatusCommon(
            (self.mcu.r[opcode_reg as usize] as u32),
            (self.operand_size as u32),
        );
    }
    #[inline]
    pub fn MCU_Opcode_SHLR(&mut self, mut opcode: u8, mut opcode_reg: u8) {
        if (((opcode_reg as i32) == 3i32) && (self.operand_type != (GENERAL_IMMEDIATE as u32))) {
            let mut data: u32 = self.MCU_Operand_Read();
            let mut C: u32 = (data & (1i32 as u32));
            data = (data).wrapping_shr((1i32 as u32) as u32);
            self.MCU_Operand_Write(data);
            self.MCU_SetStatus(C, (STATUS_C as u32));
            self.MCU_SetStatusCommon(data, (self.operand_size as u32));
        } else {
            if (((opcode_reg as i32) == 2i32) && (self.operand_type != (GENERAL_IMMEDIATE as u32)))
            {
                let mut data: u32 = self.MCU_Operand_Read();
                let mut C: u32 = 0;
                if (self.operand_size != 0) {
                    C = (((data & (32768i32 as u32)) != (0i32 as u32)) as u32);
                } else {
                    C = (((data & (128i32 as u32)) != (0i32 as u32)) as u32);
                }
                data = (data).wrapping_shl((1i32 as u32) as u32);
                self.MCU_Operand_Write(data);
                self.MCU_SetStatus(C, (STATUS_C as u32));
                self.MCU_SetStatusCommon(data, (self.operand_size as u32));
            } else {
                if (((opcode_reg as i32) == 6i32)
                    && (self.operand_type != (GENERAL_IMMEDIATE as u32)))
                {
                    let mut data: u32 = self.MCU_Operand_Read();
                    let mut bit: u32 =
                        ((((self.mcu.sr as i32) & (STATUS_C as i32)) != 0i32) as u32);
                    let mut C: u32 = 0;
                    if (self.operand_size != 0) {
                        C = (((data & (32768i32 as u32)) != (0i32 as u32)) as u32);
                    } else {
                        C = (((data & (128i32 as u32)) != (0i32 as u32)) as u32);
                    }
                    data = (data).wrapping_shl((1i32 as u32) as u32);
                    data = (data | bit);
                    self.MCU_Operand_Write(data);
                    self.MCU_SetStatus(C, (STATUS_C as u32));
                    self.MCU_SetStatusCommon(data, (self.operand_size as u32));
                } else {
                    if (((opcode_reg as i32) == 7i32)
                        && (self.operand_type != (GENERAL_IMMEDIATE as u32)))
                    {
                        let mut data: u32 = self.MCU_Operand_Read();
                        let mut bit: u32 =
                            ((((self.mcu.sr as i32) & (STATUS_C as i32)) != 0i32) as u32);
                        let mut C: u32 = (data & (1i32 as u32));
                        data = (data).wrapping_shr((1i32 as u32) as u32);
                        if (self.operand_size != 0) {
                            data = (data | (bit).wrapping_shl(15i32 as u32));
                        } else {
                            data = (data | (bit).wrapping_shl(7i32 as u32));
                        }
                        self.MCU_Operand_Write(data);
                        self.MCU_SetStatus(C, (STATUS_C as u32));
                        self.MCU_SetStatusCommon(data, (self.operand_size as u32));
                    } else {
                        if (((opcode_reg as i32) == 4i32)
                            && (self.operand_type != (GENERAL_IMMEDIATE as u32)))
                        {
                            let mut data: u32 = self.MCU_Operand_Read();
                            let mut C: u32 = 0;
                            if (self.operand_size != 0) {
                                C = (((data & (32768i32 as u32)) != (0i32 as u32)) as u32);
                            } else {
                                C = (((data & (128i32 as u32)) != (0i32 as u32)) as u32);
                            }
                            data = (data).wrapping_shl((1i32 as u32) as u32);
                            data = (data | C);
                            self.MCU_Operand_Write(data);
                            self.MCU_SetStatus(C, (STATUS_C as u32));
                            self.MCU_SetStatusCommon(data, (self.operand_size as u32));
                        } else {
                            if (((opcode_reg as i32) == 0i32)
                                && (self.operand_type != (GENERAL_IMMEDIATE as u32)))
                            {
                                let mut data: u32 = self.MCU_Operand_Read();
                                let mut C: u32 = 0;
                                if (self.operand_size != 0) {
                                    C = (((data & (32768i32 as u32)) != (0i32 as u32)) as u32);
                                } else {
                                    C = (((data & (128i32 as u32)) != (0i32 as u32)) as u32);
                                }
                                data = (data).wrapping_shl((1i32 as u32) as u32);
                                self.MCU_Operand_Write(data);
                                self.MCU_SetStatus(C, (STATUS_C as u32));
                                self.MCU_SetStatusCommon(data, (self.operand_size as u32));
                            } else {
                                if (((opcode_reg as i32) == 1i32)
                                    && (self.operand_type != (GENERAL_IMMEDIATE as u32)))
                                {
                                    let mut data: u32 = self.MCU_Operand_Read();
                                    let mut C: u32 = (data & (1i32 as u32));
                                    let mut msb: u32 = 0;
                                    if (self.operand_size != 0) {
                                        msb = (data & (32768i32 as u32));
                                        data = (data & (32767i32 as u32));
                                    } else {
                                        msb = (data & (128i32 as u32));
                                        data = (data & (127i32 as u32));
                                    }
                                    data = (data).wrapping_shr((1i32 as u32) as u32);
                                    data = (data | msb);
                                    self.MCU_Operand_Write(data);
                                    self.MCU_SetStatus(C, (STATUS_C as u32));
                                    self.MCU_SetStatusCommon(data, (self.operand_size as u32));
                                } else {
                                    if (((opcode_reg as i32) == 5i32)
                                        && (self.operand_type != (GENERAL_IMMEDIATE as u32)))
                                    {
                                        let mut data: u32 = self.MCU_Operand_Read();
                                        let mut C: u32 =
                                            (((data & (1i32 as u32)) != (0i32 as u32)) as u32);
                                        data = (data).wrapping_shr((1i32 as u32) as u32);
                                        if (self.operand_size != 0) {
                                            data = (data | (C).wrapping_shl(15i32 as u32));
                                        } else {
                                            data = (data | (C).wrapping_shl(7i32 as u32));
                                        }
                                        self.MCU_Operand_Write(data);
                                        self.MCU_SetStatus(C, (STATUS_C as u32));
                                        self.MCU_SetStatusCommon(data, (self.operand_size as u32));
                                    } else {
                                        self.MCU_ErrorTrap();
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    #[inline]
    pub fn MCU_Opcode_MULXU(&mut self, mut opcode: u8, mut opcode_reg: u8) {
        let mut t1: u32 = self.MCU_Operand_Read();
        let mut t2: u32 = (self.mcu.r[opcode_reg as usize] as u32);
        let mut N: u32 = 0;
        let mut Z: u32 = 0;
        if !(self.operand_size != 0) {
            t2 = (t2 & (255i32 as u32));
        }
        t1 = (t1).wrapping_mul(t2);
        if (self.operand_size != 0) {
            opcode_reg = (((opcode_reg as i32) & !1i32) as u8);
            self.mcu.r[((opcode_reg as i32) | 0i32) as usize] =
                ((t1).wrapping_shr(16i32 as u32) as u16);
            self.mcu.r[((opcode_reg as i32) | 1i32) as usize] = (t1 as u16);
            N = (((t1 & 2147483648u32) != (0i32 as u32)) as u32);
        } else {
            t1 = (t1 & (65535i32 as u32));
            self.mcu.r[opcode_reg as usize] = (t1 as u16);
            N = (((t1 & 32768u32) != (0i32 as u32)) as u32);
        }
        Z = ((t1 == (0i32 as u32)) as u32);
        self.MCU_SetStatus(N, (STATUS_N as u32));
        self.MCU_SetStatus(Z, (STATUS_Z as u32));
        self.MCU_SetStatus((0i32 as u32), (STATUS_V as u32));
        self.MCU_SetStatus((0i32 as u32), (STATUS_C as u32));
    }
    #[inline]
    pub fn MCU_Opcode_DIVXU(&mut self, mut opcode: u8, mut opcode_reg: u8) {
        let mut t1: u32 = self.MCU_Operand_Read();
        let mut t2: u32 = 0;
        let mut R: u32 = 0;
        let mut Q: u32 = 0;
        if !(t1 != 0) {
            self.MCU_ErrorTrap();
            self.MCU_SetStatus((0i32 as u32), (STATUS_N as u32));
            self.MCU_SetStatus((1i32 as u32), (STATUS_Z as u32));
            self.MCU_SetStatus((0i32 as u32), (STATUS_V as u32));
            self.MCU_SetStatus((0i32 as u32), (STATUS_C as u32));
            return;
        }
        if (self.operand_size != 0) {
            opcode_reg = (((opcode_reg as i32) & !1i32) as u8);
            t2 = ((self.mcu.r[((opcode_reg as i32) | 0i32) as usize] as i32)
                .wrapping_shl(16i32 as u32) as u32);
            t2 = (t2 | (self.mcu.r[((opcode_reg as i32) | 1i32) as usize] as u32));
            R = (t2 % t1);
            Q = (t2 / t1);
            if (Q > (UINT16_MAX as u32)) {
                self.MCU_SetStatus((0i32 as u32), (STATUS_N as u32));
                self.MCU_SetStatus((0i32 as u32), (STATUS_Z as u32));
                self.MCU_SetStatus((1i32 as u32), (STATUS_V as u32));
                self.MCU_SetStatus((0i32 as u32), (STATUS_C as u32));
            } else {
                self.mcu.r[((opcode_reg as i32) | 0i32) as usize] = (R as u16);
                self.mcu.r[((opcode_reg as i32) | 1i32) as usize] = (Q as u16);
                self.MCU_SetStatusCommon(Q, (OPERAND_WORD as u32));
                self.MCU_SetStatus((0i32 as u32), (STATUS_C as u32));
            }
        } else {
            t2 = (self.mcu.r[opcode_reg as usize] as u32);
            R = (t2 % t1);
            Q = (t2 / t1);
            if (Q > (UINT8_MAX as u32)) {
                self.MCU_SetStatus((0i32 as u32), (STATUS_N as u32));
                self.MCU_SetStatus((0i32 as u32), (STATUS_Z as u32));
                self.MCU_SetStatus((1i32 as u32), (STATUS_V as u32));
                self.MCU_SetStatus((0i32 as u32), (STATUS_C as u32));
            } else {
                R = (R & (255i32 as u32));
                Q = (Q & (255i32 as u32));
                self.mcu.r[opcode_reg as usize] = ((((R).wrapping_shl(8i32 as u32)) | Q) as u16);
                self.MCU_SetStatusCommon(Q, (OPERAND_BYTE as u32));
                self.MCU_SetStatus((0i32 as u32), (STATUS_C as u32));
            }
        }
    }
    #[inline]
    pub fn MCU_Opcode_ADDS(&mut self, mut opcode: u8, mut opcode_reg: u8) {
        let mut data: u32 = self.MCU_Operand_Read();
        if !(self.operand_size != 0) {
            data = ((data as i8) as u32);
        }
        self.mcu.r[opcode_reg as usize] =
            ((self.mcu.r[opcode_reg as usize] as u32).wrapping_add(data) as u16);
    }
    #[inline]
    pub fn MCU_Opcode_XOR(&mut self, mut opcode: u8, mut opcode_reg: u8) {
        let mut data: u32 = self.MCU_Operand_Read();
        self.mcu.r[opcode_reg as usize] =
            (((self.mcu.r[opcode_reg as usize] as u32) ^ data) as u16);
        self.MCU_SetStatusCommon(
            (self.mcu.r[opcode_reg as usize] as u32),
            (self.operand_size as u32),
        );
    }
    #[inline]
    pub fn MCU_Opcode_ADDX(&mut self, mut opcode: u8, mut opcode_reg: u8) {
        let mut t1: i32 = (self.mcu.r[opcode_reg as usize] as i32);
        let mut t2: i32 = (self.MCU_Operand_Read() as i32);
        let mut C: i32 = ((((self.mcu.sr as i32) & (STATUS_C as i32)) != 0i32) as i32);
        let mut Z: i32 = ((((self.mcu.sr as i32) & (STATUS_Z as i32)) != 0i32) as i32);
        t1 = self.MCU_ADD_Common(t1, t2, C, (self.operand_size as u32));
        if !(Z != 0) {
            self.MCU_SetStatus((0i32 as u32), (STATUS_Z as u32));
        }
        if (self.operand_size != 0) {
            self.mcu.r[opcode_reg as usize] = (t1 as u16);
        } else {
            self.mcu.r[opcode_reg as usize] =
                (((self.mcu.r[opcode_reg as usize] as i32) & !255i32) as u16);
            self.mcu.r[opcode_reg as usize] =
                (((self.mcu.r[opcode_reg as usize] as i32) | (t1 & 255i32)) as u16);
        }
    }
    #[inline]
    pub fn MCU_Opcode_SUBX(&mut self, mut opcode: u8, mut opcode_reg: u8) {
        let mut t1: i32 = (self.mcu.r[opcode_reg as usize] as i32);
        let mut t2: i32 = (self.MCU_Operand_Read() as i32);
        let mut C: i32 = ((((self.mcu.sr as i32) & (STATUS_C as i32)) != 0i32) as i32);
        t1 = self.MCU_SUB_Common(t1, t2, C, (self.operand_size as u32));
        if (self.operand_size != 0) {
            self.mcu.r[opcode_reg as usize] = (t1 as u16);
        } else {
            self.mcu.r[opcode_reg as usize] =
                (((self.mcu.r[opcode_reg as usize] as i32) & !255i32) as u16);
            self.mcu.r[opcode_reg as usize] =
                (((self.mcu.r[opcode_reg as usize] as i32) | (t1 & 255i32)) as u16);
        }
    }
}
impl Emulator<'_> {
    pub(crate) fn dispatch_operand(&mut self, ix: usize, a0: u8) {
        match ix {
            0 => self.MCU_Operand_Nop(a0),
            1 => self.MCU_Jump_JMP(a0),
            2 => self.MCU_LDM(a0),
            3 => self.MCU_Jump_PJSR(a0),
            4 => self.MCU_Operand_General(a0),
            5 => self.MCU_Operand_General(a0),
            6 => self.MCU_Jump_JMP(a0),
            7 => self.MCU_Jump_JMP(a0),
            8 => self.MCU_TRAPA(a0),
            9 => self.MCU_Operand_NotImplemented(a0),
            10 => self.MCU_Jump_RTE(a0),
            11 => self.MCU_Operand_NotImplemented(a0),
            12 => self.MCU_Operand_General(a0),
            13 => self.MCU_Operand_General(a0),
            14 => self.MCU_Jump_BSR(a0),
            15 => self.MCU_UNLK(a0),
            16 => self.MCU_Jump_JMP(a0),
            17 => self.MCU_Jump_JMP(a0),
            18 => self.MCU_STM(a0),
            19 => self.MCU_Jump_PJMP(a0),
            20 => self.MCU_Jump_RTD(a0),
            21 => self.MCU_Operand_General(a0),
            22 => self.MCU_Operand_NotImplemented(a0),
            23 => self.MCU_LINK(a0),
            24 => self.MCU_Jump_JSR(a0),
            25 => self.MCU_Jump_RTS(a0),
            26 => self.MCU_Operand_Sleep(a0),
            27 => self.MCU_Operand_NotImplemented(a0),
            28 => self.MCU_Jump_RTD(a0),
            29 => self.MCU_Operand_General(a0),
            30 => self.MCU_Jump_BSR(a0),
            31 => self.MCU_LINK(a0),
            32 => self.MCU_Jump_Bcc(a0),
            33 => self.MCU_Jump_Bcc(a0),
            34 => self.MCU_Jump_Bcc(a0),
            35 => self.MCU_Jump_Bcc(a0),
            36 => self.MCU_Jump_Bcc(a0),
            37 => self.MCU_Jump_Bcc(a0),
            38 => self.MCU_Jump_Bcc(a0),
            39 => self.MCU_Jump_Bcc(a0),
            40 => self.MCU_Jump_Bcc(a0),
            41 => self.MCU_Jump_Bcc(a0),
            42 => self.MCU_Jump_Bcc(a0),
            43 => self.MCU_Jump_Bcc(a0),
            44 => self.MCU_Jump_Bcc(a0),
            45 => self.MCU_Jump_Bcc(a0),
            46 => self.MCU_Jump_Bcc(a0),
            47 => self.MCU_Jump_Bcc(a0),
            48 => self.MCU_Jump_Bcc(a0),
            49 => self.MCU_Jump_Bcc(a0),
            50 => self.MCU_Jump_Bcc(a0),
            51 => self.MCU_Jump_Bcc(a0),
            52 => self.MCU_Jump_Bcc(a0),
            53 => self.MCU_Jump_Bcc(a0),
            54 => self.MCU_Jump_Bcc(a0),
            55 => self.MCU_Jump_Bcc(a0),
            56 => self.MCU_Jump_Bcc(a0),
            57 => self.MCU_Jump_Bcc(a0),
            58 => self.MCU_Jump_Bcc(a0),
            59 => self.MCU_Jump_Bcc(a0),
            60 => self.MCU_Jump_Bcc(a0),
            61 => self.MCU_Jump_Bcc(a0),
            62 => self.MCU_Jump_Bcc(a0),
            63 => self.MCU_Jump_Bcc(a0),
            64 => self.MCU_Opcode_Short_CMP(a0),
            65 => self.MCU_Opcode_Short_CMP(a0),
            66 => self.MCU_Opcode_Short_CMP(a0),
            67 => self.MCU_Opcode_Short_CMP(a0),
            68 => self.MCU_Opcode_Short_CMP(a0),
            69 => self.MCU_Opcode_Short_CMP(a0),
            70 => self.MCU_Opcode_Short_CMP(a0),
            71 => self.MCU_Opcode_Short_CMP(a0),
            72 => self.MCU_Opcode_Short_CMP(a0),
            73 => self.MCU_Opcode_Short_CMP(a0),
            74 => self.MCU_Opcode_Short_CMP(a0),
            75 => self.MCU_Opcode_Short_CMP(a0),
            76 => self.MCU_Opcode_Short_CMP(a0),
            77 => self.MCU_Opcode_Short_CMP(a0),
            78 => self.MCU_Opcode_Short_CMP(a0),
            79 => self.MCU_Opcode_Short_CMP(a0),
            80 => self.MCU_Opcode_Short_MOVE(a0),
            81 => self.MCU_Opcode_Short_MOVE(a0),
            82 => self.MCU_Opcode_Short_MOVE(a0),
            83 => self.MCU_Opcode_Short_MOVE(a0),
            84 => self.MCU_Opcode_Short_MOVE(a0),
            85 => self.MCU_Opcode_Short_MOVE(a0),
            86 => self.MCU_Opcode_Short_MOVE(a0),
            87 => self.MCU_Opcode_Short_MOVE(a0),
            88 => self.MCU_Opcode_Short_MOVI(a0),
            89 => self.MCU_Opcode_Short_MOVI(a0),
            90 => self.MCU_Opcode_Short_MOVI(a0),
            91 => self.MCU_Opcode_Short_MOVI(a0),
            92 => self.MCU_Opcode_Short_MOVI(a0),
            93 => self.MCU_Opcode_Short_MOVI(a0),
            94 => self.MCU_Opcode_Short_MOVI(a0),
            95 => self.MCU_Opcode_Short_MOVI(a0),
            96 => self.MCU_Opcode_Short_MOVL(a0),
            97 => self.MCU_Opcode_Short_MOVL(a0),
            98 => self.MCU_Opcode_Short_MOVL(a0),
            99 => self.MCU_Opcode_Short_MOVL(a0),
            100 => self.MCU_Opcode_Short_MOVL(a0),
            101 => self.MCU_Opcode_Short_MOVL(a0),
            102 => self.MCU_Opcode_Short_MOVL(a0),
            103 => self.MCU_Opcode_Short_MOVL(a0),
            104 => self.MCU_Opcode_Short_MOVL(a0),
            105 => self.MCU_Opcode_Short_MOVL(a0),
            106 => self.MCU_Opcode_Short_MOVL(a0),
            107 => self.MCU_Opcode_Short_MOVL(a0),
            108 => self.MCU_Opcode_Short_MOVL(a0),
            109 => self.MCU_Opcode_Short_MOVL(a0),
            110 => self.MCU_Opcode_Short_MOVL(a0),
            111 => self.MCU_Opcode_Short_MOVL(a0),
            112 => self.MCU_Opcode_Short_MOVS(a0),
            113 => self.MCU_Opcode_Short_MOVS(a0),
            114 => self.MCU_Opcode_Short_MOVS(a0),
            115 => self.MCU_Opcode_Short_MOVS(a0),
            116 => self.MCU_Opcode_Short_MOVS(a0),
            117 => self.MCU_Opcode_Short_MOVS(a0),
            118 => self.MCU_Opcode_Short_MOVS(a0),
            119 => self.MCU_Opcode_Short_MOVS(a0),
            120 => self.MCU_Opcode_Short_MOVS(a0),
            121 => self.MCU_Opcode_Short_MOVS(a0),
            122 => self.MCU_Opcode_Short_MOVS(a0),
            123 => self.MCU_Opcode_Short_MOVS(a0),
            124 => self.MCU_Opcode_Short_MOVS(a0),
            125 => self.MCU_Opcode_Short_MOVS(a0),
            126 => self.MCU_Opcode_Short_MOVS(a0),
            127 => self.MCU_Opcode_Short_MOVS(a0),
            128 => self.MCU_Opcode_Short_MOVF(a0),
            129 => self.MCU_Opcode_Short_MOVF(a0),
            130 => self.MCU_Opcode_Short_MOVF(a0),
            131 => self.MCU_Opcode_Short_MOVF(a0),
            132 => self.MCU_Opcode_Short_MOVF(a0),
            133 => self.MCU_Opcode_Short_MOVF(a0),
            134 => self.MCU_Opcode_Short_MOVF(a0),
            135 => self.MCU_Opcode_Short_MOVF(a0),
            136 => self.MCU_Opcode_Short_MOVF(a0),
            137 => self.MCU_Opcode_Short_MOVF(a0),
            138 => self.MCU_Opcode_Short_MOVF(a0),
            139 => self.MCU_Opcode_Short_MOVF(a0),
            140 => self.MCU_Opcode_Short_MOVF(a0),
            141 => self.MCU_Opcode_Short_MOVF(a0),
            142 => self.MCU_Opcode_Short_MOVF(a0),
            143 => self.MCU_Opcode_Short_MOVF(a0),
            144 => self.MCU_Opcode_Short_MOVF(a0),
            145 => self.MCU_Opcode_Short_MOVF(a0),
            146 => self.MCU_Opcode_Short_MOVF(a0),
            147 => self.MCU_Opcode_Short_MOVF(a0),
            148 => self.MCU_Opcode_Short_MOVF(a0),
            149 => self.MCU_Opcode_Short_MOVF(a0),
            150 => self.MCU_Opcode_Short_MOVF(a0),
            151 => self.MCU_Opcode_Short_MOVF(a0),
            152 => self.MCU_Opcode_Short_MOVF(a0),
            153 => self.MCU_Opcode_Short_MOVF(a0),
            154 => self.MCU_Opcode_Short_MOVF(a0),
            155 => self.MCU_Opcode_Short_MOVF(a0),
            156 => self.MCU_Opcode_Short_MOVF(a0),
            157 => self.MCU_Opcode_Short_MOVF(a0),
            158 => self.MCU_Opcode_Short_MOVF(a0),
            159 => self.MCU_Opcode_Short_MOVF(a0),
            160 => self.MCU_Operand_General(a0),
            161 => self.MCU_Operand_General(a0),
            162 => self.MCU_Operand_General(a0),
            163 => self.MCU_Operand_General(a0),
            164 => self.MCU_Operand_General(a0),
            165 => self.MCU_Operand_General(a0),
            166 => self.MCU_Operand_General(a0),
            167 => self.MCU_Operand_General(a0),
            168 => self.MCU_Operand_General(a0),
            169 => self.MCU_Operand_General(a0),
            170 => self.MCU_Operand_General(a0),
            171 => self.MCU_Operand_General(a0),
            172 => self.MCU_Operand_General(a0),
            173 => self.MCU_Operand_General(a0),
            174 => self.MCU_Operand_General(a0),
            175 => self.MCU_Operand_General(a0),
            176 => self.MCU_Operand_General(a0),
            177 => self.MCU_Operand_General(a0),
            178 => self.MCU_Operand_General(a0),
            179 => self.MCU_Operand_General(a0),
            180 => self.MCU_Operand_General(a0),
            181 => self.MCU_Operand_General(a0),
            182 => self.MCU_Operand_General(a0),
            183 => self.MCU_Operand_General(a0),
            184 => self.MCU_Operand_General(a0),
            185 => self.MCU_Operand_General(a0),
            186 => self.MCU_Operand_General(a0),
            187 => self.MCU_Operand_General(a0),
            188 => self.MCU_Operand_General(a0),
            189 => self.MCU_Operand_General(a0),
            190 => self.MCU_Operand_General(a0),
            191 => self.MCU_Operand_General(a0),
            192 => self.MCU_Operand_General(a0),
            193 => self.MCU_Operand_General(a0),
            194 => self.MCU_Operand_General(a0),
            195 => self.MCU_Operand_General(a0),
            196 => self.MCU_Operand_General(a0),
            197 => self.MCU_Operand_General(a0),
            198 => self.MCU_Operand_General(a0),
            199 => self.MCU_Operand_General(a0),
            200 => self.MCU_Operand_General(a0),
            201 => self.MCU_Operand_General(a0),
            202 => self.MCU_Operand_General(a0),
            203 => self.MCU_Operand_General(a0),
            204 => self.MCU_Operand_General(a0),
            205 => self.MCU_Operand_General(a0),
            206 => self.MCU_Operand_General(a0),
            207 => self.MCU_Operand_General(a0),
            208 => self.MCU_Operand_General(a0),
            209 => self.MCU_Operand_General(a0),
            210 => self.MCU_Operand_General(a0),
            211 => self.MCU_Operand_General(a0),
            212 => self.MCU_Operand_General(a0),
            213 => self.MCU_Operand_General(a0),
            214 => self.MCU_Operand_General(a0),
            215 => self.MCU_Operand_General(a0),
            216 => self.MCU_Operand_General(a0),
            217 => self.MCU_Operand_General(a0),
            218 => self.MCU_Operand_General(a0),
            219 => self.MCU_Operand_General(a0),
            220 => self.MCU_Operand_General(a0),
            221 => self.MCU_Operand_General(a0),
            222 => self.MCU_Operand_General(a0),
            223 => self.MCU_Operand_General(a0),
            224 => self.MCU_Operand_General(a0),
            225 => self.MCU_Operand_General(a0),
            226 => self.MCU_Operand_General(a0),
            227 => self.MCU_Operand_General(a0),
            228 => self.MCU_Operand_General(a0),
            229 => self.MCU_Operand_General(a0),
            230 => self.MCU_Operand_General(a0),
            231 => self.MCU_Operand_General(a0),
            232 => self.MCU_Operand_General(a0),
            233 => self.MCU_Operand_General(a0),
            234 => self.MCU_Operand_General(a0),
            235 => self.MCU_Operand_General(a0),
            236 => self.MCU_Operand_General(a0),
            237 => self.MCU_Operand_General(a0),
            238 => self.MCU_Operand_General(a0),
            239 => self.MCU_Operand_General(a0),
            240 => self.MCU_Operand_General(a0),
            241 => self.MCU_Operand_General(a0),
            242 => self.MCU_Operand_General(a0),
            243 => self.MCU_Operand_General(a0),
            244 => self.MCU_Operand_General(a0),
            245 => self.MCU_Operand_General(a0),
            246 => self.MCU_Operand_General(a0),
            247 => self.MCU_Operand_General(a0),
            248 => self.MCU_Operand_General(a0),
            249 => self.MCU_Operand_General(a0),
            250 => self.MCU_Operand_General(a0),
            251 => self.MCU_Operand_General(a0),
            252 => self.MCU_Operand_General(a0),
            253 => self.MCU_Operand_General(a0),
            254 => self.MCU_Operand_General(a0),
            255 => self.MCU_Operand_General(a0),
            _ => unreachable!(),
        }
    }
}
impl Emulator<'_> {
    pub(crate) fn dispatch_opcode(&mut self, ix: usize, a0: u8, a1: u8) {
        match ix {
            0 => self.MCU_Opcode_MOVG_Immediate(a0, a1),
            1 => self.MCU_Opcode_ADDQ(a0, a1),
            2 => self.MCU_Opcode_CLR(a0, a1),
            3 => self.MCU_Opcode_SHLR(a0, a1),
            4 => self.MCU_Opcode_ADD(a0, a1),
            5 => self.MCU_Opcode_ADDS(a0, a1),
            6 => self.MCU_Opcode_SUB(a0, a1),
            7 => self.MCU_Opcode_SUBS(a0, a1),
            8 => self.MCU_Opcode_OR(a0, a1),
            9 => self.MCU_Opcode_BSET_ORC(a0, a1),
            10 => self.MCU_Opcode_AND(a0, a1),
            11 => self.MCU_Opcode_BCLR_ANDC(a0, a1),
            12 => self.MCU_Opcode_XOR(a0, a1),
            13 => self.MCU_Opcode_NotImplemented(a0, a1),
            14 => self.MCU_Opcode_CMP(a0, a1),
            15 => self.MCU_Opcode_BTST(a0, a1),
            16 => self.MCU_Opcode_MOVG(a0, a1),
            17 => self.MCU_Opcode_LDC(a0, a1),
            18 => self.MCU_Opcode_MOVG(a0, a1),
            19 => self.MCU_Opcode_STC(a0, a1),
            20 => self.MCU_Opcode_ADDX(a0, a1),
            21 => self.MCU_Opcode_MULXU(a0, a1),
            22 => self.MCU_Opcode_SUBX(a0, a1),
            23 => self.MCU_Opcode_DIVXU(a0, a1),
            24 => self.MCU_Opcode_BSET(a0, a1),
            25 => self.MCU_Opcode_BSET(a0, a1),
            26 => self.MCU_Opcode_BCLR(a0, a1),
            27 => self.MCU_Opcode_BCLR(a0, a1),
            28 => self.MCU_Opcode_BNOTI(a0, a1),
            29 => self.MCU_Opcode_BNOTI(a0, a1),
            30 => self.MCU_Opcode_BTSTI(a0, a1),
            31 => self.MCU_Opcode_BTSTI(a0, a1),
            _ => unreachable!(),
        }
    }
}
