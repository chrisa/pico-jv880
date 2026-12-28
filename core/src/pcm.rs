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
#[cfg(feature = "pcm-batched")]
pub(crate) struct LiveVoices {
    started: [u32; 28],
    stolen: u32,
    selected: u32,
}

#[cfg(feature = "pcm-batched")]
impl LiveVoices {
    pub const EMPTY: Self = Self {
        started: [0; 28],
        stolen: 0,
        selected: 0,
    };
}

impl Emulator<'_> {
    #[inline]
    pub(crate) fn pcm_bus_read(&mut self, address: u8) -> u8 {
        #[cfg(feature = "pcm-link")]
        if let Some(data) = self.remote_pcm_command(crate::pcm_link::Command::Read(address)) {
            return data;
        }
        self.PCM_Read(address.into())
    }

    #[inline]
    pub(crate) fn pcm_bus_write(&mut self, address: u8, data: u8) {
        #[cfg(feature = "pcm-link")]
        if self
            .remote_pcm_command(crate::pcm_link::Command::Write(address, data))
            .is_some()
        {
            return;
        }
        self.PCM_Write(address.into(), data);
    }

    #[inline]
    pub fn PCM_Write(&mut self, mut address: u32, mut data: u8) {
        address = (address & (63i32 as u32));
        // JV writes the low byte of RAM2[7] with the old-key bit clear
        // when programming a new tone. Subsequent envelope writes (0x19)
        // continue throughout release and must not revive a stolen tone.
        #[cfg(feature = "pcm-batched")]
        if address == 0x1f && data & 0x20 == 0 && self.pcm.select_channel < 28 {
            let slot = self.pcm.select_channel as usize;
            self.live.started[slot] = self.frames as u32;
            self.live.stolen &= !(1 << slot);
        }
        if (address < (4i32 as u32)) {
            'switch13: {
                match (address & (3i32 as u32)) {
                    v if v == (0i32 as u32) => {
                        self.pcm.voice_mask_pending =
                            (self.pcm.voice_mask_pending & (!251658240i32 as u32));
                        self.pcm.voice_mask_pending = (self.pcm.voice_mask_pending
                            | (((data as i32) & 15i32).wrapping_shl(24i32 as u32) as u32));
                        break 'switch13;
                    }
                    v if v == (1i32 as u32) => {
                        self.pcm.voice_mask_pending =
                            (self.pcm.voice_mask_pending & (!16711680i32 as u32));
                        self.pcm.voice_mask_pending = (self.pcm.voice_mask_pending
                            | (((data as i32) & 255i32).wrapping_shl(16i32 as u32) as u32));
                        break 'switch13;
                    }
                    v if v == (2i32 as u32) => {
                        self.pcm.voice_mask_pending =
                            (self.pcm.voice_mask_pending & (!65280i32 as u32));
                        self.pcm.voice_mask_pending = (self.pcm.voice_mask_pending
                            | (((data as i32) & 255i32).wrapping_shl(8i32 as u32) as u32));
                        break 'switch13;
                    }
                    v if v == (3i32 as u32) => {
                        self.pcm.voice_mask_pending =
                            (self.pcm.voice_mask_pending & (!255i32 as u32));
                        self.pcm.voice_mask_pending = (self.pcm.voice_mask_pending
                            | (((data as i32) & 255i32).wrapping_shl(0i32 as u32) as u32));
                        break 'switch13;
                    }
                    _ => {}
                }
            }
            self.pcm.voice_mask_updating = (1i32 as u32);
        } else {
            if ((address >= (32i32 as u32)) && (address < (36i32 as u32))) {
                'switch14: {
                    match (address & (3i32 as u32)) {
                        v if v == (1i32 as u32) => {
                            self.pcm.wave_read_address =
                                (self.pcm.wave_read_address & (!16711680i32 as u32));
                            self.pcm.wave_read_address = (self.pcm.wave_read_address
                                | (((data as i32) & 255i32).wrapping_shl(16i32 as u32) as u32));
                            break 'switch14;
                        }
                        v if v == (2i32 as u32) => {
                            self.pcm.wave_read_address =
                                (self.pcm.wave_read_address & (!65280i32 as u32));
                            self.pcm.wave_read_address = (self.pcm.wave_read_address
                                | (((data as i32) & 255i32).wrapping_shl(8i32 as u32) as u32));
                            break 'switch14;
                        }
                        v if v == (3i32 as u32) => {
                            self.pcm.wave_read_address =
                                (self.pcm.wave_read_address & (!255i32 as u32));
                            self.pcm.wave_read_address = (self.pcm.wave_read_address
                                | (((data as i32) & 255i32).wrapping_shl(0i32 as u32) as u32));
                            self.pcm.wave_byte_latch = self.PCM_ReadROM(self.pcm.wave_read_address);
                            break 'switch14;
                        }
                        _ => {}
                    }
                }
            } else {
                if (address == (60i32 as u32)) {
                    self.pcm.config_reg_3c = data;
                } else {
                    if (address == (61i32 as u32)) {
                        self.pcm.config_reg_3d = data;
                    } else {
                        if (address == (62i32 as u32)) {
                            self.pcm.select_channel = (((data as i32) & 31i32) as u32);
                        } else {
                            if (((address >= (4i32 as u32)) && (address < (16i32 as u32)))
                                || ((address >= (36i32 as u32)) && (address < (48i32 as u32))))
                            {
                                'switch15: {
                                    match (address & (3i32 as u32)) {
                                        v if v == (1i32 as u32) => {
                                            self.pcm.write_latch =
                                                (self.pcm.write_latch & (!983040i32 as u32));
                                            self.pcm.write_latch = (self.pcm.write_latch
                                                | (((data as i32) & 15i32)
                                                    .wrapping_shl(16i32 as u32)
                                                    as u32));
                                            break 'switch15;
                                        }
                                        v if v == (2i32 as u32) => {
                                            self.pcm.write_latch =
                                                (self.pcm.write_latch & (!65280i32 as u32));
                                            self.pcm.write_latch = (self.pcm.write_latch
                                                | (((data as i32) & 255i32)
                                                    .wrapping_shl(8i32 as u32)
                                                    as u32));
                                            break 'switch15;
                                        }
                                        v if v == (3i32 as u32) => {
                                            self.pcm.write_latch =
                                                (self.pcm.write_latch & (!255i32 as u32));
                                            self.pcm.write_latch = (self.pcm.write_latch
                                                | (((data as i32) & 255i32)
                                                    .wrapping_shl(0i32 as u32)
                                                    as u32));
                                            break 'switch15;
                                        }
                                        _ => {}
                                    }
                                }
                                if ((address & (3i32 as u32)) == (3i32 as u32)) {
                                    let mut ix: i32 = 0i32;
                                    if ((address & (32i32 as u32)) != 0) {
                                        ix = (ix | 1i32);
                                    }
                                    if ((address & (8i32 as u32)) == (0i32 as u32)) {
                                        ix = (ix | 4i32);
                                    }
                                    if ((address & (4i32 as u32)) == (0i32 as u32)) {
                                        ix = (ix | 2i32);
                                    }
                                    ();
                                    self.pcm.ram1[self.pcm.select_channel as usize][ix as usize] =
                                        self.pcm.write_latch;
                                    ();
                                }
                            } else {
                                if (((address >= (16i32 as u32)) && (address < (32i32 as u32)))
                                    || ((address >= (48i32 as u32)) && (address < (56i32 as u32))))
                                {
                                    'switch16: {
                                        match (address & (1i32 as u32)) {
                                            v if v == (0i32 as u32) => {
                                                self.pcm.write_latch =
                                                    (self.pcm.write_latch & (!65280i32 as u32));
                                                self.pcm.write_latch = (self.pcm.write_latch
                                                    | (((data as i32) & 255i32)
                                                        .wrapping_shl(8i32 as u32)
                                                        as u32));
                                                break 'switch16;
                                            }
                                            v if v == (1i32 as u32) => {
                                                self.pcm.write_latch =
                                                    (self.pcm.write_latch & (!255i32 as u32));
                                                self.pcm.write_latch = (self.pcm.write_latch
                                                    | (((data as i32) & 255i32)
                                                        .wrapping_shl(0i32 as u32)
                                                        as u32));
                                                break 'switch16;
                                            }
                                            _ => {}
                                        }
                                    }
                                    if ((address & (1i32 as u32)) == (1i32 as u32)) {
                                        let mut ix: i32 = ((((address).wrapping_shr(1i32 as u32))
                                            & (7i32 as u32))
                                            as i32);
                                        if ((address & (32i32 as u32)) != 0) {
                                            ix = (ix | 8i32);
                                        }
                                        ();
                                        self.pcm.ram2[self.pcm.select_channel as usize]
                                            [ix as usize] = (self.pcm.write_latch as u16);
                                        ();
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
    pub fn PCM_Read(&mut self, mut address: u32) -> u8 {
        address = (address & (63i32 as u32));
        if (address < (4i32 as u32)) {
            if (self.pcm.voice_mask_updating != 0) {
                self.pcm.voice_mask = self.pcm.voice_mask_pending;
            }
            self.pcm.voice_mask_updating = (0i32 as u32);
        } else {
            if ((address == (60i32 as u32)) || (address == (62i32 as u32))) {
                ();
                let mut status: u8 = (0i32 as u8);
                if ((address == (62i32 as u32)) && (self.pcm.irq_assert != 0)) {
                    self.pcm.irq_assert = (0i32 as u32);
                    self.MCU_GA_SetGAInt(5i32, 0i32);
                }
                status = (((status as u32) | self.pcm.irq_channel) as u8);
                if (self.pcm.voice_mask_updating != 0) {
                    status = (((status as i32) | 32i32) as u8);
                }
                ();
                return status;
            } else {
                if (address == (63i32 as u32)) {
                    return self.pcm.wave_byte_latch;
                } else {
                    if (((address >= (4i32 as u32)) && (address < (16i32 as u32)))
                        || ((address >= (36i32 as u32)) && (address < (48i32 as u32))))
                    {
                        if ((address & (3i32 as u32)) == (1i32 as u32)) {
                            let mut ix: i32 = 0i32;
                            if ((address & (32i32 as u32)) != 0) {
                                ix = (ix | 1i32);
                            }
                            if ((address & (8i32 as u32)) == (0i32 as u32)) {
                                ix = (ix | 4i32);
                            }
                            if ((address & (4i32 as u32)) == (0i32 as u32)) {
                                ix = (ix | 2i32);
                            }
                            self.pcm.read_latch =
                                self.pcm.ram1[self.pcm.select_channel as usize][ix as usize];
                        }
                    } else {
                        if (((address >= (16i32 as u32)) && (address < (32i32 as u32)))
                            || ((address >= (48i32 as u32)) && (address < (56i32 as u32))))
                        {
                            if ((address & (1i32 as u32)) == (0i32 as u32)) {
                                let mut ix: i32 = ((((address).wrapping_shr(1i32 as u32))
                                    & (7i32 as u32))
                                    as i32);
                                if ((address & (32i32 as u32)) != 0) {
                                    ix = (ix | 8i32);
                                }
                                self.pcm.read_latch =
                                    (self.pcm.ram2[self.pcm.select_channel as usize][ix as usize]
                                        as u32);
                            }
                        } else {
                            if ((address >= (57i32 as u32)) && (address <= (59i32 as u32))) {
                                'switch17: {
                                    match (address & (3i32 as u32)) {
                                        v if v == (1i32 as u32) => {
                                            return ((((self.pcm.read_latch)
                                                .wrapping_shr(16i32 as u32))
                                                & (15i32 as u32))
                                                as u8);
                                        }
                                        v if v == (2i32 as u32) => {
                                            return ((((self.pcm.read_latch)
                                                .wrapping_shr(8i32 as u32))
                                                & (255i32 as u32))
                                                as u8);
                                        }
                                        v if v == (3i32 as u32) => {
                                            return ((((self.pcm.read_latch)
                                                .wrapping_shr(0i32 as u32))
                                                & (255i32 as u32))
                                                as u8);
                                        }
                                        _ => {}
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        return (0i32 as u8);
    }
    #[inline]
    pub fn PCM_Reset(&mut self) {
        self.pcm = PcmState::ZERO;
        #[cfg(feature = "pcm-batched")]
        {
            self.live = LiveVoices::EMPTY;
        }
    }
    #[inline]
    pub fn eram_unpack(&mut self, mut addr: i32, mut kind: i32) -> i32 {
        addr = (addr & 16383i32);
        let mut data: i32 = (self.pcm.eram[addr as usize] as i32);
        let mut val: i32 = (data & 16383i32);
        let mut sh: i32 = (((data).wrapping_shr(14i32 as u32)) & 3i32);
        val = (val).wrapping_shl(18i32 as u32);
        return (val).wrapping_shr(
            (((18i32).wrapping_sub((sh).wrapping_mul(2i32))).wrapping_add(kind)) as u32,
        );
    }
    #[inline]
    pub fn eram_pack(&mut self, mut addr: i32, mut val: i32) {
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
        self.pcm.eram[addr as usize] = (data as u16);
    }
    #[inline]
    pub fn PCM_Update(&mut self, cycles_target: u64) {
        self.pcm_update::<{ cfg!(feature = "pcm-simd") }>(cycles_target);
    }

    /// Keep the scalar reference callable in the host SIMD benchmark.
    #[cfg(feature = "pcm-simd")]
    pub fn pcm_update_scalar(&mut self, cycles_target: u64) {
        self.pcm_update::<false>(cycles_target);
    }

    #[cfg(feature = "pcm-batched")]
    pub fn pcm_update_single_core(&mut self, cycles_target: u64, voice_slots: usize) {
        self.pcm_update_impl::<false, false>(cycles_target, voice_slots, None, |_, _| {});
    }

    /// Run the voice groups independently. The callback must finish both
    /// groups before returning, so clipping and IRQs can commit in slot order.
    #[cfg(feature = "pcm-batched")]
    pub fn pcm_update_with_workers(
        &mut self,
        cycles_target: u64,
        voice_slots: usize,
        workers: impl FnMut(PcmVoiceBatch<'_>, PcmVoiceBatch<'_>),
    ) {
        self.pcm_update_impl::<false, true>(cycles_target, voice_slots, None, workers);
    }

    #[cfg(feature = "pcm-batched")]
    pub fn live_voice_mask(&self) -> u32 {
        self.live.selected
    }

    // A fading tone can retain a nonzero target for hundreds of ms.
    // Steal oldest first within each class, regardless of hardware row.
    #[cfg(feature = "pcm-batched")]
    fn select_live_voices(&mut self, budget: usize) -> u32 {
        let mut wanted = 0u32;
        let mut tails = 0u32;
        for (index, row) in self.pcm.ram2[..28].iter().enumerate() {
            if row[4] >> 8 != 0 {
                wanted |= 1 << index;
            } else if row[10] & 0x7fff != 0 {
                tails |= 1 << index;
            }
        }
        let mut mask = (wanted | tails) & !self.live.stolen;
        while mask.count_ones() as usize > budget {
            let mut candidates = mask & tails;
            if candidates == 0 {
                candidates = mask;
            }
            let mut victim = candidates.trailing_zeros() as usize;
            let now = self.frames as u32;
            while candidates != 0 {
                let i = candidates.trailing_zeros() as usize;
                candidates &= candidates - 1;
                if now.wrapping_sub(self.live.started[i])
                    > now.wrapping_sub(self.live.started[victim])
                {
                    victim = i;
                }
            }
            self.live.stolen |= 1 << victim;
            mask &= !(1 << victim);
            // Firmware polls this level before reusing a hardware row.
            // A frozen, nonzero envelope can make it wait for a timeout.
            self.pcm.ram2[victim][10] = 0;
        }
        self.live.selected = mask;
        mask
    }

    #[cfg(feature = "pcm-batched")]
    pub fn pcm_update_live(
        &mut self,
        cycles_target: u64,
        budget: usize,
        workers: impl FnMut(PcmVoiceBatch<'_>, PcmVoiceBatch<'_>),
    ) {
        let mask = self.select_live_voices(budget);
        self.pcm_update_impl::<false, true>(cycles_target, 28, Some(mask), workers);
    }

    #[inline]
    fn pcm_update<const SIMD: bool>(&mut self, cycles_target: u64) {
        self.pcm_update_impl::<SIMD, { cfg!(feature = "pcm-batched") }>(
            cycles_target,
            28,
            None,
            |first, second| {
                first.render();
                second.render();
            },
        );
    }

    #[inline]
    fn pcm_update_impl<const SIMD: bool, const BATCHED: bool>(
        &mut self,
        cycles_target: u64,
        voice_slots: usize,
        selection: Option<u32>,
        mut workers: impl FnMut(PcmVoiceBatch<'_>, PcmVoiceBatch<'_>),
    ) {
        const REG_SLOTS: i32 = 28;
        assert!(voice_slots <= REG_SLOTS as usize);
        const WRITE_MASK: i32 = 3;
        const CYCLES_PER_SAMPLE: u64 = 625;
        const BLOCK_SIZE: u64 = 32;
        let voice_active_all = (self.pcm.voice_mask & self.pcm.voice_mask_pending) as i32;
        while self.pcm.cycles < cycles_target {
            // The single-core caller normally only needs one step. Bound
            // catch-up before dividing so the M33 can use 32-bit arithmetic.
            let cycles_left = cycles_target - self.pcm.cycles;
            let samples_this_block = if cycles_left < 2 * CYCLES_PER_SAMPLE {
                1
            } else {
                (cycles_left.min(BLOCK_SIZE * CYCLES_PER_SAMPLE) as u32 / CYCLES_PER_SAMPLE as u32)
                    as i32
            };
            ();
            {
                let mut sample_i: i32 = 0i32;
                'loop7: while (sample_i < samples_this_block) {
                    {
                        let mut shifter: i32 =
                            (self.pcm.ram2[30i32 as usize][10i32 as usize] as i32);
                        let mut xr: i32 = ((((((shifter).wrapping_shr(0i32 as u32))
                            ^ ((shifter).wrapping_shr(1i32 as u32)))
                            ^ ((shifter).wrapping_shr(7i32 as u32)))
                            ^ ((shifter).wrapping_shr(12i32 as u32)))
                            & 1i32);
                        shifter = (((shifter).wrapping_shr(1i32 as u32))
                            | ((xr).wrapping_shl(15i32 as u32)));
                        self.pcm.ram2[30i32 as usize][10i32 as usize] = (shifter as u16);
                        self.pcm.accum_l = (addclip20(
                            (self.pcm.accum_l as u32),
                            self.pcm.ram1[30i32 as usize][0i32 as usize],
                            (0i32 as u32),
                        ) as i32);
                        self.pcm.accum_r = (addclip20(
                            (self.pcm.accum_r as u32),
                            self.pcm.ram1[30i32 as usize][1i32 as usize],
                            (0i32 as u32),
                        ) as i32);
                        let mut noise_mask: i32 = 0i32;
                        let mut orval: i32 = 0i32;
                        self.pcm.ram1[30i32 as usize][2i32 as usize] = addclip20(
                            (self.pcm.accum_l as u32),
                            ((orval | (shifter & noise_mask)) as u32),
                            (0i32 as u32),
                        );
                        self.pcm.ram1[30i32 as usize][4i32 as usize] = addclip20(
                            (self.pcm.accum_r as u32),
                            ((orval | (shifter & noise_mask)) as u32),
                            (0i32 as u32),
                        );
                        self.pcm.ram1[30i32 as usize][0i32 as usize] =
                            ((self.pcm.accum_l & WRITE_MASK) as u32);
                        self.pcm.ram1[30i32 as usize][1i32 as usize] =
                            ((self.pcm.accum_r & WRITE_MASK) as u32);
                        let mut outL: i32 =
                            (((self.pcm.ram1[30i32 as usize][2i32 as usize] & (!WRITE_MASK as u32))
                                .wrapping_shl(12i32 as u32)) as i32);
                        let mut outR: i32 =
                            (((self.pcm.ram1[30i32 as usize][4i32 as usize] & (!WRITE_MASK as u32))
                                .wrapping_shl(12i32 as u32)) as i32);
                        let mut tt: [i32; 2] = [outL, outR];
                        self.post_sample(tt);
                        xr = ((((((shifter).wrapping_shr(0i32 as u32))
                            ^ ((shifter).wrapping_shr(1i32 as u32)))
                            ^ ((shifter).wrapping_shr(7i32 as u32)))
                            ^ ((shifter).wrapping_shr(12i32 as u32)))
                            & 1i32);
                        shifter = (((shifter).wrapping_shr(1i32 as u32))
                            | ((xr).wrapping_shl(15i32 as u32)));
                        self.pcm.accum_l = (addclip20(
                            (self.pcm.accum_l as u32),
                            self.pcm.ram1[30i32 as usize][0i32 as usize],
                            (0i32 as u32),
                        ) as i32);
                        self.pcm.accum_r = (addclip20(
                            (self.pcm.accum_r as u32),
                            self.pcm.ram1[30i32 as usize][1i32 as usize],
                            (0i32 as u32),
                        ) as i32);
                        self.pcm.ram1[30i32 as usize][3i32 as usize] = addclip20(
                            (self.pcm.accum_l as u32),
                            ((orval | (shifter & noise_mask)) as u32),
                            (0i32 as u32),
                        );
                        self.pcm.ram1[30i32 as usize][5i32 as usize] = addclip20(
                            (self.pcm.accum_r as u32),
                            ((orval | (shifter & noise_mask)) as u32),
                            (0i32 as u32),
                        );
                        self.pcm.ram2[30i32 as usize][10i32 as usize] = (shifter as u16);
                        self.pcm.ram1[30i32 as usize][0i32 as usize] =
                            ((self.pcm.accum_l & WRITE_MASK) as u32);
                        self.pcm.ram1[30i32 as usize][1i32 as usize] =
                            ((self.pcm.accum_r & WRITE_MASK) as u32);
                        tt[0i32 as usize] =
                            (((self.pcm.ram1[30i32 as usize][3i32 as usize] & (!WRITE_MASK as u32))
                                .wrapping_shl(12i32 as u32)) as i32);
                        tt[1i32 as usize] =
                            (((self.pcm.ram1[30i32 as usize][5i32 as usize] & (!WRITE_MASK as u32))
                                .wrapping_shl(12i32 as u32)) as i32);
                        self.post_sample(tt);
                    }
                    {
                        if !(self.pcm.nfs != 0) {
                            self.pcm.tv_counter =
                                (self.pcm.ram2[31i32 as usize][8i32 as usize] as u32);
                        }
                        self.pcm.tv_counter = (((self.pcm.tv_counter).wrapping_sub((1i32 as u32)))
                            & (16383i32 as u32));
                    }
                    {
                        let mut r318: i32 = (self.pcm.ram2[31i32 as usize][8i32 as usize] as i32);
                        let mut a: i32 = (r318 & 32767i32);
                        let mut b: i32 = (((16384i32).wrapping_sub(r318)) & 32767i32);
                        if ((r318 & 32768i32) != 0) {
                            self.pcm.ram2[31i32 as usize][9i32 as usize] = (a as u16);
                        } else {
                            self.pcm.ram2[31i32 as usize][10i32 as usize] = (a as u16);
                        }
                        if ((((16384i32).wrapping_sub(r318)) & 32768i32) != 0) {
                            self.pcm.ram2[31i32 as usize][10i32 as usize] = (b as u16);
                        } else {
                            self.pcm.ram2[31i32 as usize][9i32 as usize] = (b as u16);
                        }
                    }
                    {
                        let mut v1: i32 = (self.pcm.ram2[31i32 as usize][1i32 as usize] as i32);
                        let mut m1: i32 = ((multi(
                            (self.pcm.ram1[29i32 as usize][1i32 as usize] as i32),
                            ((v1).wrapping_shr(8i32 as u32) as i8),
                        ))
                        .wrapping_shr(5i32 as u32));
                        let mut m2: i32 =
                            ((multi(self.pcm.rcsum[1i32 as usize], ((v1 & 255i32) as i8)))
                                .wrapping_shr(5i32 as u32));
                        self.pcm.ram1[29i32 as usize][1i32 as usize] = addclip20(
                            ((m1).wrapping_shr(1i32 as u32) as u32),
                            ((m2).wrapping_shr(1i32 as u32) as u32),
                            (((m1 | m2) & 1i32) as u32),
                        );
                    }
                    {
                        let mut okey: i32 =
                            ((((self.pcm.ram2[31i32 as usize][7i32 as usize] as i32) & 32i32)
                                != 0i32) as i32);
                        let mut active: i32 = (okey);
                        let mut u: i32 = 0i32;
                        {
                            let result = calc_tv(
                                self.pcm.tv_counter,
                                1i32,
                                (self.pcm.ram2[30i32 as usize][0i32 as usize] as i32),
                                self.pcm.ram2[30i32 as usize][9i32 as usize],
                                active,
                            );
                            self.pcm.ram2[30i32 as usize][9i32 as usize] = result.level;
                            u = result.volume;
                        };
                    }
                    {
                        let mut v1: i32 = (self.pcm.ram2[30i32 as usize][1i32 as usize] as i32);
                        let mut m1: i32 = ((multi(
                            (self.pcm.ram1[29i32 as usize][0i32 as usize] as i32),
                            (((v1).wrapping_shr(8i32 as u32)) as i8),
                        ))
                        .wrapping_shr(5i32 as u32));
                        let mut m2: i32 =
                            ((multi(self.pcm.rcsum[0i32 as usize], ((v1 & 255i32) as i8)))
                                .wrapping_shr(5i32 as u32));
                        self.pcm.ram1[29i32 as usize][0i32 as usize] = addclip20(
                            ((m1).wrapping_shr(1i32 as u32) as u32),
                            ((m2).wrapping_shr(1i32 as u32) as u32),
                            (((m1 | m2) & 1i32) as u32),
                        );
                    }
                    let mut rcadd: [i32; 6] = [0i32, 0i32, 0i32, 0i32, 0i32, 0i32];
                    let mut rcadd2: [i32; 6] = [0i32, 0i32, 0i32, 0i32, 0i32, 0i32];
                    {
                        {
                            let mut v1: i32 = (self.pcm.ram2[30i32 as usize][4i32 as usize] as i32);
                            let mut m1: i32 = ((multi(
                                (self.pcm.ram1[29i32 as usize][0i32 as usize] as i32),
                                (((v1).wrapping_shr(8i32 as u32)) as i8),
                            ))
                            .wrapping_shr(6i32 as u32));
                            let mut s1: i32 = self.eram_unpack(
                                ((self.pcm.ram2[28i32 as usize][1i32 as usize] as u32)
                                    .wrapping_add(self.pcm.tv_counter)
                                    as i32),
                                1i32,
                            );
                            let mut s2: i32 = self.eram_unpack(
                                ((self.pcm.ram2[28i32 as usize][1i32 as usize] as u32)
                                    .wrapping_add(self.pcm.tv_counter)
                                    as i32),
                                0,
                            );
                            let mut v2: i32 = (if ((v1 & 48i32) != 0i32) { s1 } else { 0i32 });
                            let mut v3: i32 =
                                (addclip20((m1 as u32), ((v2 ^ 1048575i32) as u32), (1i32 as u32))
                                    as i32);
                            self.pcm.ram1[29i32 as usize][4i32 as usize] = (v3 as u32);
                            let mut m2: i32 =
                                ((multi(v3, ((v1 & 255i32) as i8))).wrapping_shr(5i32 as u32));
                            self.pcm.ram1[29i32 as usize][5i32 as usize] = addclip20(
                                ((m2).wrapping_shr(1i32 as u32) as u32),
                                (s2 as u32),
                                ((m2 & 1i32) as u32),
                            );
                        }
                        {
                            let mut v1: i32 = (self.pcm.ram2[30i32 as usize][4i32 as usize] as i32);
                            let mut s1: i32 = self.eram_unpack(
                                ((self.pcm.ram2[28i32 as usize][2i32 as usize] as u32)
                                    .wrapping_add(self.pcm.tv_counter)
                                    as i32),
                                1i32,
                            );
                            let mut s2: i32 = self.eram_unpack(
                                ((self.pcm.ram2[28i32 as usize][2i32 as usize] as u32)
                                    .wrapping_add(self.pcm.tv_counter)
                                    as i32),
                                0,
                            );
                            let mut v2: i32 = (if ((v1 & 48i32) != 0i32) { s1 } else { 0i32 });
                            let mut v3: i32 = (addclip20(
                                self.pcm.ram1[29i32 as usize][5i32 as usize],
                                ((v2 ^ 1048575i32) as u32),
                                (1i32 as u32),
                            ) as i32);
                            self.pcm.ram1[29i32 as usize][5i32 as usize] = (v3 as u32);
                            let mut m2: i32 =
                                ((multi(v3, ((v1 & 255i32) as i8))).wrapping_shr(5i32 as u32));
                            self.pcm.ram1[28i32 as usize][0i32 as usize] = addclip20(
                                ((m2).wrapping_shr(1i32 as u32) as u32),
                                (s2 as u32),
                                ((m2 & 1i32) as u32),
                            );
                        }
                        {
                            let mut v1: i32 = (self.pcm.ram2[30i32 as usize][4i32 as usize] as i32);
                            let mut s1: i32 = self.eram_unpack(
                                ((self.pcm.ram2[28i32 as usize][3i32 as usize] as u32)
                                    .wrapping_add(self.pcm.tv_counter)
                                    as i32),
                                1i32,
                            );
                            let mut s2: i32 = self.eram_unpack(
                                ((self.pcm.ram2[28i32 as usize][3i32 as usize] as u32)
                                    .wrapping_add(self.pcm.tv_counter)
                                    as i32),
                                0,
                            );
                            let mut v2: i32 = (if ((v1 & 48i32) != 0i32) { s1 } else { 0i32 });
                            let mut v3: i32 = (addclip20(
                                self.pcm.ram1[28i32 as usize][0i32 as usize],
                                ((v2 ^ 1048575i32) as u32),
                                (1i32 as u32),
                            ) as i32);
                            self.pcm.ram1[28i32 as usize][0i32 as usize] = (v3 as u32);
                            let mut m2: i32 =
                                ((multi(v3, ((v1 & 255i32) as i8))).wrapping_shr(5i32 as u32));
                            self.pcm.ram1[28i32 as usize][1i32 as usize] = addclip20(
                                ((m2).wrapping_shr(1i32 as u32) as u32),
                                (s2 as u32),
                                ((m2 & 1i32) as u32),
                            );
                            self.pcm.ram1[28i32 as usize][2i32 as usize] = (self.eram_unpack(
                                ((self.pcm.ram2[28i32 as usize][5i32 as usize] as u32)
                                    .wrapping_add(self.pcm.tv_counter)
                                    as i32),
                                0,
                            )
                                as u32);
                        }
                        {
                            let mut v1: i32 = (self.pcm.ram2[30i32 as usize][5i32 as usize] as i32);
                            let mut s1: i32 = self.eram_unpack(
                                ((self.pcm.ram2[28i32 as usize][4i32 as usize] as u32)
                                    .wrapping_add(self.pcm.tv_counter)
                                    as i32),
                                1i32,
                            );
                            let mut s2: i32 = self.eram_unpack(
                                ((self.pcm.ram2[28i32 as usize][4i32 as usize] as u32)
                                    .wrapping_add(self.pcm.tv_counter)
                                    as i32),
                                0,
                            );
                            let mut v2: i32 = (if ((v1 & 48i32) != 0i32) { s1 } else { 0i32 });
                            let mut v3: i32 = (addclip20(
                                self.pcm.ram1[28i32 as usize][1i32 as usize],
                                ((v2 ^ 1048575i32) as u32),
                                (1i32 as u32),
                            ) as i32);
                            self.pcm.ram1[28i32 as usize][1i32 as usize] = (v3 as u32);
                            let mut m2: i32 =
                                ((multi(v3, ((v1 & 255i32) as i8))).wrapping_shr(5i32 as u32));
                            self.pcm.ram1[28i32 as usize][3i32 as usize] = addclip20(
                                ((m2).wrapping_shr(1i32 as u32) as u32),
                                (s2 as u32),
                                ((m2 & 1i32) as u32),
                            );
                            self.pcm.ram1[28i32 as usize][4i32 as usize] = (self.eram_unpack(
                                ((self.pcm.ram2[29i32 as usize][1i32 as usize] as u32)
                                    .wrapping_add(self.pcm.tv_counter)
                                    as i32),
                                0,
                            )
                                as u32);
                        }
                        {
                            let mut v1: i32 = (self.pcm.ram2[30i32 as usize][7i32 as usize] as i32);
                            let mut m1: i32 = ((multi(
                                (self.pcm.ram1[29i32 as usize][2i32 as usize] as i32),
                                (((v1).wrapping_shr(8i32 as u32)) as i8),
                            ))
                            .wrapping_shr(5i32 as u32));
                            let mut s1: i32 = self.eram_unpack(
                                ((self.pcm.ram2[29i32 as usize][0i32 as usize] as u32)
                                    .wrapping_add(self.pcm.tv_counter)
                                    as i32),
                                0,
                            );
                            let mut m2: i32 =
                                ((multi(s1, ((v1 & 255i32) as i8))).wrapping_shr(5i32 as u32));
                            self.pcm.ram1[29i32 as usize][2i32 as usize] = addclip20(
                                ((m1).wrapping_shr(1i32 as u32) as u32),
                                ((m2).wrapping_shr(1i32 as u32) as u32),
                                (((m1 | m2) & 1i32) as u32),
                            );
                            self.eram_pack(
                                ((self.pcm.ram2[28i32 as usize][0i32 as usize] as u32)
                                    .wrapping_add(self.pcm.tv_counter)
                                    as i32),
                                (self.pcm.ram1[29i32 as usize][4i32 as usize] as i32),
                            );
                        }
                        {
                            let mut v1: i32 = (self.pcm.ram2[30i32 as usize][8i32 as usize] as i32);
                            let mut m1: i32 = ((multi(
                                (self.pcm.ram1[29i32 as usize][3i32 as usize] as i32),
                                (((v1).wrapping_shr(8i32 as u32)) as i8),
                            ))
                            .wrapping_shr(5i32 as u32));
                            let mut s1: i32 = self.eram_unpack(
                                ((self.pcm.ram2[29i32 as usize][8i32 as usize] as u32)
                                    .wrapping_add(self.pcm.tv_counter)
                                    as i32),
                                0,
                            );
                            let mut m2: i32 =
                                ((multi(s1, ((v1 & 255i32) as i8))).wrapping_shr(5i32 as u32));
                            self.pcm.ram1[29i32 as usize][3i32 as usize] = addclip20(
                                ((m1).wrapping_shr(1i32 as u32) as u32),
                                ((m2).wrapping_shr(1i32 as u32) as u32),
                                (((m1 | m2) & 1i32) as u32),
                            );
                            self.eram_pack(
                                ((self.pcm.ram2[28i32 as usize][1i32 as usize] as u32)
                                    .wrapping_add(self.pcm.tv_counter)
                                    as i32),
                                (self.pcm.ram1[29i32 as usize][5i32 as usize] as i32),
                            );
                            self.eram_pack(
                                ((self.pcm.ram2[28i32 as usize][2i32 as usize] as u32)
                                    .wrapping_add(self.pcm.tv_counter)
                                    as i32),
                                (self.pcm.ram1[28i32 as usize][0i32 as usize] as i32),
                            );
                        }
                        {
                            let mut v1: i32 = (self.pcm.ram2[30i32 as usize][9i32 as usize] as i32);
                            let mut v2: i32 = (self.pcm.ram1[28i32 as usize][3i32 as usize] as i32);
                            let mut m1: i32 = ((multi(
                                (self.pcm.ram1[29i32 as usize][2i32 as usize] as i32),
                                (((v1).wrapping_shr(8i32 as u32)) as i8),
                            ))
                            .wrapping_shr(5i32 as u32));
                            let mut m2: i32 = ((multi(
                                (self.pcm.ram1[29i32 as usize][3i32 as usize] as i32),
                                (((v1).wrapping_shr(8i32 as u32)) as i8),
                            ))
                            .wrapping_shr(5i32 as u32));
                            self.pcm.ram1[28i32 as usize][3i32 as usize] = addclip20(
                                (v2 as u32),
                                ((m1).wrapping_shr(1i32 as u32) as u32),
                                ((m1 & 1i32) as u32),
                            );
                            self.pcm.ram1[28i32 as usize][5i32 as usize] = addclip20(
                                (v2 as u32),
                                ((m2).wrapping_shr(1i32 as u32) as u32),
                                ((m2 & 1i32) as u32),
                            );
                            self.eram_pack(
                                ((self.pcm.ram2[28i32 as usize][3i32 as usize] as u32)
                                    .wrapping_add(self.pcm.tv_counter)
                                    as i32),
                                (self.pcm.ram1[28i32 as usize][1i32 as usize] as i32),
                            );
                        }
                        {
                            let mut v1: i32 = (self.pcm.ram2[30i32 as usize][6i32 as usize] as i32);
                            let mut m1: i32 = ((multi(
                                (self.pcm.ram1[28i32 as usize][2i32 as usize] as i32),
                                ((v1).wrapping_shr(8i32 as u32) as i8),
                            ))
                            .wrapping_shr(5i32 as u32));
                            let mut v2: i32 = (addclip20(
                                self.pcm.ram1[28i32 as usize][3i32 as usize],
                                ((m1).wrapping_shr(1i32 as u32) as u32),
                                ((m1 & 1i32) as u32),
                            ) as i32);
                            self.pcm.ram1[28i32 as usize][3i32 as usize] = (v2 as u32);
                            let mut m2: i32 =
                                ((multi(v2, ((v1 & 255i32) as i8))).wrapping_shr(5i32 as u32));
                            self.pcm.ram1[28i32 as usize][2i32 as usize] = addclip20(
                                self.pcm.ram1[28i32 as usize][2i32 as usize],
                                ((m2).wrapping_shr(1i32 as u32) as u32),
                                ((m2 & 1i32) as u32),
                            );
                            self.pcm.ram1[28i32 as usize][1i32 as usize] = (self.eram_unpack(
                                ((self.pcm.ram2[28i32 as usize][9i32 as usize] as u32)
                                    .wrapping_add(self.pcm.tv_counter)
                                    as i32),
                                0,
                            )
                                as u32);
                        }
                        {
                            let mut v1: i32 = (self.pcm.ram2[30i32 as usize][6i32 as usize] as i32);
                            let mut m1: i32 = ((multi(
                                (self.pcm.ram1[28i32 as usize][4i32 as usize] as i32),
                                ((v1).wrapping_shr(8i32 as u32) as i8),
                            ))
                            .wrapping_shr(5i32 as u32));
                            let mut v2: i32 = (addclip20(
                                self.pcm.ram1[28i32 as usize][5i32 as usize],
                                ((m1).wrapping_shr(1i32 as u32) as u32),
                                ((m1 & 1i32) as u32),
                            ) as i32);
                            self.pcm.ram1[28i32 as usize][5i32 as usize] = (v2 as u32);
                            let mut m2: i32 =
                                ((multi(v2, ((v1 & 255i32) as i8))).wrapping_shr(5i32 as u32));
                            self.pcm.ram1[28i32 as usize][4i32 as usize] = addclip20(
                                self.pcm.ram1[28i32 as usize][4i32 as usize],
                                ((m2).wrapping_shr(1i32 as u32) as u32),
                                ((m2 & 1i32) as u32),
                            );
                            self.pcm.ram1[29i32 as usize][4i32 as usize] = (self.eram_unpack(
                                ((self.pcm.ram2[29i32 as usize][5i32 as usize] as u32)
                                    .wrapping_add(self.pcm.tv_counter)
                                    as i32),
                                0,
                            )
                                as u32);
                        }
                        {
                            let mut v1: i32 = (self.pcm.ram2[30i32 as usize][6i32 as usize] as i32);
                            let mut v2: i32 = (self.pcm.ram1[28i32 as usize][1i32 as usize] as i32);
                            let mut m1: i32 = ((multi(v2, ((v1).wrapping_shr(8i32 as u32) as i8)))
                                .wrapping_shr(5i32 as u32));
                            let mut s1: i32 = self.eram_unpack(
                                ((self.pcm.ram2[28i32 as usize][8i32 as usize] as u32)
                                    .wrapping_add(self.pcm.tv_counter)
                                    as i32),
                                0,
                            );
                            let mut v3: i32 = (addclip20(
                                ((m1).wrapping_shr(1i32 as u32) as u32),
                                (s1 as u32),
                                ((m1 & 1i32) as u32),
                            ) as i32);
                            self.pcm.ram1[28i32 as usize][1i32 as usize] = (v3 as u32);
                            let mut m2: i32 =
                                ((multi(v3, ((v1 & 255i32) as i8))).wrapping_shr(5i32 as u32));
                            self.pcm.ram1[29i32 as usize][5i32 as usize] = addclip20(
                                ((m2).wrapping_shr(1i32 as u32) as u32),
                                (v2 as u32),
                                ((m2 & 1i32) as u32),
                            );
                            self.eram_pack(
                                ((self.pcm.ram2[28i32 as usize][4i32 as usize] as u32)
                                    .wrapping_add(self.pcm.tv_counter)
                                    as i32),
                                (self.pcm.ram1[28i32 as usize][3i32 as usize] as i32),
                            );
                        }
                        {
                            let mut v1: i32 = (self.pcm.ram2[30i32 as usize][6i32 as usize] as i32);
                            let mut v2: i32 = (self.pcm.ram1[29i32 as usize][4i32 as usize] as i32);
                            let mut m1: i32 = ((multi(v2, ((v1).wrapping_shr(8i32 as u32) as i8)))
                                .wrapping_shr(5i32 as u32));
                            let mut s1: i32 = self.eram_unpack(
                                ((self.pcm.ram2[29i32 as usize][4i32 as usize] as u32)
                                    .wrapping_add(self.pcm.tv_counter)
                                    as i32),
                                0,
                            );
                            let mut v3: i32 = (addclip20(
                                ((m1).wrapping_shr(1i32 as u32) as u32),
                                (s1 as u32),
                                ((m1 & 1i32) as u32),
                            ) as i32);
                            self.pcm.ram1[29i32 as usize][4i32 as usize] = (v3 as u32);
                            let mut m2: i32 =
                                ((multi(v3, ((v1 & 255i32) as i8))).wrapping_shr(5i32 as u32));
                            self.pcm.ram1[28i32 as usize][0i32 as usize] = addclip20(
                                ((m2).wrapping_shr(1i32 as u32) as u32),
                                (v2 as u32),
                                ((m2 & 1i32) as u32),
                            );
                            self.eram_pack(
                                ((self.pcm.ram2[28i32 as usize][5i32 as usize] as u32)
                                    .wrapping_add(self.pcm.tv_counter)
                                    as i32),
                                (self.pcm.ram1[28i32 as usize][2i32 as usize] as i32),
                            );
                            self.eram_pack(
                                ((self.pcm.ram2[29i32 as usize][0i32 as usize] as u32)
                                    .wrapping_add(self.pcm.tv_counter)
                                    as i32),
                                (self.pcm.ram1[28i32 as usize][5i32 as usize] as i32),
                            );
                        }
                        {
                            self.pcm.ram1[28i32 as usize][5i32 as usize] = (self.eram_unpack(
                                ((self.pcm.ram2[28i32 as usize][6i32 as usize] as u32)
                                    .wrapping_add(self.pcm.tv_counter)
                                    as i32),
                                0,
                            )
                                as u32);
                        }
                        {
                            let mut s1: i32 = self.eram_unpack(
                                ((self.pcm.ram2[28i32 as usize][10i32 as usize] as u32)
                                    .wrapping_add(self.pcm.tv_counter)
                                    as i32),
                                0,
                            );
                            self.pcm.ram1[28i32 as usize][5i32 as usize] = addclip20(
                                self.pcm.ram1[28i32 as usize][5i32 as usize],
                                (s1 as u32),
                                (0i32 as u32),
                            );
                            self.pcm.ram1[28i32 as usize][2i32 as usize] = (self.eram_unpack(
                                ((self.pcm.ram2[29i32 as usize][2i32 as usize] as u32)
                                    .wrapping_add(self.pcm.tv_counter)
                                    as i32),
                                0,
                            )
                                as u32);
                        }
                        {
                            let mut s1: i32 = self.eram_unpack(
                                ((self.pcm.ram2[29i32 as usize][6i32 as usize] as u32)
                                    .wrapping_add(self.pcm.tv_counter)
                                    as i32),
                                0,
                            );
                            let mut t1: i32 = (addclip20(
                                (s1 as u32),
                                self.pcm.ram1[28i32 as usize][2i32 as usize],
                                (0i32 as u32),
                            ) as i32);
                            self.pcm.ram1[28i32 as usize][5i32 as usize] = addclip20(
                                (t1 as u32),
                                self.pcm.ram1[28i32 as usize][5i32 as usize],
                                (0i32 as u32),
                            );
                            self.pcm.ram1[28i32 as usize][2i32 as usize] = (self.eram_unpack(
                                ((self.pcm.ram2[28i32 as usize][7i32 as usize] as u32)
                                    .wrapping_add(self.pcm.tv_counter)
                                    as i32),
                                0,
                            )
                                as u32);
                        }
                        {
                            let mut s1: i32 = self.eram_unpack(
                                ((self.pcm.ram2[28i32 as usize][11i32 as usize] as u32)
                                    .wrapping_add(self.pcm.tv_counter)
                                    as i32),
                                0,
                            );
                            self.pcm.ram1[28i32 as usize][2i32 as usize] = addclip20(
                                self.pcm.ram1[28i32 as usize][2i32 as usize],
                                (s1 as u32),
                                (0i32 as u32),
                            );
                            self.pcm.ram1[28i32 as usize][3i32 as usize] = (self.eram_unpack(
                                ((self.pcm.ram2[29i32 as usize][3i32 as usize] as u32)
                                    .wrapping_add(self.pcm.tv_counter)
                                    as i32),
                                0,
                            )
                                as u32);
                        }
                        {
                            let mut s1: i32 = self.eram_unpack(
                                ((self.pcm.ram2[29i32 as usize][7i32 as usize] as u32)
                                    .wrapping_add(self.pcm.tv_counter)
                                    as i32),
                                0,
                            );
                            let mut t1: i32 = (addclip20(
                                (s1 as u32),
                                self.pcm.ram1[28i32 as usize][2i32 as usize],
                                (0i32 as u32),
                            ) as i32);
                            self.pcm.ram1[28i32 as usize][2i32 as usize] = addclip20(
                                (t1 as u32),
                                self.pcm.ram1[28i32 as usize][3i32 as usize],
                                (0i32 as u32),
                            );
                            self.eram_pack(
                                ((self.pcm.ram2[29i32 as usize][1i32 as usize] as u32)
                                    .wrapping_add(self.pcm.tv_counter)
                                    as i32),
                                (self.pcm.ram1[28i32 as usize][4i32 as usize] as i32),
                            );
                            self.eram_pack(
                                ((self.pcm.ram2[28i32 as usize][8i32 as usize] as u32)
                                    .wrapping_add(self.pcm.tv_counter)
                                    as i32),
                                (self.pcm.ram1[28i32 as usize][1i32 as usize] as i32),
                            );
                        }
                        {
                            let mut v1: i32 = (self.pcm.ram2[30i32 as usize][2i32 as usize] as i32);
                            let mut v2: i32 = (self.pcm.ram1[28i32 as usize][5i32 as usize] as i32);
                            let mut m1: i32 = ((multi(v2, ((v1).wrapping_shr(8i32 as u32) as i8)))
                                .wrapping_shr(5i32 as u32));
                            rcadd[0i32 as usize] = m1;
                            rcadd2[0i32 as usize] =
                                ((multi(v2, ((v1 & 255i32) as i8))).wrapping_shr(5i32 as u32));
                            let mut t1: i32 = self.eram_unpack(
                                (((self.pcm.ram2[29i32 as usize][10i32 as usize] as u32)
                                    .wrapping_add(self.pcm.tv_counter))
                                .wrapping_add((1i32 as u32))
                                    as i32),
                                0,
                            );
                            self.eram_pack(
                                ((self.pcm.ram2[28i32 as usize][9i32 as usize] as u32)
                                    .wrapping_add(self.pcm.tv_counter)
                                    as i32),
                                (self.pcm.ram1[29i32 as usize][5i32 as usize] as i32),
                            );
                            self.pcm.ram1[29i32 as usize][5i32 as usize] = (t1 as u32);
                        }
                        {
                            let mut v1: i32 = (self.pcm.ram2[30i32 as usize][3i32 as usize] as i32);
                            let mut v2: i32 = (self.pcm.ram1[28i32 as usize][2i32 as usize] as i32);
                            let mut m1: i32 = ((multi(v2, ((v1).wrapping_shr(8i32 as u32) as i8)))
                                .wrapping_shr(5i32 as u32));
                            rcadd[1i32 as usize] = m1;
                            rcadd2[1i32 as usize] =
                                ((multi(v2, ((v1 & 255i32) as i8))).wrapping_shr(5i32 as u32));
                            self.pcm.ram1[28i32 as usize][1i32 as usize] = (self.eram_unpack(
                                (((self.pcm.ram2[29i32 as usize][11i32 as usize] as u32)
                                    .wrapping_add(self.pcm.tv_counter))
                                .wrapping_add((1i32 as u32))
                                    as i32),
                                0,
                            )
                                as u32);
                        }
                        {
                            let mut v1: i32 = (self.pcm.ram2[31i32 as usize][9i32 as usize] as i32);
                            let mut s1: i32 = self.eram_unpack(
                                ((self.pcm.ram2[29i32 as usize][10i32 as usize] as u32)
                                    .wrapping_add(self.pcm.tv_counter)
                                    as i32),
                                0,
                            );
                            self.eram_pack(
                                ((self.pcm.ram2[29i32 as usize][4i32 as usize] as u32)
                                    .wrapping_add(self.pcm.tv_counter)
                                    as i32),
                                (self.pcm.ram1[29i32 as usize][4i32 as usize] as i32),
                            );
                            let mut m1: i32 = ((multi(s1, ((v1).wrapping_shr(8i32 as u32) as i8)))
                                .wrapping_shr(5i32 as u32));
                            let mut m2: i32 = ((multi(
                                (self.pcm.ram1[29i32 as usize][5i32 as usize] as i32),
                                ((v1).wrapping_shr(8i32 as u32) as i8),
                            ))
                            .wrapping_shr(5i32 as u32));
                            let mut t2: i32 = (addclip20(
                                (s1 as u32),
                                ((((m1).wrapping_shr(1i32 as u32)) ^ 1048575i32) as u32),
                                (1i32 as u32),
                            ) as i32);
                            self.pcm.ram1[29i32 as usize][5i32 as usize] = addclip20(
                                (t2 as u32),
                                (((m2).wrapping_shr(1i32 as u32)) as u32),
                                ((m2 & 1i32) as u32),
                            );
                        }
                        {
                            let mut v1: i32 =
                                (self.pcm.ram2[31i32 as usize][10i32 as usize] as i32);
                            let mut s1: i32 = self.eram_unpack(
                                ((self.pcm.ram2[29i32 as usize][11i32 as usize] as u32)
                                    .wrapping_add(self.pcm.tv_counter)
                                    as i32),
                                0,
                            );
                            self.eram_pack(
                                ((self.pcm.ram2[29i32 as usize][5i32 as usize] as u32)
                                    .wrapping_add(self.pcm.tv_counter)
                                    as i32),
                                (self.pcm.ram1[28i32 as usize][0i32 as usize] as i32),
                            );
                            let mut m1: i32 = ((multi(s1, ((v1).wrapping_shr(8i32 as u32) as i8)))
                                .wrapping_shr(5i32 as u32));
                            let mut m2: i32 = ((multi(
                                (self.pcm.ram1[28i32 as usize][1i32 as usize] as i32),
                                ((v1).wrapping_shr(8i32 as u32) as i8),
                            ))
                            .wrapping_shr(5i32 as u32));
                            let mut t2: i32 = (addclip20(
                                (s1 as u32),
                                ((((m1).wrapping_shr(1i32 as u32)) ^ 1048575i32) as u32),
                                (1i32 as u32),
                            ) as i32);
                            self.pcm.ram1[28i32 as usize][1i32 as usize] = addclip20(
                                (t2 as u32),
                                (((m2).wrapping_shr(1i32 as u32)) as u32),
                                ((m2 & 1i32) as u32),
                            );
                            self.eram_pack(
                                ((self.pcm.ram2[29i32 as usize][9i32 as usize] as u32)
                                    .wrapping_add(self.pcm.tv_counter)
                                    as i32),
                                (self.pcm.ram1[29i32 as usize][1i32 as usize] as i32),
                            );
                        }
                        {
                            let mut v1: i32 = (self.pcm.ram2[31i32 as usize][2i32 as usize] as i32);
                            let mut v2: i32 = (self.pcm.ram1[29i32 as usize][5i32 as usize] as i32);
                            rcadd[2i32 as usize] =
                                ((multi(v2, ((v1).wrapping_shr(8i32 as u32) as i8)))
                                    .wrapping_shr(5i32 as u32));
                            rcadd2[2i32 as usize] =
                                ((multi(v2, ((v1 & 255i32) as i8))).wrapping_shr(5i32 as u32));
                        }
                        {
                            let mut v1: i32 = (self.pcm.ram2[31i32 as usize][3i32 as usize] as i32);
                            let mut v2: i32 = (self.pcm.ram1[29i32 as usize][5i32 as usize] as i32);
                            rcadd[3i32 as usize] =
                                ((multi(v2, ((v1).wrapping_shr(8i32 as u32) as i8)))
                                    .wrapping_shr(5i32 as u32));
                            rcadd2[3i32 as usize] =
                                ((multi(v2, ((v1 & 255i32) as i8))).wrapping_shr(5i32 as u32));
                        }
                        {
                            let mut v1: i32 = (self.pcm.ram2[31i32 as usize][4i32 as usize] as i32);
                            let mut v2: i32 = (self.pcm.ram1[28i32 as usize][1i32 as usize] as i32);
                            rcadd[4i32 as usize] =
                                ((multi(v2, ((v1).wrapping_shr(8i32 as u32) as i8)))
                                    .wrapping_shr(5i32 as u32));
                            rcadd2[4i32 as usize] =
                                ((multi(v2, ((v1 & 255i32) as i8))).wrapping_shr(5i32 as u32));
                        }
                        {
                            let mut v1: i32 = (self.pcm.ram2[31i32 as usize][5i32 as usize] as i32);
                            let mut v2: i32 = (self.pcm.ram1[28i32 as usize][1i32 as usize] as i32);
                            rcadd[5i32 as usize] =
                                ((multi(v2, ((v1).wrapping_shr(8i32 as u32) as i8)))
                                    .wrapping_shr(5i32 as u32));
                            rcadd2[5i32 as usize] =
                                ((multi(v2, ((v1 & 255i32) as i8))).wrapping_shr(5i32 as u32));
                            let mut key: i32 = 1i32;
                            let mut okey: i32 =
                                ((((self.pcm.ram2[31i32 as usize][7i32 as usize] as i32) & 32i32)
                                    != 0i32) as i32);
                            let mut active: i32 = (((key != 0) && (okey != 0)) as i32);
                            let mut kon: i32 = (((key != 0) && !(okey != 0)) as i32);
                            let mut b15: bool = (((self.pcm.ram2[31i32 as usize][8i32 as usize]
                                as i32)
                                & 32768i32)
                                != 0i32);
                            let mut b6: bool =
                                (((self.pcm.ram2[31i32 as usize][7i32 as usize] as i32) & 64i32)
                                    != 0i32);
                            let mut b7: bool =
                                (((self.pcm.ram2[31i32 as usize][7i32 as usize] as i32) & 128i32)
                                    != 0i32);
                            let mut address_end: i32 =
                                (self.pcm.ram1[31i32 as usize][0i32 as usize] as i32);
                            let mut address_loop: i32 =
                                (self.pcm.ram1[31i32 as usize][2i32 as usize] as i32);
                            let mut sub_phase: i32 =
                                ((self.pcm.ram2[31i32 as usize][8i32 as usize] as i32) & 16383i32);
                            let mut step: i32 = (self.pcm.ram2[((self.pcm.ram2[31i32 as usize]
                                [7i32 as usize]
                                as i32)
                                & 31i32)
                                as usize][0i32 as usize]
                                as i32);
                            sub_phase = (sub_phase).wrapping_add(step);
                            let mut sub_phase_of: i32 =
                                (((sub_phase).wrapping_shr(14i32 as u32)) & 7i32);
                            if (self.pcm.nfs != 0) {
                                self.pcm.ram2[31i32 as usize][8i32 as usize] =
                                    ((((self.pcm.ram2[31i32 as usize][8i32 as usize] as i32)
                                        & !16383i32)
                                        | (sub_phase & 16383i32))
                                        as u16);
                            }
                            let mut address_cnt: i32 =
                                (self.pcm.ram1[31i32 as usize][4i32 as usize] as i32);
                            let mut cmp1a: i32 = (if b15 { address_loop } else { address_end });
                            let mut address_cmp: bool =
                                ((cmp1a & 1048575i32) == (address_cnt & 1048575i32));
                            let mut next_address: i32 = address_cnt;
                            let mut next_b15: bool = b15;
                            let mut address_cnt2: i32 = (if ((kon != 0) || (!b6 && address_cmp)) {
                                (if (!b6 && address_cmp) {
                                    address_loop
                                } else {
                                    address_cnt
                                })
                            } else {
                                address_cnt
                            });
                            let mut address_add: i32 =
                                (if (((!address_cmp && b6) && !b15) || (!address_cmp && !b6)) {
                                    1i32
                                } else {
                                    0i32
                                });
                            let mut address_sub: i32 = (if ((!address_cmp && b6) && b15) {
                                1i32
                            } else {
                                0i32
                            });
                            address_cnt = (if b7 {
                                (((address_cnt2)
                                    .wrapping_sub(((address_add).wrapping_sub(address_sub))))
                                    & 1048575i32)
                            } else {
                                (((address_cnt2)
                                    .wrapping_add(((address_add).wrapping_sub(address_sub))))
                                    & 1048575i32)
                            });
                            b15 = (b6 && (((b15 as i32) ^ (address_cmp as i32)) != 0));
                            let mut cmp1b: i32 = (if b15 { address_loop } else { address_end });
                            address_cmp = ((cmp1b & 1048575i32) == (address_cnt & 1048575i32));
                            if (sub_phase_of >= 1i32) {
                                next_address = address_cnt;
                                next_b15 = b15;
                            }
                            if ((active != 0) && (self.pcm.nfs != 0)) {
                                self.pcm.ram1[31i32 as usize][4i32 as usize] =
                                    (next_address as u32);
                            }
                            if (self.pcm.nfs != 0) {
                                self.pcm.ram2[31i32 as usize][8i32 as usize] =
                                    ((((self.pcm.ram2[31i32 as usize][8i32 as usize] as i32)
                                        & !32768i32)
                                        | ((next_b15 as i32).wrapping_shl(15i32 as u32)))
                                        as u16);
                            }
                            let mut t1: i32 = address_loop;
                            let mut t2: i32 = ((self.pcm.ram1[31i32 as usize][4i32 as usize])
                                .wrapping_sub((t1 as u32))
                                as i32);
                            let mut t3: i32 = (address_end).wrapping_sub(t2);
                            let mut t4: i32 = (self.pcm.ram1[31i32 as usize][4i32 as usize] as i32);
                            self.pcm.ram2[29i32 as usize][10i32 as usize] = (t3 as u16);
                            self.pcm.ram2[29i32 as usize][11i32 as usize] = (t4 as u16);
                        }
                    }
                    self.pcm.ram1[31i32 as usize][1i32 as usize] = (0i32 as u32);
                    self.pcm.ram1[31i32 as usize][3i32 as usize] = (0i32 as u32);
                    self.pcm.rcsum[0i32 as usize] = 0i32;
                    self.pcm.rcsum[1i32 as usize] = 0i32;
                    #[cfg(feature = "pcm-simd")]
                    if SIMD {
                        self.render_simd_voices(voice_active_all as u32, rcadd, rcadd2);
                    }
                    if !SIMD {
                        let mut results = [VoiceMix::default(); REG_SLOTS as usize];
                        if BATCHED {
                            let pitch = self.pcm.ram2.map(|row| row[0]);
                            // Partition on the median chosen row. The two workers still
                            // borrow disjoint slices, and results retain chip slot order.
                            let mask = selection.unwrap_or((1 << voice_slots) - 1);
                            let mut upper = mask;
                            for _ in 0..mask.count_ones() / 2 {
                                upper &= upper - 1;
                            }
                            let split = if upper == 0 {
                                0
                            } else {
                                upper.trailing_zeros() as usize
                            };
                            let (ram1_a, ram1_b) = self.pcm.ram1[..voice_slots].split_at_mut(split);
                            let (ram2_a, ram2_b) = self.pcm.ram2[..voice_slots].split_at_mut(split);
                            let (out_a, out_b) = results[..voice_slots].split_at_mut(split);
                            let batch = VoiceInputs {
                                waves: self.waves,
                                pitch: &pitch,
                                nfs: self.pcm.nfs != 0,
                                tv_counter: self.pcm.tv_counter,
                            };
                            workers(
                                PcmVoiceBatch {
                                    batch,
                                    keys: voice_active_all as u32,
                                    selected: mask ^ upper,
                                    ram1: ram1_a,
                                    ram2: ram2_a,
                                    out: out_a,
                                },
                                PcmVoiceBatch {
                                    batch,
                                    keys: (voice_active_all as u32) >> split,
                                    selected: upper >> split,
                                    ram1: ram1_b,
                                    ram2: ram2_b,
                                    out: out_b,
                                },
                            );
                        }
                        let mut slot: i32 = 0i32;
                        'loop8: while (slot < REG_SLOTS) {
                            let index = slot as usize;
                            let (sampl, sampr, rc0, rc1, irq) = if BATCHED {
                                results[index]
                            } else if index >= voice_slots {
                                VoiceMix::default()
                            } else {
                                let step =
                                    self.pcm.ram2[(self.pcm.ram2[index][7] & 31) as usize][0];
                                render_voice(
                                    &mut self.pcm.ram1[index],
                                    &mut self.pcm.ram2[index],
                                    self.waves,
                                    self.pcm.nfs != 0,
                                    self.pcm.tv_counter,
                                    voice_active_all & (1 << index) != 0,
                                    i32::from(step),
                                )
                            };
                            {
                                if irq && self.pcm.irq_assert == 0 {
                                    if self.pcm.nfs != 0 {
                                        self.pcm.ram2[index][8] |= 0x4000;
                                    }
                                    self.pcm.irq_assert = 1;
                                    self.pcm.irq_channel = slot as u32;
                                    self.MCU_GA_SetGAInt(5, 1);
                                }
                                let mut next_slot: i32 =
                                    (if (slot == (REG_SLOTS).wrapping_sub(1i32)) {
                                        31i32
                                    } else {
                                        ((slot).wrapping_add(1i32))
                                    });
                                'switch18: {
                                    match next_slot {
                                        v if v == (17i32 as i32) => {
                                            self.pcm.ram1[31i32 as usize][1i32 as usize] =
                                                addclip20(
                                                    self.pcm.ram1[31i32 as usize][1i32 as usize],
                                                    ((rcadd[0i32 as usize])
                                                        .wrapping_shr(1i32 as u32)
                                                        as u32),
                                                    ((rcadd[0i32 as usize] & 1i32) as u32),
                                                );
                                            self.pcm.rcsum[1i32 as usize] = (addclip20(
                                                (self.pcm.rcsum[1i32 as usize] as u32),
                                                ((rcadd2[0i32 as usize]).wrapping_shr(1i32 as u32)
                                                    as u32),
                                                ((rcadd2[0i32 as usize] & 1i32) as u32),
                                            )
                                                as i32);
                                            break 'switch18;
                                        }
                                        v if v == (18i32 as i32) => {
                                            self.pcm.ram1[31i32 as usize][3i32 as usize] =
                                                addclip20(
                                                    self.pcm.ram1[31i32 as usize][3i32 as usize],
                                                    ((rcadd[1i32 as usize])
                                                        .wrapping_shr(1i32 as u32)
                                                        as u32),
                                                    ((rcadd[1i32 as usize] & 1i32) as u32),
                                                );
                                            self.pcm.rcsum[1i32 as usize] = (addclip20(
                                                (self.pcm.rcsum[1i32 as usize] as u32),
                                                ((rcadd2[1i32 as usize]).wrapping_shr(1i32 as u32)
                                                    as u32),
                                                ((rcadd2[1i32 as usize] & 1i32) as u32),
                                            )
                                                as i32);
                                            break 'switch18;
                                        }
                                        v if v == (21i32 as i32) => {
                                            self.pcm.ram1[31i32 as usize][1i32 as usize] =
                                                addclip20(
                                                    self.pcm.ram1[31i32 as usize][1i32 as usize],
                                                    ((rcadd[2i32 as usize])
                                                        .wrapping_shr(1i32 as u32)
                                                        as u32),
                                                    ((rcadd[2i32 as usize] & 1i32) as u32),
                                                );
                                            self.pcm.rcsum[0i32 as usize] = (addclip20(
                                                (self.pcm.rcsum[0i32 as usize] as u32),
                                                ((rcadd2[2i32 as usize]).wrapping_shr(1i32 as u32)
                                                    as u32),
                                                ((rcadd2[2i32 as usize] & 1i32) as u32),
                                            )
                                                as i32);
                                            break 'switch18;
                                        }
                                        v if v == (22i32 as i32) => {
                                            self.pcm.ram1[31i32 as usize][3i32 as usize] =
                                                addclip20(
                                                    self.pcm.ram1[31i32 as usize][3i32 as usize],
                                                    ((rcadd[3i32 as usize])
                                                        .wrapping_shr(1i32 as u32)
                                                        as u32),
                                                    ((rcadd[3i32 as usize] & 1i32) as u32),
                                                );
                                            self.pcm.rcsum[1i32 as usize] = (addclip20(
                                                (self.pcm.rcsum[1i32 as usize] as u32),
                                                ((rcadd2[3i32 as usize]).wrapping_shr(1i32 as u32)
                                                    as u32),
                                                ((rcadd2[3i32 as usize] & 1i32) as u32),
                                            )
                                                as i32);
                                            break 'switch18;
                                        }
                                        v if v == (23i32 as i32) => {
                                            self.pcm.ram1[31i32 as usize][1i32 as usize] =
                                                addclip20(
                                                    self.pcm.ram1[31i32 as usize][1i32 as usize],
                                                    ((rcadd[4i32 as usize])
                                                        .wrapping_shr(1i32 as u32)
                                                        as u32),
                                                    ((rcadd[4i32 as usize] & 1i32) as u32),
                                                );
                                            self.pcm.rcsum[0i32 as usize] = (addclip20(
                                                (self.pcm.rcsum[0i32 as usize] as u32),
                                                ((rcadd2[4i32 as usize]).wrapping_shr(1i32 as u32)
                                                    as u32),
                                                ((rcadd2[4i32 as usize] & 1i32) as u32),
                                            )
                                                as i32);
                                            break 'switch18;
                                        }
                                        v if v == (31i32 as i32) => {
                                            self.pcm.ram1[31i32 as usize][3i32 as usize] =
                                                addclip20(
                                                    self.pcm.ram1[31i32 as usize][3i32 as usize],
                                                    ((rcadd[5i32 as usize])
                                                        .wrapping_shr(1i32 as u32)
                                                        as u32),
                                                    ((rcadd[5i32 as usize] & 1i32) as u32),
                                                );
                                            self.pcm.rcsum[1i32 as usize] = (addclip20(
                                                (self.pcm.rcsum[1i32 as usize] as u32),
                                                ((rcadd2[5i32 as usize]).wrapping_shr(1i32 as u32)
                                                    as u32),
                                                ((rcadd2[5i32 as usize] & 1i32) as u32),
                                            )
                                                as i32);
                                            break 'switch18;
                                        }
                                        _ => {
                                            break 'switch18;
                                        }
                                    }
                                }
                                self.pcm.rcsum[0i32 as usize] = (addclip20(
                                    (self.pcm.rcsum[0i32 as usize] as u32),
                                    ((rc0).wrapping_shr(1i32 as u32) as u32),
                                    ((rc0 & 1i32) as u32),
                                )
                                    as i32);
                                self.pcm.rcsum[1i32 as usize] = (addclip20(
                                    (self.pcm.rcsum[1i32 as usize] as u32),
                                    ((rc1).wrapping_shr(1i32 as u32) as u32),
                                    ((rc1 & 1i32) as u32),
                                )
                                    as i32);
                                let mut suml: i32 = (addclip20(
                                    self.pcm.ram1[31i32 as usize][1i32 as usize],
                                    (((sampl).wrapping_shr(1i32 as u32)) as u32),
                                    (((sampl) & 1i32) as u32),
                                ) as i32);
                                let mut sumr: i32 = (addclip20(
                                    self.pcm.ram1[31i32 as usize][3i32 as usize],
                                    (((sampr).wrapping_shr(1i32 as u32)) as u32),
                                    (((sampr) & 1i32) as u32),
                                ) as i32);
                                if (slot != (REG_SLOTS).wrapping_sub(1i32)) {
                                    self.pcm.ram1[31i32 as usize][1i32 as usize] = (suml as u32);
                                    self.pcm.ram1[31i32 as usize][3i32 as usize] = (sumr as u32);
                                } else {
                                    self.pcm.accum_l = suml;
                                    self.pcm.accum_r = sumr;
                                }
                            }
                            {
                                slot = slot.wrapping_add(1);
                                slot
                            };
                        }
                    }
                    if (self.pcm.nfs != 0) {
                        self.pcm.ram2[31i32 as usize][7i32 as usize] =
                            (((self.pcm.ram2[31i32 as usize][7i32 as usize] as i32) | 32i32)
                                as u16);
                    }
                    self.pcm.nfs = (1i32 as u32);
                    {
                        sample_i = sample_i.wrapping_add(1);
                        sample_i
                    };
                }
            }
            ();
            self.pcm.cycles = (self.pcm.cycles)
                .wrapping_add((samples_this_block as u64).wrapping_mul((CYCLES_PER_SAMPLE as u64)));
        }
    }
}

// Render one voice without modifying any other slot or the global mixer.
// IRQ candidates are committed by the mixer in slot order.
#[inline(always)]
fn render_voice(
    ram1: &mut [u32; 8],
    ram2: &mut [u16; 16],
    waves: &[u8],
    nfs: bool,
    tv_counter: u32,
    keyed: bool,
    step: i32,
) -> (i32, i32, i32, i32, bool) {
    let mut okey: i32 = ((((ram2[7i32 as usize] as i32) & 32i32) != 0i32) as i32);
    let mut key: i32 = keyed as i32;
    let mut active: i32 = (okey & key);
    let mut kon: i32 = (key & (!(okey != 0) as i32));
    let mut b15: bool = (((ram2[8i32 as usize] as i32) & 32768i32) != 0i32);
    let mut b6: bool = (((ram2[7i32 as usize] as i32) & 64i32) != 0i32);
    let mut b7: bool = (((ram2[7i32 as usize] as i32) & 128i32) != 0i32);
    let mut hiaddr: i32 = (((ram2[7i32 as usize] as i32).wrapping_shr(8i32 as u32)) & 15i32);
    let mut old_nib: i32 = (((ram2[7i32 as usize] as i32).wrapping_shr(12i32 as u32)) & 15i32);
    let mut address_end: i32 = (ram1[0i32 as usize] as i32);
    let mut address_loop: i32 = (ram1[2i32 as usize] as i32);
    let mut address: i32 = (ram1[4i32 as usize] as i32);
    let mut cmp1: i32 = (if b15 { address_loop } else { address_end });
    let mut nibble_cmp1: bool = ((cmp1 & 1048560i32) == (address & 1048560i32));
    let mut irq_flag: i32 = 0;
    if (kon != 0) {
        irq_flag = (((((cmp1).wrapping_add(address_loop)) & 1048576i32) != 0i32) as i32);
    } else {
        irq_flag = (((((address).wrapping_add(((-address_loop) & 1048575i32))) & 1048576i32)
            != 0i32) as i32);
    }
    irq_flag = (irq_flag ^ (b7 as i32));
    let mut nibble_address: i32 = (if (!b6 && nibble_cmp1) {
        address_loop
    } else {
        address
    });
    let mut address_b4: i32 = (((nibble_address & 16i32) != 0i32) as i32);
    let mut wave_address: i32 = (((nibble_address).wrapping_shr(5i32 as u32)) & 1048575i32);
    let mut xor2: i32 = (address_b4 ^ (b7 as i32));
    let mut check1: i32 = (xor2 & active);
    let mut xor1: i32 = ((b15 as i32) ^ (!nibble_cmp1 as i32));
    let mut nibble_add: i32 = ((if b6 {
        ((check1 != 0) && (xor1 != 0))
    } else {
        (!nibble_cmp1 && (check1 != 0))
    }) as i32);
    let mut nibble_subtract: i32 =
        ((((b6 && !(xor1 != 0)) && (active != 0)) && !(xor2 != 0)) as i32);
    wave_address = (if b7 {
        (((wave_address).wrapping_sub(((nibble_add).wrapping_sub(nibble_subtract)))) & 1048575i32)
    } else {
        (((wave_address).wrapping_add(((nibble_add).wrapping_sub(nibble_subtract)))) & 1048575i32)
    });
    let mut newnibble: i32 = (crate::read_wave(
        waves,
        ((((hiaddr).wrapping_shl(20i32 as u32)) | wave_address) as u32),
    ) as i32);
    let mut newnibble_sel: i32 = (address_b4 ^ (((b6 || !nibble_cmp1) && (okey != 0)) as i32));
    newnibble = (if (newnibble_sel != 0) {
        (((newnibble).wrapping_shr(4i32 as u32)) & 15i32)
    } else {
        (newnibble & 15i32)
    });
    let mut sub_phase: i32 = ((ram2[8i32 as usize] as i32) & 16383i32);
    let mut interp_ratio: i32 = (((sub_phase).wrapping_shr(7i32 as u32)) & 127i32);
    sub_phase = (sub_phase).wrapping_add(step);
    let mut sub_phase_of: i32 = (((sub_phase).wrapping_shr(14i32 as u32)) & 7i32);
    if (nfs) {
        ram2[8i32 as usize] =
            ((((ram2[8i32 as usize] as i32) & !16383i32) | (sub_phase & 16383i32)) as u16);
    }
    let mut address_cnt: i32 = address;
    let mut samp0: i32 = ((crate::read_wave(
        waves,
        ((((hiaddr).wrapping_shl(20i32 as u32)) | address_cnt) as u32),
    ) as i8) as i32);
    let mut nibble_cmp2: bool = ((address & 1048560i32) == (address_cnt & 1048560i32));
    let mut address_cmp: bool = (((if b15 { address_loop } else { address_end }) & 1048575i32)
        == (address_cnt & 1048575i32));
    let mut next_address: i32 = address_cnt;
    let mut usenew: bool = !nibble_cmp2;
    let mut next_b15: bool = b15;
    let mut address_cnt2: i32 = (if ((kon != 0) || (!b6 && address_cmp)) {
        (if (!b6 && address_cmp) {
            address_loop
        } else {
            address_cnt
        })
    } else {
        address_cnt
    });
    let mut address_add: i32 = (if (((!address_cmp && b6) && !b15) || (!address_cmp && !b6)) {
        1i32
    } else {
        0i32
    });
    let mut address_sub: i32 = (if ((!address_cmp && b6) && b15) {
        1i32
    } else {
        0i32
    });
    address_cnt = (if b7 {
        (((address_cnt2).wrapping_sub(((address_add).wrapping_sub(address_sub)))) & 1048575i32)
    } else {
        (((address_cnt2).wrapping_add(((address_add).wrapping_sub(address_sub)))) & 1048575i32)
    });
    b15 = (b6 && (((b15 as i32) ^ (address_cmp as i32)) != 0));
    let mut samp1: i32 = ((crate::read_wave(
        waves,
        ((((hiaddr).wrapping_shl(20i32 as u32)) | address_cnt) as u32),
    ) as i8) as i32);
    let mut nibble_cmp3: bool = ((address & 1048560i32) == (address_cnt & 1048560i32));
    address_cmp = (((if b15 { address_loop } else { address_end }) & 1048575i32)
        == (address_cnt & 1048575i32));
    if (sub_phase_of >= 1i32) {
        next_address = address_cnt;
        usenew = !nibble_cmp3;
        next_b15 = b15;
    }
    address_cnt2 = (if ((kon != 0) || (!b6 && address_cmp)) {
        (if (!b6 && address_cmp) {
            address_loop
        } else {
            address_cnt
        })
    } else {
        address_cnt
    });
    address_add = (if (((!address_cmp && b6) && !b15) || (!address_cmp && !b6)) {
        1i32
    } else {
        0i32
    });
    address_sub = (if ((!address_cmp && b6) && b15) {
        1i32
    } else {
        0i32
    });
    address_cnt = (if b7 {
        (((address_cnt2).wrapping_sub(((address_add).wrapping_sub(address_sub)))) & 1048575i32)
    } else {
        (((address_cnt2).wrapping_add(((address_add).wrapping_sub(address_sub)))) & 1048575i32)
    });
    b15 = (b6 && (((b15 as i32) ^ (address_cmp as i32)) != 0));
    let mut samp2: i32 = ((crate::read_wave(
        waves,
        ((((hiaddr).wrapping_shl(20i32 as u32)) | address_cnt) as u32),
    ) as i8) as i32);
    let mut nibble_cmp4: bool = ((address & 1048560i32) == (address_cnt & 1048560i32));
    address_cmp = (((if b15 { address_loop } else { address_end }) & 1048575i32)
        == (address_cnt & 1048575i32));
    if (sub_phase_of >= 2i32) {
        next_address = address_cnt;
        usenew = !nibble_cmp4;
        next_b15 = b15;
    }
    address_cnt2 = (if ((kon != 0) || (!b6 && address_cmp)) {
        (if (!b6 && address_cmp) {
            address_loop
        } else {
            address_cnt
        })
    } else {
        address_cnt
    });
    address_add = (if (((!address_cmp && b6) && !b15) || (!address_cmp && !b6)) {
        1i32
    } else {
        0i32
    });
    address_sub = (if ((!address_cmp && b6) && b15) {
        1i32
    } else {
        0i32
    });
    address_cnt = (if b7 {
        (((address_cnt2).wrapping_sub(((address_add).wrapping_sub(address_sub)))) & 1048575i32)
    } else {
        (((address_cnt2).wrapping_add(((address_add).wrapping_sub(address_sub)))) & 1048575i32)
    });
    let mut samp3: i32 = ((crate::read_wave(
        waves,
        ((((hiaddr).wrapping_shl(20i32 as u32)) | address_cnt) as u32),
    ) as i8) as i32);
    let mut nibble_cmp5: bool = ((address & 1048560i32) == (address_cnt & 1048560i32));
    address_cmp = (((if b15 { address_loop } else { address_end }) & 1048575i32)
        == (address_cnt & 1048575i32));
    if (sub_phase_of >= 3i32) {
        next_address = address_cnt;
        usenew = !nibble_cmp5;
        next_b15 = b15;
    }
    address_cnt2 = (if ((kon != 0) || (!b6 && address_cmp)) {
        (if (!b6 && address_cmp) {
            address_loop
        } else {
            address_cnt
        })
    } else {
        address_cnt
    });
    address_add = (if (((!address_cmp && b6) && !b15) || (!address_cmp && !b6)) {
        1i32
    } else {
        0i32
    });
    address_sub = (if ((!address_cmp && b6) && b15) {
        1i32
    } else {
        0i32
    });
    address_cnt = (if b7 {
        (((address_cnt2).wrapping_sub(((address_add).wrapping_sub(address_sub)))) & 1048575i32)
    } else {
        (((address_cnt2).wrapping_add(((address_add).wrapping_sub(address_sub)))) & 1048575i32)
    });
    let mut nibble_cmp6: bool = ((address & 1048560i32) == (address_cnt & 1048560i32));
    if (sub_phase_of >= 4i32) {
        next_address = address_cnt;
        usenew = !nibble_cmp6;
    }
    if ((active != 0) && (nfs)) {
        ram1[4i32 as usize] = (next_address as u32);
    }
    if (nfs) {
        ram2[8i32 as usize] = ((((ram2[8i32 as usize] as i32) & !32768i32)
            | ((next_b15 as i32).wrapping_shl(15i32 as u32)))
            as u16);
    }
    let mut reference: i32 = (ram1[5i32 as usize] as i32);
    let mut preshift: i32 = ((samp0).wrapping_shl(10i32 as u32));
    let mut select_nibble: i32 = (if nibble_cmp2 { old_nib } else { newnibble });
    let mut shift: i32 = (((10i32).wrapping_sub(select_nibble)) & 15i32);
    let mut shifted: i32 = ((preshift).wrapping_shl(1i32 as u32)).wrapping_shr(shift as u32);
    if (sub_phase_of >= 1i32) {
        reference = (addclip20(
            (reference as u32),
            (((shifted).wrapping_shr(1i32 as u32)) as u32),
            ((shifted & 1i32) as u32),
        ) as i32);
    }
    preshift = ((samp1).wrapping_shl(10i32 as u32));
    select_nibble = (if nibble_cmp3 { old_nib } else { newnibble });
    shift = (((10i32).wrapping_sub(select_nibble)) & 15i32);
    shifted = ((preshift).wrapping_shl(1i32 as u32)).wrapping_shr(shift as u32);
    if (sub_phase_of >= 2i32) {
        reference = (addclip20(
            (reference as u32),
            (((shifted).wrapping_shr(1i32 as u32)) as u32),
            ((shifted & 1i32) as u32),
        ) as i32);
    }
    preshift = ((samp2).wrapping_shl(10i32 as u32));
    select_nibble = (if nibble_cmp4 { old_nib } else { newnibble });
    shift = (((10i32).wrapping_sub(select_nibble)) & 15i32);
    shifted = ((preshift).wrapping_shl(1i32 as u32)).wrapping_shr(shift as u32);
    if (sub_phase_of >= 3i32) {
        reference = (addclip20(
            (reference as u32),
            (((shifted).wrapping_shr(1i32 as u32)) as u32),
            ((shifted & 1i32) as u32),
        ) as i32);
    }
    preshift = ((samp3).wrapping_shl(10i32 as u32));
    select_nibble = (if nibble_cmp5 { old_nib } else { newnibble });
    shift = (((10i32).wrapping_sub(select_nibble)) & 15i32);
    shifted = ((preshift).wrapping_shl(1i32 as u32)).wrapping_shr(shift as u32);
    if (sub_phase_of >= 4i32) {
        reference = (addclip20(
            (reference as u32),
            (((shifted).wrapping_shr(1i32 as u32)) as u32),
            ((shifted & 1i32) as u32),
        ) as i32);
    }
    let mut test: i32 = (ram1[5i32 as usize] as i32);
    let mut step0: i32 = ((multi(
        (interp_lut[0i32 as usize][interp_ratio as usize]).wrapping_shl(6i32 as u32),
        (samp0 as i8),
    ))
    .wrapping_shr(8i32 as u32));
    select_nibble = (if nibble_cmp2 { old_nib } else { newnibble });
    shift = (((10i32).wrapping_sub(select_nibble)) & 15i32);
    step0 = ((step0).wrapping_shl(1i32 as u32)).wrapping_shr(shift as u32);
    test = (addclip20(
        (test as u32),
        ((step0).wrapping_shr(1i32 as u32) as u32),
        ((step0 & 1i32) as u32),
    ) as i32);
    let mut step1: i32 = ((multi(
        (interp_lut[1i32 as usize][interp_ratio as usize]).wrapping_shl(6i32 as u32),
        (samp1 as i8),
    ))
    .wrapping_shr(8i32 as u32));
    select_nibble = (if nibble_cmp3 { old_nib } else { newnibble });
    shift = (((10i32).wrapping_sub(select_nibble)) & 15i32);
    step1 = ((step1).wrapping_shl(1i32 as u32)).wrapping_shr(shift as u32);
    test = (addclip20(
        (test as u32),
        ((step1).wrapping_shr(1i32 as u32) as u32),
        ((step1 & 1i32) as u32),
    ) as i32);
    let mut step2: i32 = ((multi(
        (interp_lut[2i32 as usize][interp_ratio as usize]).wrapping_shl(6i32 as u32),
        (samp2 as i8),
    ))
    .wrapping_shr(8i32 as u32));
    select_nibble = (if nibble_cmp4 { old_nib } else { newnibble });
    shift = (((10i32).wrapping_sub(select_nibble)) & 15i32);
    step2 = ((step2).wrapping_shl(1i32 as u32)).wrapping_shr(shift as u32);
    let mut reg1: i32 = (ram1[1i32 as usize] as i32);
    let mut reg3: i32 = (ram1[3i32 as usize] as i32);
    let mut reg2_6: i32 = (((ram2[6i32 as usize] as i32).wrapping_shr(8i32 as u32)) & 127i32);
    test = (addclip20(
        (test as u32),
        ((step2).wrapping_shr(1i32 as u32) as u32),
        ((step2 & 1i32) as u32),
    ) as i32);
    let mut filter: i32 = (ram2[11i32 as usize] as i32);
    {
        let mut mult1: i32 =
            (reg1).wrapping_mul(((((filter).wrapping_shr(8i32 as u32)) as i8) as i32));
        let mut mult2: i32 =
            (reg1).wrapping_mul((((((filter).wrapping_shr(1i32 as u32)) & 127i32) as i8) as i32));
        let mut mult3: i32 = (reg1).wrapping_mul(((reg2_6 as i8) as i32));
        let mut v2: i32 = ((reg3).wrapping_add(((mult1).wrapping_shr(6i32 as u32))))
            .wrapping_add((((mult1).wrapping_shr(5i32 as u32)) & 1i32));
        let mut v1: i32 = ((v2).wrapping_add(((mult2).wrapping_shr(13i32 as u32))))
            .wrapping_add((((mult2).wrapping_shr(12i32 as u32)) & 1i32));
        let mut subvar: i32 = ((v1).wrapping_add(((mult3).wrapping_shr(6i32 as u32))))
            .wrapping_add((((mult3).wrapping_shr(5i32 as u32)) & 1i32));
        ram1[3i32 as usize] = saturate20(v1) as u32;
        let mut tests: i32 = ((test).wrapping_shl(12i32 as u32)).wrapping_shr(12i32 as u32);
        let mut v3: i32 = (tests).wrapping_sub(subvar);
        let mut mult4: i32 =
            (v3).wrapping_mul(((((filter).wrapping_shr(8i32 as u32)) as i8) as i32));
        let mut mult5: i32 =
            (v3).wrapping_mul((((((filter).wrapping_shr(1i32 as u32)) & 127i32) as i8) as i32));
        let mut v4: i32 = ((reg1).wrapping_add(((mult4).wrapping_shr(6i32 as u32))))
            .wrapping_add((((mult4).wrapping_shr(5i32 as u32)) & 1i32));
        let mut v5: i32 = ((v4).wrapping_add(((mult5).wrapping_shr(13i32 as u32))))
            .wrapping_add((((mult5).wrapping_shr(12i32 as u32)) & 1i32));
        ram1[1i32 as usize] = saturate20(v5) as u32;
        ram1[5i32 as usize] = (reference as u32);
        let irq = ((((active != 0) && (((ram2[6i32 as usize] as i32) & 1i32) != 0))
            && !(((ram2[8i32 as usize] as i32) & 16384i32) != 0))
            && (irq_flag != 0));
        let mut volmul1: i32 = 0i32;
        let mut volmul2: i32 = 0i32;
        {
            let result = calc_tv(
                tv_counter,
                0i32,
                (ram2[3i32 as usize] as i32),
                ram2[9i32 as usize],
                active,
            );
            ram2[9i32 as usize] = result.level;
            volmul1 = result.volume;
        };
        {
            let result = calc_tv(
                tv_counter,
                1i32,
                (ram2[4i32 as usize] as i32),
                ram2[10i32 as usize],
                active,
            );
            ram2[10i32 as usize] = result.level;
            volmul2 = result.volume;
        };
        {
            let result = calc_tv(
                tv_counter,
                2i32,
                (ram2[5i32 as usize] as i32),
                ram2[11i32 as usize],
                active,
            );
            ram2[11i32 as usize] = result.level;
        };
        let mut sample: i32 = ((if (((ram2[6i32 as usize] as i32) & 2i32) == 0i32) {
            ram1[3i32 as usize]
        } else {
            (v3 as u32)
        }) as i32);
        let mut multiv1: i32 = multi(sample, (((volmul1).wrapping_shr(8i32 as u32)) as i8));
        let mut multiv2: i32 = multi(
            sample,
            ((((volmul1).wrapping_shr(1i32 as u32)) & 127i32) as i8),
        );
        let mut sample2: i32 = (addclip20(
            ((multiv1).wrapping_shr(6i32 as u32) as u32),
            ((multiv2).wrapping_shr(13i32 as u32) as u32),
            (((((multiv2).wrapping_shr(12i32 as u32)) | ((multiv1).wrapping_shr(5i32 as u32)))
                & 1i32) as u32),
        ) as i32);
        let mut multiv3: i32 = multi(sample2, (((volmul2).wrapping_shr(8i32 as u32)) as i8));
        let mut multiv4: i32 = multi(
            sample2,
            ((((volmul2).wrapping_shr(1i32 as u32)) & 127i32) as i8),
        );
        let mut sample3: i32 = (addclip20(
            ((multiv3).wrapping_shr(6i32 as u32) as u32),
            ((multiv4).wrapping_shr(13i32 as u32) as u32),
            (((((multiv4).wrapping_shr(12i32 as u32)) | ((multiv3).wrapping_shr(5i32 as u32)))
                & 1i32) as u32),
        ) as i32);
        let mut pan: i32 = (if (active != 0) {
            (ram2[1i32 as usize] as i32)
        } else {
            0i32
        });
        let mut rc: i32 = (if (active != 0) {
            (ram2[2i32 as usize] as i32)
        } else {
            0i32
        });
        let (sampl, sampr) = stereo_mul_shift5(sample3, pan as u16);
        let (rc0, rc1) = stereo_mul_shift5(sample3, rc as u16);
        if ((key != 0) && (nfs)) {
            ram2[7i32 as usize] = (((ram2[7i32 as usize] as i32) & !61472i32) as u16);
            ram2[7i32 as usize] = (((ram2[7i32 as usize] as i32)
                | (if (usenew || (kon != 0)) {
                    newnibble
                } else {
                    old_nib
                })
                .wrapping_shl(12i32 as u32)) as u16);
            ram2[7i32 as usize] =
                (((ram2[7i32 as usize] as i32) | (key).wrapping_shl(5i32 as u32)) as u16);
        }
        if !(active != 0) {
            if (nfs) {
                ram1[1i32 as usize] = (0i32 as u32);
                ram1[3i32 as usize] = (0i32 as u32);
                ram1[5i32 as usize] = (0i32 as u32);
            }
            ram2[8i32 as usize] = (0i32 as u16);
            ram2[9i32 as usize] = (0i32 as u16);
            ram2[10i32 as usize] = (0i32 as u16);
        }
        (sampl, sampr, rc0, rc1, irq)
    }
}

type VoiceMix = (i32, i32, i32, i32, bool);

#[derive(Clone, Copy)]
struct VoiceInputs<'a> {
    waves: &'a [u8],
    pitch: &'a [u16; 32],
    nfs: bool,
    tv_counter: u32,
}

/// A disjoint group of PCM slots for one chip step.
pub struct PcmVoiceBatch<'a> {
    batch: VoiceInputs<'a>,
    keys: u32,
    selected: u32,
    ram1: &'a mut [[u32; 8]],
    ram2: &'a mut [[u16; 16]],
    out: &'a mut [VoiceMix],
}

impl PcmVoiceBatch<'_> {
    pub fn render(self) {
        let mut selected = self.selected;
        while selected != 0 {
            let slot = selected.trailing_zeros() as usize;
            selected &= selected - 1;
            let ram1 = &mut self.ram1[slot];
            let ram2 = &mut self.ram2[slot];
            self.out[slot] = render_voice(
                ram1,
                ram2,
                self.batch.waves,
                self.batch.nfs,
                self.batch.tv_counter,
                self.keys & (1 << slot) != 0,
                self.batch.pitch[(ram2[7] & 31) as usize].into(),
            );
        }
    }
}
