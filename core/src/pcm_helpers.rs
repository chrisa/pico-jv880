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
pub(crate) struct TvResult {
    pub level: u16,
    pub volume: i32,
}
#[inline]
pub(crate) fn sx20(value: i32) -> i32 {
    (value << 12) >> 12
}

#[inline]
pub(crate) fn saturate20(value: i32) -> i32 {
    value.clamp(-0x80000, 0x7ffff)
}

#[inline]
pub(crate) fn addclip20(a: u32, b: u32, carry: u32) -> u32 {
    // Carry is a single rounding bit. Extending both 20-bit inputs lets us
    // express the original saturation directly, including the carry.
    saturate20(sx20(a as i32) + sx20(b as i32) + carry as i32) as u32 & 0xfffff
}

#[inline]
pub(crate) fn multi(value: i32, factor: i8) -> i32 {
    sx20(value) * i32::from(factor)
}
#[inline]
pub(crate) fn calc_tv(
    mut tv_counter: u32,
    mut e: i32,
    mut adjust: i32,
    mut levelcur: u16,
    mut active: i32,
) -> TvResult {
    let mut volmul: i32 = 0i32;
    levelcur = (((levelcur as i32) & 32767i32) as u16);
    let mut speed: u8 = ((adjust & 255i32) as u8);
    let mut speed_and_0x20: u8 = (((speed as i32) & 32i32) as u8);
    let mut speed_and_0x40: u8 = (((speed as i32) & 64i32) as u8);
    let mut speed_and_0x80: u8 = (((speed as i32) & 128i32) as u8);
    let mut target: u16 = ((((adjust).wrapping_shr(8i32 as u32)) & 255i32) as u16);
    let mut w1: u8 = (!(((speed as i32) & 240i32) != 0) as u8);
    let mut w2: u8 = (((w1 != 0) || (((speed as i32) & 16i32) != 0)) as u8);
    let mut w3: u8 = ((!(speed_and_0x80 != 0)
        || (!(speed_and_0x40 != 0) && (!(w2 != 0) || !(speed_and_0x20 != 0))))
        as u8);
    let mut kind: u8 = (((w2 as i32) | ((w3 as i32).wrapping_shl(3i32 as u32))) as u8);
    if (speed_and_0x20 != 0) {
        kind = (((kind as i32) | 2i32) as u8);
    }
    if (!(speed_and_0x80 != 0) || !(speed_and_0x40 != 0)) {
        kind = (((kind as i32) | 4i32) as u8);
    }
    let mut write: u8 = (!(active != 0) as u8);
    let mut addlow: u8 = (0i32 as u8);
    if (((kind as i32) & 4i32) != 0) {
        addlow = flip_nibble_lut[(tv_counter & (15i32 as u32)) as usize];
        write = (((write as i32) | 1i32) as u8);
    } else {
        let mut t: u8 = (((kind as i32) & 3i32) as u8);
        addlow = flip_nibble_lut[(((tv_counter)
            .wrapping_shr((((2i32).wrapping_mul((t as i32))).wrapping_add(2i32)) as u32))
            & (15i32 as u32)) as usize];
        write =
            (((write as i32) | (!((tv_counter & (tvc_lut[t as usize] as u32)) != 0) as i32)) as u8);
    }
    if (((kind as i32) & 8i32) == 0i32) {
        let mut shift: i32 = ((speed as i32) & 15i32);
        shift = (((10i32).wrapping_sub(shift)) & 15i32);
        let mut sum1: i32 = ((target as i32).wrapping_shl(11i32 as u32));
        if ((e != 2i32) || (active != 0)) {
            sum1 = (sum1).wrapping_sub(((levelcur as i32).wrapping_shl(4i32 as u32)));
        }
        let mut preshift: i32 = sum1;
        let mut shifted: i32 = (preshift).wrapping_shr(shift as u32);
        shifted = (shifted).wrapping_sub(sum1);
        let mut sum2: i32 = (((target as i32).wrapping_shl(11i32 as u32))
            .wrapping_add((addlow as i32)))
        .wrapping_add(shifted);
        if (write != 0) {
            levelcur = ((((sum2).wrapping_shr(4i32 as u32)) & 32767i32) as u16);
        }
        if (e < 2i32) {
            volmul = (((sum2).wrapping_shr(4i32 as u32)) & 32766i32);
        }
    } else {
        let mut shift: i32 = (((speed as i32).wrapping_shr(4i32 as u32)) & 14i32);
        shift = (shift | (w2 as i32));
        shift = (((10i32).wrapping_sub(shift)) & 15i32);
        let mut sum1: i32 = (target as i32).wrapping_shl(11i32 as u32);
        if ((e != 2i32) || (active != 0)) {
            sum1 = (sum1).wrapping_sub(((levelcur as i32).wrapping_shl(4i32 as u32)));
        }
        let mut neg: i32 = (((sum1 & 524288i32) != 0i32) as i32);
        let mut preshift: i32 = ((speed as i32) & 15i32).wrapping_shl(9i32 as u32);
        if !(w1 != 0) {
            preshift = (preshift | 8192i32);
        }
        if (neg != 0) {
            preshift = (preshift ^ !63i32);
        }
        let mut shifted: i32 = (preshift).wrapping_shr(shift as u32);
        let mut sum2: i32 = shifted;
        if ((e != 2i32) || (active != 0)) {
            sum2 = (sum2)
                .wrapping_add((((levelcur as i32).wrapping_shl(4i32 as u32)) | (addlow as i32)));
        }
        let mut sum2_l: i32 = ((sum2).wrapping_shr(4i32 as u32));
        let mut sum3: i32 = ((target as i32).wrapping_shl(11i32 as u32))
            .wrapping_sub(((sum2_l).wrapping_shl(4i32 as u32)));
        let mut neg2: i32 = (((sum3 & 524288i32) != 0i32) as i32);
        let mut xnor: i32 = (!((neg2 ^ neg) != 0) as i32);
        if (write != 0) {
            if (xnor != 0) {
                levelcur = ((sum2_l & 32767i32) as u16);
            } else {
                levelcur = ((target as i32).wrapping_shl(7i32 as u32) as u16);
            }
        }
        if (e == 0i32) {
            volmul = (sum2_l & 32766i32);
        } else {
            if (e == 1i32) {
                if (xnor != 0) {
                    volmul = (sum2_l & 32766i32);
                } else {
                    volmul = (target as i32).wrapping_shl(7i32 as u32);
                }
            }
        }
    }
    return TvResult {
        level: levelcur,
        volume: volmul,
    };
}

/// Multiply a signed 20-bit sample by the two signed coefficient bytes.
/// Each product is shifted by five, retaining the mixer's rounding bit.
#[inline(always)]
pub(crate) fn stereo_mul_shift5(sample: i32, coeff: u16) -> (i32, i32) {
    let left = (coeff >> 8) as i8 as i32;
    let right = coeff as i8 as i32;
    let sample = sx20(sample);
    #[cfg(all(feature = "pcm-m33-dsp", target_arch = "arm", target_os = "none"))]
    {
        let packed = (left << 16) | (right & 0xffff);
        let scaled = sample << 11;
        let left_product: i32;
        let right_product: i32;
        // SAFETY: This backend is selected for RP2350's Cortex-M33 with DSP.
        // Both instructions use only registers. The first output must not
        // alias either input, which is read again by the second instruction.
        unsafe {
            core::arch::asm!(
                "smulwt {left}, {sample}, {packed}",
                "smulwb {right}, {sample}, {packed}",
                left = out(reg) left_product,
                right = lateout(reg) right_product,
                sample = in(reg) scaled,
                packed = in(reg) packed,
                options(pure, nomem, nostack, preserves_flags),
            );
        }
        (left_product, right_product)
    }
    #[cfg(not(all(feature = "pcm-m33-dsp", target_arch = "arm", target_os = "none")))]
    {
        ((sample * left) >> 5, (sample * right) >> 5)
    }
}
