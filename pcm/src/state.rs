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
