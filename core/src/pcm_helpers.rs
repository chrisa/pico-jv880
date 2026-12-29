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

// Decode the eight-bit speed once. Each word packs the counter shift
// (0..3), arithmetic shift (4..7), ramp flag (8), unsigned ramp increment
// (9..13, already scaled), and counter mask for level writes (16..22).
const TV_RAMP: u32 = 1 << 8;
static TV_PLAN: [u32; 256] = {
    let mut plans = [0; 256];
    let mut i = 0;
    while i < plans.len() {
        let speed = i as u32;
        let group = speed >> 4;
        let fine = speed & 15;
        // Groups 0..A use a fixed increment. Group 0 omits the implicit
        // leading bit and shares group 1's shift. B..F scale the distance.
        let ramp = group <= 0xa;
        let rate = if !ramp {
            fine
        } else if group == 0 {
            1
        } else {
            group
        };
        let shift = 10u32.wrapping_sub(rate) & 15;
        let increment = (fine << 9) | if group == 0 { 0 } else { 0x2000 };
        let mut plan = shift << 4;
        if ramp {
            plan |= TV_RAMP | increment;
        }
        if group >= 0xc {
            let t = group - 0xc;
            plan |= (2 * t + 2) | ((tvc_lut[t as usize] as u32) << 16);
        }
        plans[i] = plan;
        i += 1;
    }
    plans
};

#[inline(always)]
pub(crate) fn calc_tv(
    tv_counter: u32,
    e: i32,
    adjust: i32,
    levelcur: u16,
    active: i32,
) -> TvResult {
    let plan = TV_PLAN[adjust as u8 as usize];
    let target = (adjust >> 8 & 255) << 7;
    let level = i32::from(levelcur & 0x7fff);
    let from_zero = e == 2 && active == 0;
    let base = if from_zero { 0 } else { level };
    let diff = (target - base) << 4;
    let shift = (plan >> 4) & 15;
    let low = flip_nibble_lut[((tv_counter >> (plan & 15)) & 15) as usize] as i32;
    let write = active == 0 || tv_counter & (plan >> 16) == 0;

    let (next, latched) = if plan & TV_RAMP == 0 {
        let next = base + (((diff >> shift) + low) >> 4);
        (next, next)
    } else {
        let magnitude = (plan & 0x3e00) as i32;
        // The chip complements bits 6 and up on a descending ramp.
        let step = if diff < 0 { magnitude ^ !63 } else { magnitude };
        let start = if from_zero { 0 } else { (level << 4) | low };
        let next = (start + (step >> shift)) >> 4;
        // Detect a target crossing using the chip's 20-bit sign bit.
        let crossed = (diff ^ ((target - next) << 4)) & 0x80000 != 0;
        (next, if crossed { target } else { next })
    };
    // Volume 0 uses the unclamped result, volume 1 follows the clamp.
    // Both update even on steps that leave the stored level unchanged.
    TvResult {
        level: if write {
            (latched & 0x7fff) as u16
        } else {
            level as u16
        },
        volume: match e {
            0 => next & 0x7ffe,
            1 => latched & 0x7ffe,
            _ => 0,
        },
    }
}

/// Sign-extend both coefficient bytes into independent halfwords.
#[inline]
pub(crate) fn expand_pair(coeff: u16) -> i32 {
    let left = (coeff >> 8) as i8 as i32;
    let right = coeff as i8 as i16 as u16;
    (left << 16) | i32::from(right)
}

/// Sample is already a signed 20-bit value. Keep the mixer's rounding bit.
#[inline(always)]
pub(crate) fn stereo_mul_shift5(sample: i32, packed: i32) -> (i32, i32) {
    #[cfg(all(feature = "pcm-m33-dsp", target_arch = "arm", target_os = "none"))]
    {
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
        let left = packed >> 16;
        let right = packed as i16 as i32;
        ((sample * left) >> 5, (sample * right) >> 5)
    }
}

// One pair of word loads per phase. All three unsigned weights fit in
// positive signed halfwords. The original LUT remains the source of truth.
static PHASE_WEIGHTS: [[i32; 2]; 128] = {
    let mut table = [[0; 2]; 128];
    let mut i = 0;
    while i < 128 {
        let [a, b, c] = [interp_lut[0][i], interp_lut[1][i], interp_lut[2][i]];
        assert!(a >= 0 && a <= 4095 && b >= 0 && b <= 4095 && c >= 0 && c <= 4095);
        table[i] = [a | (b << 16), c];
        i += 1;
    }
    table
};

#[inline(always)]
pub(crate) fn interpolate_products(phase: usize, deltas: [i32; 3]) -> [i32; 3] {
    let [ab, c] = PHASE_WEIGHTS[phase];
    let [x, y, z] = deltas;
    // (weight << 6) * delta >> 8 = weight * delta >> 2.
    // SMULW takes bits 47:16. Shifting a signed byte by 14 is exact.
    #[cfg(all(feature = "pcm-m33-dsp", target_arch = "arm", target_os = "none"))]
    {
        let (p, q, r): (i32, i32, i32);
        // SAFETY: M33 DSP register-only multiplies. Outputs cannot alias
        // any input still needed by the following instructions.
        unsafe {
            core::arch::asm!(
                "smulwb {p}, {x}, {ab}",
                "smulwt {q}, {y}, {ab}",
                "smulwb {r}, {z}, {c}",
                p = out(reg) p, q = out(reg) q, r = lateout(reg) r,
                x = in(reg) x << 14, y = in(reg) y << 14, z = in(reg) z << 14,
                ab = in(reg) ab, c = in(reg) c,
                options(pure, nomem, nostack, preserves_flags),
            );
        }
        [p, q, r]
    }
    #[cfg(not(all(feature = "pcm-m33-dsp", target_arch = "arm", target_os = "none")))]
    {
        [
            (x * (ab & 0xffff)) >> 2,
            (y * (ab >> 16)) >> 2,
            (z * c) >> 2,
        ]
    }
}

// Both raw (delta << 10) and weighted deltas lie in [-131072, 131071].
// No operand needs 20-bit truncation. Preserve the chip's rounding and
// saturation at every addition, including negative halfway cases.
#[inline(always)]
pub(crate) fn add_delta(acc: i32, delta: i32, shift: i32) -> i32 {
    let twice = (delta << 1) >> shift;
    saturate20(acc + ((twice + 1) >> 1))
}

#[inline(always)]
pub(crate) fn gain20(sample: i32, gain: i32) -> i32 {
    let hi = sample * (gain >> 8);
    let lo = sample * ((gain >> 1) & 127);
    // hi >> 6 can wrap in 20 bits. lo >> 13 is bounded by 8128.
    let carry = ((hi >> 5) | (lo >> 12)) & 1;
    saturate20(sx20(hi >> 6) + (lo >> 13) + carry)
}

// Bit 0 is the rounding carry. Truncate the operand before adding the
// carry, since rounding the largest positive 20-bit input can overflow.
#[inline(always)]
pub(crate) fn mix20(acc: i32, input: i32) -> i32 {
    saturate20(acc + sx20(input >> 1) + (input & 1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn envelope_crossing_clamps_only_the_second_gain() {
        // Speed A0 advances 512 levels up or 516 down. Both ramps
        // cross the target (8192) from one level away.
        for (level, gain) in [(8191, 8702), (8193, 7676)] {
            let first = calc_tv(0, 0, 0x40a0, level, 1);
            let second = calc_tv(0, 1, 0x40a0, level, 1);
            assert_eq!((first.level, first.volume), (8192, gain));
            assert_eq!((second.level, second.volume), (8192, 8192));
        }
        let filter = calc_tv(0, 2, 0x40a0, 8191, 0);
        assert_eq!((filter.level, filter.volume), (512, 0));
    }

    #[test]
    fn envelope_counter_controls_write_and_rounding_independently() {
        // Group F writes every 128 ticks, but selects the rounding
        // nibble at bit 8. Gain changes even when the write is gated.
        for (counter, level) in [(1, 1), (128, 64), (256, 65)] {
            let tv = calc_tv(counter, 0, 0x01f9, 0x8001, 1);
            assert_eq!((tv.level, tv.volume), (level, 64));
        }
        assert_eq!(calc_tv(1, 0, 0x01f9, 1, 0).level, 64);
    }

    #[test]
    fn phase_products_match_original_scaling() {
        for phase in 0..128 {
            for delta in -128..=127 {
                let expected = interp_lut.map(|tap| multi(tap[phase] << 6, delta as i8) >> 8);
                assert_eq!(interpolate_products(phase, [delta; 3]), expected);
            }
        }
    }

    #[test]
    fn signed_arithmetic_matches_register_rounding() {
        for acc in [-524288, -524287, -1, 0, 1, 524286, 524287] {
            for x in [-2097152, -1048577, -1, 0, 1, 1048575, 2097152] {
                let raw = addclip20(acc as u32, (x >> 1) as u32, (x & 1) as u32);
                assert_eq!(mix20(acc, x), sx20(raw as i32));
            }
            for gain in (0..32768).step_by(2) {
                let a = multi(acc, (gain >> 8) as i8);
                let b = multi(acc, ((gain >> 1) & 127) as i8);
                let carry = ((a >> 5) | (b >> 12)) & 1;
                let raw = addclip20((a >> 6) as u32, (b >> 13) as u32, carry as u32);
                assert_eq!(gain20(acc, gain), sx20(raw as i32));
            }
        }
    }

    #[test]
    fn clipping_between_taps_is_observable() {
        let clipped = add_delta(524287, 1, 0);
        assert_eq!(add_delta(clipped, -1, 0), 524286);
    }
}

#[inline]
pub(crate) fn eram_unpack(eram: &mut [u16; 16384], mut addr: i32, mut kind: i32) -> i32 {
    addr = (addr & 16383i32);
    let mut data: i32 = (eram[addr as usize] as i32);
    let mut val: i32 = (data & 16383i32);
    let mut sh: i32 = (((data).wrapping_shr(14i32 as u32)) & 3i32);
    val = (val).wrapping_shl(18i32 as u32);
    return (val)
        .wrapping_shr((((18i32).wrapping_sub((sh).wrapping_mul(2i32))).wrapping_add(kind)) as u32);
}
#[inline]
pub(crate) fn eram_pack(eram: &mut [u16; 16384], mut addr: i32, mut val: i32) {
    addr = (addr & 16383i32);
    let mut sh: i32 = 0i32;
    let mut top: i32 = (((val).wrapping_shr(13i32 as u32)) & 127i32);
    if ((top & 64i32) != 0) {
        top = (top ^ 127i32);
    }
    if (top >= 16i32) {
        sh = 3i32;
    } else {
        if (top >= 4i32) {
            sh = 2i32;
        } else {
            if (top >= 1i32) {
                sh = 1i32;
            } else {
                sh = 0i32;
            }
        }
    }
    let mut data: i32 = (((val).wrapping_shr(((sh).wrapping_mul(2i32)) as u32)) & 16383i32);
    data = (data | (sh).wrapping_shl(14i32 as u32));
    eram[addr as usize] = (data as u16);
}
