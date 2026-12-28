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
    pub fn LCD_Enable(&mut self, mut enable: u32) {
        self.lcd.lcd_enable = (enable as u8);
    }
    #[inline]
    pub fn LCD_Write(&mut self, mut address: u32, mut data: u8) {
        if (address == (0i32 as u32)) {
            if (((data as i32) & 224i32) == 32i32) {
                self.lcd.LCD_DL = ((((data as i32) & 16i32) != 0i32) as u32);
                self.lcd.LCD_N = ((((data as i32) & 8i32) != 0i32) as u32);
                self.lcd.LCD_F = ((((data as i32) & 4i32) != 0i32) as u32);
            } else {
                if (((data as i32) & 248i32) == 8i32) {
                    self.lcd.LCD_D = ((((data as i32) & 4i32) != 0i32) as u32);
                    self.lcd.LCD_C = ((((data as i32) & 2i32) != 0i32) as u32);
                    self.lcd.LCD_B = ((((data as i32) & 1i32) != 0i32) as u32);
                } else {
                    if (((data as i32) & 255i32) == 1i32) {
                        self.lcd.LCD_DD_RAM = (0i32 as u32);
                        self.lcd.LCD_ID = (1i32 as u32);
                        self.lcd.LCD_Data.fill(32i32 as _);
                    } else {
                        if (((data as i32) & 255i32) == 2i32) {
                            self.lcd.LCD_DD_RAM = (0i32 as u32);
                        } else {
                            if (((data as i32) & 252i32) == 4i32) {
                                self.lcd.LCD_ID = ((((data as i32) & 2i32) != 0i32) as u32);
                                self.lcd.LCD_S = ((((data as i32) & 1i32) != 0i32) as u32);
                            } else {
                                if (((data as i32) & 192i32) == 64i32) {
                                    self.lcd.LCD_CG_RAM = (((data as i32) & 63i32) as u32);
                                    self.lcd.LCD_RAM_MODE = (0i32 as u32);
                                } else {
                                    if (((data as i32) & 128i32) == 128i32) {
                                        self.lcd.LCD_DD_RAM = (((data as i32) & 127i32) as u32);
                                        self.lcd.LCD_RAM_MODE = (1i32 as u32);
                                    } else {
                                        address = (address).wrapping_add((0i32 as u32));
                                    }
                                }
                            }
                        }
                    }
                }
            }
        } else {
            if !(self.lcd.LCD_RAM_MODE != 0) {
                self.lcd.LCD_CG[self.lcd.LCD_CG_RAM as usize] = (((data as i32) & 31i32) as u8);
                if (self.lcd.LCD_ID != 0) {
                    {
                        let old = self.lcd.LCD_CG_RAM;
                        self.lcd.LCD_CG_RAM = self.lcd.LCD_CG_RAM.wrapping_add(1);
                        old
                    };
                } else {
                    {
                        let old = self.lcd.LCD_CG_RAM;
                        self.lcd.LCD_CG_RAM = self.lcd.LCD_CG_RAM.wrapping_sub(1);
                        old
                    };
                }
                self.lcd.LCD_CG_RAM = (self.lcd.LCD_CG_RAM & (63i32 as u32));
            } else {
                if (self.lcd.LCD_N != 0) {
                    if ((self.lcd.LCD_DD_RAM & (64i32 as u32)) != 0) {
                        if ((self.lcd.LCD_DD_RAM & (63i32 as u32)) < (40i32 as u32)) {
                            self.lcd.LCD_Data[(self.lcd.LCD_DD_RAM & (63i32 as u32))
                                .wrapping_add((40i32 as u32))
                                as usize] = data;
                        }
                    } else {
                        if ((self.lcd.LCD_DD_RAM & (63i32 as u32)) < (40i32 as u32)) {
                            self.lcd.LCD_Data[(self.lcd.LCD_DD_RAM & (63i32 as u32)) as usize] =
                                data;
                        }
                    }
                } else {
                    if (self.lcd.LCD_DD_RAM < (80i32 as u32)) {
                        self.lcd.LCD_Data[self.lcd.LCD_DD_RAM as usize] = data;
                    }
                }
                if (self.lcd.LCD_ID != 0) {
                    {
                        let old = self.lcd.LCD_DD_RAM;
                        self.lcd.LCD_DD_RAM = self.lcd.LCD_DD_RAM.wrapping_add(1);
                        old
                    };
                } else {
                    {
                        let old = self.lcd.LCD_DD_RAM;
                        self.lcd.LCD_DD_RAM = self.lcd.LCD_DD_RAM.wrapping_sub(1);
                        old
                    };
                }
                self.lcd.LCD_DD_RAM = (self.lcd.LCD_DD_RAM & (127i32 as u32));
            }
        }
    }
}
