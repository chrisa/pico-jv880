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
    #[cfg(feature = "pcm-window")]
    windows: [crate::wave_window::WaveWindow; 28],
    results: [VoiceMix; 28],
    rendered: u32,
    pitch: [u16; 32],
    routes: [[i32; 2]; 28],
    started: [u32; 28],
    stolen: u32,
    selected: u32,
}

#[cfg(feature = "pcm-batched")]
impl LiveVoices {
    pub const EMPTY: Self = Self {
        #[cfg(feature = "pcm-window")]
        windows: [crate::wave_window::WaveWindow::EMPTY; 28],
        results: [(0, 0, 0, 0, false); 28],
        rendered: 0,
        pitch: [0; 32],
        routes: [[0; 2]; 28],
        started: [0; 28],
        stolen: 0,
        selected: 0,
    };

    #[inline]
    fn prepare_results(&mut self, mask: u32) {
        // Workers overwrite every selected row before the ordered mix.
        // Only rows leaving the last *rendered* mask can have stale sends,
        // samples or IRQs. Selection alone need not advance the chip.
        let mut stale = self.rendered & !mask;
        while stale != 0 {
            self.results[stale.trailing_zeros() as usize] = VoiceMix::default();
            stale &= stale - 1;
        }
        self.rendered = mask;
    }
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
                                        let slot = self.pcm.select_channel as usize;
                                        let value = self.pcm.write_latch as u16;
                                        self.pcm.ram2[slot][ix as usize] = value;
                                        // Pitch, pan and sends commit on the low byte.
                                        #[cfg(feature = "pcm-batched")]
                                        if ix == 0 {
                                            self.live.pitch[slot] = value;
                                        } else if slot < 28 && (1..=2).contains(&ix) {
                                            self.live.routes[slot][ix as usize - 1] =
                                                expand_pair(value);
                                        }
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
    pub fn eram_unpack(&mut self, addr: i32, kind: i32) -> i32 {
        eram_unpack(&mut self.pcm.eram, addr, kind)
    }
    #[inline]
    pub fn eram_pack(&mut self, addr: i32, val: i32) {
        eram_pack(&mut self.pcm.eram, addr, val)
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
        #[cfg(feature = "pcm-profile")]
        crate::pcm_trace_stage(0, 1);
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
                    let (mut rcadd, mut rcadd2) = ([0; 6], [0; 6]);
                    if !BATCHED || SIMD {
                        (rcadd, rcadd2) = PcmEffects::new(&mut self.pcm).render();
                    }
                    #[cfg(feature = "pcm-simd")]
                    if SIMD {
                        self.render_simd_voices(voice_active_all as u32, rcadd, rcadd2);
                    }
                    if !SIMD {
                        #[cfg(not(feature = "pcm-batched"))]
                        let mut results = [VoiceMix::default(); REG_SLOTS as usize];
                        if BATCHED {
                            // Core 0 runs effects as well as its voices. Give core 1
                            // one extra voice from each half to balance that work.
                            // Rows remain disjoint and reduction retains slot order.
                            let mask = selection.unwrap_or((1 << voice_slots) - 1);
                            #[cfg(feature = "pcm-batched")]
                            self.live.prepare_results(mask);
                            // Only the live bus commits every pitch through PCM_Write.
                            // Other callers can edit RAM2 directly between steps.
                            let snapshot;
                            #[cfg(feature = "pcm-batched")]
                            let cached = selection.map(|_| &self.live.pitch);
                            #[cfg(not(feature = "pcm-batched"))]
                            let cached: Option<&[u16; 32]> = None;
                            let pitch = if let Some(pitch) = cached {
                                pitch
                            } else {
                                snapshot = self.pcm.ram2.map(|row| row[0]);
                                &snapshot
                            };
                            #[cfg(feature = "pcm-batched")]
                            let results = &mut self.live.results;
                            let mut upper = mask;
                            let reserve = option_env!("JV_PCM_CORE0_RESERVE")
                                .map(|value| value.parse::<u32>().unwrap())
                                .unwrap_or(1);
                            for _ in 0..(mask.count_ones() / 2).saturating_sub(reserve) {
                                upper &= upper - 1;
                            }
                            let split = if upper == 0 {
                                0
                            } else {
                                upper.trailing_zeros() as usize
                            };
                            let (voices1, effects1) = self.pcm.ram1.split_at_mut(28);
                            let (voices2, effects2) = self.pcm.ram2.split_at_mut(28);
                            let (ram1_a, ram1_b) = voices1[..voice_slots].split_at_mut(split);
                            let (ram2_a, ram2_b) = voices2[..voice_slots].split_at_mut(split);
                            let (out_a, out_b) = results[..voice_slots].split_at_mut(split);
                            #[cfg(feature = "pcm-window")]
                            let (windows_a, windows_b) =
                                self.live.windows[..voice_slots].split_at_mut(split);
                            // Only the live bus guarantees all changes go through PCM_Write.
                            #[cfg(feature = "pcm-batched")]
                            let routes = selection.map(|_| &self.live.routes);
                            #[cfg(not(feature = "pcm-batched"))]
                            let routes: Option<&[[i32; 2]; 28]> = None;
                            let batch = VoiceInputs {
                                waves: self.waves,
                                pitch,
                                nfs: self.pcm.nfs != 0,
                                tv_counter: self.pcm.tv_counter,
                            };
                            let mut effects = PcmEffects {
                                ram1: effects1,
                                step: pitch[(effects2[3][7] & 31) as usize],
                                ram2: effects2,
                                eram: &mut self.pcm.eram,
                                rcsum: &mut self.pcm.rcsum,
                                tv_counter: self.pcm.tv_counter,
                                nfs: self.pcm.nfs,
                            };
                            let mut shared = || {
                                (rcadd, rcadd2) = effects.render();
                            };
                            workers(
                                PcmVoiceBatch {
                                    before: Some(&mut shared),
                                    batch,
                                    keys: voice_active_all as u32,
                                    selected: mask ^ upper,
                                    ram1: ram1_a,
                                    ram2: ram2_a,
                                    #[cfg(feature = "pcm-window")]
                                    windows: windows_a,
                                    routes: routes.map(|r| &r[0..]),
                                    out: out_a,
                                },
                                PcmVoiceBatch {
                                    before: None,
                                    batch,
                                    keys: (voice_active_all as u32) >> split,
                                    selected: upper >> split,
                                    ram1: ram1_b,
                                    ram2: ram2_b,
                                    #[cfg(feature = "pcm-window")]
                                    windows: windows_b,
                                    routes: routes.map(|r| &r[split..]),
                                    out: out_b,
                                },
                            );
                        }
                        #[cfg(feature = "pcm-profile")]
                        crate::pcm_trace_stage(0, 5);
                        let mut slot = 0;
                        let (mut left, mut right, mut send0, mut send1) = (0, 0, 0, 0);
                        // Reduce each span in slot order, then insert the effects
                        // immediately before the next slot. Keeping these boundaries
                        // explicit removes a per-slot dispatch without regrouping sums.
                        macro_rules! span {
                            ($end:expr) => {
                                while slot < $end {
                                    let index = slot as usize;
                                    let (sampl, sampr, rc0, rc1, irq) = if BATCHED {
                                        #[cfg(feature = "pcm-batched")]
                                        let results = &self.live.results;
                                        results[index]
                                    } else if index >= voice_slots {
                                        VoiceMix::default()
                                    } else {
                                        let step = self.pcm.ram2
                                            [(self.pcm.ram2[index][7] & 31) as usize][0];
                                        render_voice(
                                            &mut self.pcm.ram1[index],
                                            &mut self.pcm.ram2[index],
                                            self.waves,
                                            self.pcm.nfs != 0,
                                            self.pcm.tv_counter,
                                            voice_active_all & (1 << index) != 0,
                                            i32::from(step),
                                            None,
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
                                        send0 = mix20(send0, rc0);
                                        send1 = mix20(send1, rc1);
                                        left = mix20(left, sampl);
                                        right = mix20(right, sampr);
                                    }
                                    slot += 1;
                                }
                            };
                        }
                        span!(16);
                        left = mix20(left, rcadd[0]);
                        send1 = mix20(send1, rcadd2[0]);
                        span!(17);
                        right = mix20(right, rcadd[1]);
                        send1 = mix20(send1, rcadd2[1]);
                        span!(20);
                        left = mix20(left, rcadd[2]);
                        send0 = mix20(send0, rcadd2[2]);
                        span!(21);
                        right = mix20(right, rcadd[3]);
                        send1 = mix20(send1, rcadd2[3]);
                        span!(22);
                        left = mix20(left, rcadd[4]);
                        send0 = mix20(send0, rcadd2[4]);
                        span!(27);
                        right = mix20(right, rcadd[5]);
                        send1 = mix20(send1, rcadd2[5]);
                        self.pcm.ram1[31][1] = left as u32 & 0xfffff;
                        self.pcm.ram1[31][3] = right as u32 & 0xfffff;
                        span!(28);
                        self.pcm.accum_l = left & 0xfffff;
                        self.pcm.accum_r = right & 0xfffff;
                        self.pcm.rcsum[0] = send0 & 0xfffff;
                        self.pcm.rcsum[1] = send1 & 0xfffff;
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

// Effects own rows 28..31 and delay RAM. Voices only read their pitch
// words, which this step leaves unchanged. The reduction still runs in order.
struct PcmEffects<'a> {
    step: u16,
    ram1: &'a mut [[u32; 8]],
    ram2: &'a mut [[u16; 16]],
    eram: &'a mut [u16; 16384],
    rcsum: &'a mut [i32; 2],
    tv_counter: u32,
    nfs: u32,
}
impl PcmEffects<'_> {
    fn new(pcm: &mut PcmState) -> PcmEffects<'_> {
        PcmEffects {
            step: pcm.ram2[(pcm.ram2[31][7] & 31) as usize][0],
            ram1: &mut pcm.ram1[28..],
            ram2: &mut pcm.ram2[28..],
            eram: &mut pcm.eram,
            rcsum: &mut pcm.rcsum,
            tv_counter: pcm.tv_counter,
            nfs: pcm.nfs,
        }
    }
    #[inline]
    fn render(&mut self) -> ([i32; 6], [i32; 6]) {
        {
            let mut r318: i32 = (self.ram2[3][8i32 as usize] as i32);
            let mut a: i32 = (r318 & 32767i32);
            let mut b: i32 = (((16384i32).wrapping_sub(r318)) & 32767i32);
            if ((r318 & 32768i32) != 0) {
                self.ram2[3][9i32 as usize] = (a as u16);
            } else {
                self.ram2[3][10i32 as usize] = (a as u16);
            }
            if ((((16384i32).wrapping_sub(r318)) & 32768i32) != 0) {
                self.ram2[3][10i32 as usize] = (b as u16);
            } else {
                self.ram2[3][9i32 as usize] = (b as u16);
            }
        }
        {
            let mut v1: i32 = (self.ram2[3][1i32 as usize] as i32);
            let mut m1: i32 = ((multi(
                (self.ram1[1][1i32 as usize] as i32),
                ((v1).wrapping_shr(8i32 as u32) as i8),
            ))
            .wrapping_shr(5i32 as u32));
            let mut m2: i32 = ((multi((*self.rcsum)[1i32 as usize], ((v1 & 255i32) as i8)))
                .wrapping_shr(5i32 as u32));
            self.ram1[1][1i32 as usize] = addclip20(
                ((m1).wrapping_shr(1i32 as u32) as u32),
                ((m2).wrapping_shr(1i32 as u32) as u32),
                (((m1 | m2) & 1i32) as u32),
            );
        }
        {
            let mut okey: i32 = ((((self.ram2[3][7i32 as usize] as i32) & 32i32) != 0i32) as i32);
            let mut active: i32 = (okey);
            let mut u: i32 = 0i32;
            {
                let result = calc_tv(
                    self.tv_counter,
                    1i32,
                    (self.ram2[2][0i32 as usize] as i32),
                    self.ram2[2][9i32 as usize],
                    active,
                );
                self.ram2[2][9i32 as usize] = result.level;
                u = result.volume;
            };
        }
        {
            let mut v1: i32 = (self.ram2[2][1i32 as usize] as i32);
            let mut m1: i32 = ((multi(
                (self.ram1[1][0i32 as usize] as i32),
                (((v1).wrapping_shr(8i32 as u32)) as i8),
            ))
            .wrapping_shr(5i32 as u32));
            let mut m2: i32 = ((multi((*self.rcsum)[0i32 as usize], ((v1 & 255i32) as i8)))
                .wrapping_shr(5i32 as u32));
            self.ram1[1][0i32 as usize] = addclip20(
                ((m1).wrapping_shr(1i32 as u32) as u32),
                ((m2).wrapping_shr(1i32 as u32) as u32),
                (((m1 | m2) & 1i32) as u32),
            );
        }
        let mut rcadd = [0; 6];
        let mut rcadd2 = [0; 6];
        {
            {
                let mut v1: i32 = (self.ram2[2][4i32 as usize] as i32);
                let mut m1: i32 = ((multi(
                    (self.ram1[1][0i32 as usize] as i32),
                    (((v1).wrapping_shr(8i32 as u32)) as i8),
                ))
                .wrapping_shr(6i32 as u32));
                let mut s1: i32 = self.eram_unpack(
                    ((self.ram2[0][1i32 as usize] as u32).wrapping_add(self.tv_counter) as i32),
                    1i32,
                );
                let mut s2: i32 = self.eram_unpack(
                    ((self.ram2[0][1i32 as usize] as u32).wrapping_add(self.tv_counter) as i32),
                    0,
                );
                let mut v2: i32 = (if ((v1 & 48i32) != 0i32) { s1 } else { 0i32 });
                let mut v3: i32 =
                    (addclip20((m1 as u32), ((v2 ^ 1048575i32) as u32), (1i32 as u32)) as i32);
                self.ram1[1][4i32 as usize] = (v3 as u32);
                let mut m2: i32 = ((multi(v3, ((v1 & 255i32) as i8))).wrapping_shr(5i32 as u32));
                self.ram1[1][5i32 as usize] = addclip20(
                    ((m2).wrapping_shr(1i32 as u32) as u32),
                    (s2 as u32),
                    ((m2 & 1i32) as u32),
                );
            }
            {
                let mut v1: i32 = (self.ram2[2][4i32 as usize] as i32);
                let mut s1: i32 = self.eram_unpack(
                    ((self.ram2[0][2i32 as usize] as u32).wrapping_add(self.tv_counter) as i32),
                    1i32,
                );
                let mut s2: i32 = self.eram_unpack(
                    ((self.ram2[0][2i32 as usize] as u32).wrapping_add(self.tv_counter) as i32),
                    0,
                );
                let mut v2: i32 = (if ((v1 & 48i32) != 0i32) { s1 } else { 0i32 });
                let mut v3: i32 = (addclip20(
                    self.ram1[1][5i32 as usize],
                    ((v2 ^ 1048575i32) as u32),
                    (1i32 as u32),
                ) as i32);
                self.ram1[1][5i32 as usize] = (v3 as u32);
                let mut m2: i32 = ((multi(v3, ((v1 & 255i32) as i8))).wrapping_shr(5i32 as u32));
                self.ram1[0][0i32 as usize] = addclip20(
                    ((m2).wrapping_shr(1i32 as u32) as u32),
                    (s2 as u32),
                    ((m2 & 1i32) as u32),
                );
            }
            {
                let mut v1: i32 = (self.ram2[2][4i32 as usize] as i32);
                let mut s1: i32 = self.eram_unpack(
                    ((self.ram2[0][3i32 as usize] as u32).wrapping_add(self.tv_counter) as i32),
                    1i32,
                );
                let mut s2: i32 = self.eram_unpack(
                    ((self.ram2[0][3i32 as usize] as u32).wrapping_add(self.tv_counter) as i32),
                    0,
                );
                let mut v2: i32 = (if ((v1 & 48i32) != 0i32) { s1 } else { 0i32 });
                let mut v3: i32 = (addclip20(
                    self.ram1[0][0i32 as usize],
                    ((v2 ^ 1048575i32) as u32),
                    (1i32 as u32),
                ) as i32);
                self.ram1[0][0i32 as usize] = (v3 as u32);
                let mut m2: i32 = ((multi(v3, ((v1 & 255i32) as i8))).wrapping_shr(5i32 as u32));
                self.ram1[0][1i32 as usize] = addclip20(
                    ((m2).wrapping_shr(1i32 as u32) as u32),
                    (s2 as u32),
                    ((m2 & 1i32) as u32),
                );
                self.ram1[0][2i32 as usize] = (self.eram_unpack(
                    ((self.ram2[0][5i32 as usize] as u32).wrapping_add(self.tv_counter) as i32),
                    0,
                ) as u32);
            }
            {
                let mut v1: i32 = (self.ram2[2][5i32 as usize] as i32);
                let mut s1: i32 = self.eram_unpack(
                    ((self.ram2[0][4i32 as usize] as u32).wrapping_add(self.tv_counter) as i32),
                    1i32,
                );
                let mut s2: i32 = self.eram_unpack(
                    ((self.ram2[0][4i32 as usize] as u32).wrapping_add(self.tv_counter) as i32),
                    0,
                );
                let mut v2: i32 = (if ((v1 & 48i32) != 0i32) { s1 } else { 0i32 });
                let mut v3: i32 = (addclip20(
                    self.ram1[0][1i32 as usize],
                    ((v2 ^ 1048575i32) as u32),
                    (1i32 as u32),
                ) as i32);
                self.ram1[0][1i32 as usize] = (v3 as u32);
                let mut m2: i32 = ((multi(v3, ((v1 & 255i32) as i8))).wrapping_shr(5i32 as u32));
                self.ram1[0][3i32 as usize] = addclip20(
                    ((m2).wrapping_shr(1i32 as u32) as u32),
                    (s2 as u32),
                    ((m2 & 1i32) as u32),
                );
                self.ram1[0][4i32 as usize] = (self.eram_unpack(
                    ((self.ram2[1][1i32 as usize] as u32).wrapping_add(self.tv_counter) as i32),
                    0,
                ) as u32);
            }
            {
                let mut v1: i32 = (self.ram2[2][7i32 as usize] as i32);
                let mut m1: i32 = ((multi(
                    (self.ram1[1][2i32 as usize] as i32),
                    (((v1).wrapping_shr(8i32 as u32)) as i8),
                ))
                .wrapping_shr(5i32 as u32));
                let mut s1: i32 = self.eram_unpack(
                    ((self.ram2[1][0i32 as usize] as u32).wrapping_add(self.tv_counter) as i32),
                    0,
                );
                let mut m2: i32 = ((multi(s1, ((v1 & 255i32) as i8))).wrapping_shr(5i32 as u32));
                self.ram1[1][2i32 as usize] = addclip20(
                    ((m1).wrapping_shr(1i32 as u32) as u32),
                    ((m2).wrapping_shr(1i32 as u32) as u32),
                    (((m1 | m2) & 1i32) as u32),
                );
                self.eram_pack(
                    ((self.ram2[0][0i32 as usize] as u32).wrapping_add(self.tv_counter) as i32),
                    (self.ram1[1][4i32 as usize] as i32),
                );
            }
            {
                let mut v1: i32 = (self.ram2[2][8i32 as usize] as i32);
                let mut m1: i32 = ((multi(
                    (self.ram1[1][3i32 as usize] as i32),
                    (((v1).wrapping_shr(8i32 as u32)) as i8),
                ))
                .wrapping_shr(5i32 as u32));
                let mut s1: i32 = self.eram_unpack(
                    ((self.ram2[1][8i32 as usize] as u32).wrapping_add(self.tv_counter) as i32),
                    0,
                );
                let mut m2: i32 = ((multi(s1, ((v1 & 255i32) as i8))).wrapping_shr(5i32 as u32));
                self.ram1[1][3i32 as usize] = addclip20(
                    ((m1).wrapping_shr(1i32 as u32) as u32),
                    ((m2).wrapping_shr(1i32 as u32) as u32),
                    (((m1 | m2) & 1i32) as u32),
                );
                self.eram_pack(
                    ((self.ram2[0][1i32 as usize] as u32).wrapping_add(self.tv_counter) as i32),
                    (self.ram1[1][5i32 as usize] as i32),
                );
                self.eram_pack(
                    ((self.ram2[0][2i32 as usize] as u32).wrapping_add(self.tv_counter) as i32),
                    (self.ram1[0][0i32 as usize] as i32),
                );
            }
            {
                let mut v1: i32 = (self.ram2[2][9i32 as usize] as i32);
                let mut v2: i32 = (self.ram1[0][3i32 as usize] as i32);
                let mut m1: i32 = ((multi(
                    (self.ram1[1][2i32 as usize] as i32),
                    (((v1).wrapping_shr(8i32 as u32)) as i8),
                ))
                .wrapping_shr(5i32 as u32));
                let mut m2: i32 = ((multi(
                    (self.ram1[1][3i32 as usize] as i32),
                    (((v1).wrapping_shr(8i32 as u32)) as i8),
                ))
                .wrapping_shr(5i32 as u32));
                self.ram1[0][3i32 as usize] = addclip20(
                    (v2 as u32),
                    ((m1).wrapping_shr(1i32 as u32) as u32),
                    ((m1 & 1i32) as u32),
                );
                self.ram1[0][5i32 as usize] = addclip20(
                    (v2 as u32),
                    ((m2).wrapping_shr(1i32 as u32) as u32),
                    ((m2 & 1i32) as u32),
                );
                self.eram_pack(
                    ((self.ram2[0][3i32 as usize] as u32).wrapping_add(self.tv_counter) as i32),
                    (self.ram1[0][1i32 as usize] as i32),
                );
            }
            {
                let mut v1: i32 = (self.ram2[2][6i32 as usize] as i32);
                let mut m1: i32 = ((multi(
                    (self.ram1[0][2i32 as usize] as i32),
                    ((v1).wrapping_shr(8i32 as u32) as i8),
                ))
                .wrapping_shr(5i32 as u32));
                let mut v2: i32 = (addclip20(
                    self.ram1[0][3i32 as usize],
                    ((m1).wrapping_shr(1i32 as u32) as u32),
                    ((m1 & 1i32) as u32),
                ) as i32);
                self.ram1[0][3i32 as usize] = (v2 as u32);
                let mut m2: i32 = ((multi(v2, ((v1 & 255i32) as i8))).wrapping_shr(5i32 as u32));
                self.ram1[0][2i32 as usize] = addclip20(
                    self.ram1[0][2i32 as usize],
                    ((m2).wrapping_shr(1i32 as u32) as u32),
                    ((m2 & 1i32) as u32),
                );
                self.ram1[0][1i32 as usize] = (self.eram_unpack(
                    ((self.ram2[0][9i32 as usize] as u32).wrapping_add(self.tv_counter) as i32),
                    0,
                ) as u32);
            }
            {
                let mut v1: i32 = (self.ram2[2][6i32 as usize] as i32);
                let mut m1: i32 = ((multi(
                    (self.ram1[0][4i32 as usize] as i32),
                    ((v1).wrapping_shr(8i32 as u32) as i8),
                ))
                .wrapping_shr(5i32 as u32));
                let mut v2: i32 = (addclip20(
                    self.ram1[0][5i32 as usize],
                    ((m1).wrapping_shr(1i32 as u32) as u32),
                    ((m1 & 1i32) as u32),
                ) as i32);
                self.ram1[0][5i32 as usize] = (v2 as u32);
                let mut m2: i32 = ((multi(v2, ((v1 & 255i32) as i8))).wrapping_shr(5i32 as u32));
                self.ram1[0][4i32 as usize] = addclip20(
                    self.ram1[0][4i32 as usize],
                    ((m2).wrapping_shr(1i32 as u32) as u32),
                    ((m2 & 1i32) as u32),
                );
                self.ram1[1][4i32 as usize] = (self.eram_unpack(
                    ((self.ram2[1][5i32 as usize] as u32).wrapping_add(self.tv_counter) as i32),
                    0,
                ) as u32);
            }
            {
                let mut v1: i32 = (self.ram2[2][6i32 as usize] as i32);
                let mut v2: i32 = (self.ram1[0][1i32 as usize] as i32);
                let mut m1: i32 =
                    ((multi(v2, ((v1).wrapping_shr(8i32 as u32) as i8))).wrapping_shr(5i32 as u32));
                let mut s1: i32 = self.eram_unpack(
                    ((self.ram2[0][8i32 as usize] as u32).wrapping_add(self.tv_counter) as i32),
                    0,
                );
                let mut v3: i32 = (addclip20(
                    ((m1).wrapping_shr(1i32 as u32) as u32),
                    (s1 as u32),
                    ((m1 & 1i32) as u32),
                ) as i32);
                self.ram1[0][1i32 as usize] = (v3 as u32);
                let mut m2: i32 = ((multi(v3, ((v1 & 255i32) as i8))).wrapping_shr(5i32 as u32));
                self.ram1[1][5i32 as usize] = addclip20(
                    ((m2).wrapping_shr(1i32 as u32) as u32),
                    (v2 as u32),
                    ((m2 & 1i32) as u32),
                );
                self.eram_pack(
                    ((self.ram2[0][4i32 as usize] as u32).wrapping_add(self.tv_counter) as i32),
                    (self.ram1[0][3i32 as usize] as i32),
                );
            }
            {
                let mut v1: i32 = (self.ram2[2][6i32 as usize] as i32);
                let mut v2: i32 = (self.ram1[1][4i32 as usize] as i32);
                let mut m1: i32 =
                    ((multi(v2, ((v1).wrapping_shr(8i32 as u32) as i8))).wrapping_shr(5i32 as u32));
                let mut s1: i32 = self.eram_unpack(
                    ((self.ram2[1][4i32 as usize] as u32).wrapping_add(self.tv_counter) as i32),
                    0,
                );
                let mut v3: i32 = (addclip20(
                    ((m1).wrapping_shr(1i32 as u32) as u32),
                    (s1 as u32),
                    ((m1 & 1i32) as u32),
                ) as i32);
                self.ram1[1][4i32 as usize] = (v3 as u32);
                let mut m2: i32 = ((multi(v3, ((v1 & 255i32) as i8))).wrapping_shr(5i32 as u32));
                self.ram1[0][0i32 as usize] = addclip20(
                    ((m2).wrapping_shr(1i32 as u32) as u32),
                    (v2 as u32),
                    ((m2 & 1i32) as u32),
                );
                self.eram_pack(
                    ((self.ram2[0][5i32 as usize] as u32).wrapping_add(self.tv_counter) as i32),
                    (self.ram1[0][2i32 as usize] as i32),
                );
                self.eram_pack(
                    ((self.ram2[1][0i32 as usize] as u32).wrapping_add(self.tv_counter) as i32),
                    (self.ram1[0][5i32 as usize] as i32),
                );
            }
            {
                self.ram1[0][5i32 as usize] = (self.eram_unpack(
                    ((self.ram2[0][6i32 as usize] as u32).wrapping_add(self.tv_counter) as i32),
                    0,
                ) as u32);
            }
            {
                let mut s1: i32 = self.eram_unpack(
                    ((self.ram2[0][10i32 as usize] as u32).wrapping_add(self.tv_counter) as i32),
                    0,
                );
                self.ram1[0][5i32 as usize] =
                    addclip20(self.ram1[0][5i32 as usize], (s1 as u32), (0i32 as u32));
                self.ram1[0][2i32 as usize] = (self.eram_unpack(
                    ((self.ram2[1][2i32 as usize] as u32).wrapping_add(self.tv_counter) as i32),
                    0,
                ) as u32);
            }
            {
                let mut s1: i32 = self.eram_unpack(
                    ((self.ram2[1][6i32 as usize] as u32).wrapping_add(self.tv_counter) as i32),
                    0,
                );
                let mut t1: i32 =
                    (addclip20((s1 as u32), self.ram1[0][2i32 as usize], (0i32 as u32)) as i32);
                self.ram1[0][5i32 as usize] =
                    addclip20((t1 as u32), self.ram1[0][5i32 as usize], (0i32 as u32));
                self.ram1[0][2i32 as usize] = (self.eram_unpack(
                    ((self.ram2[0][7i32 as usize] as u32).wrapping_add(self.tv_counter) as i32),
                    0,
                ) as u32);
            }
            {
                let mut s1: i32 = self.eram_unpack(
                    ((self.ram2[0][11i32 as usize] as u32).wrapping_add(self.tv_counter) as i32),
                    0,
                );
                self.ram1[0][2i32 as usize] =
                    addclip20(self.ram1[0][2i32 as usize], (s1 as u32), (0i32 as u32));
                self.ram1[0][3i32 as usize] = (self.eram_unpack(
                    ((self.ram2[1][3i32 as usize] as u32).wrapping_add(self.tv_counter) as i32),
                    0,
                ) as u32);
            }
            {
                let mut s1: i32 = self.eram_unpack(
                    ((self.ram2[1][7i32 as usize] as u32).wrapping_add(self.tv_counter) as i32),
                    0,
                );
                let mut t1: i32 =
                    (addclip20((s1 as u32), self.ram1[0][2i32 as usize], (0i32 as u32)) as i32);
                self.ram1[0][2i32 as usize] =
                    addclip20((t1 as u32), self.ram1[0][3i32 as usize], (0i32 as u32));
                self.eram_pack(
                    ((self.ram2[1][1i32 as usize] as u32).wrapping_add(self.tv_counter) as i32),
                    (self.ram1[0][4i32 as usize] as i32),
                );
                self.eram_pack(
                    ((self.ram2[0][8i32 as usize] as u32).wrapping_add(self.tv_counter) as i32),
                    (self.ram1[0][1i32 as usize] as i32),
                );
            }
            {
                let mut v1: i32 = (self.ram2[2][2i32 as usize] as i32);
                let mut v2: i32 = (self.ram1[0][5i32 as usize] as i32);
                let mut m1: i32 =
                    ((multi(v2, ((v1).wrapping_shr(8i32 as u32) as i8))).wrapping_shr(5i32 as u32));
                rcadd[0i32 as usize] = m1;
                rcadd2[0i32 as usize] =
                    ((multi(v2, ((v1 & 255i32) as i8))).wrapping_shr(5i32 as u32));
                let mut t1: i32 = self.eram_unpack(
                    (((self.ram2[1][10i32 as usize] as u32).wrapping_add(self.tv_counter))
                        .wrapping_add((1i32 as u32)) as i32),
                    0,
                );
                self.eram_pack(
                    ((self.ram2[0][9i32 as usize] as u32).wrapping_add(self.tv_counter) as i32),
                    (self.ram1[1][5i32 as usize] as i32),
                );
                self.ram1[1][5i32 as usize] = (t1 as u32);
            }
            {
                let mut v1: i32 = (self.ram2[2][3i32 as usize] as i32);
                let mut v2: i32 = (self.ram1[0][2i32 as usize] as i32);
                let mut m1: i32 =
                    ((multi(v2, ((v1).wrapping_shr(8i32 as u32) as i8))).wrapping_shr(5i32 as u32));
                rcadd[1i32 as usize] = m1;
                rcadd2[1i32 as usize] =
                    ((multi(v2, ((v1 & 255i32) as i8))).wrapping_shr(5i32 as u32));
                self.ram1[0][1i32 as usize] = (self.eram_unpack(
                    (((self.ram2[1][11i32 as usize] as u32).wrapping_add(self.tv_counter))
                        .wrapping_add((1i32 as u32)) as i32),
                    0,
                ) as u32);
            }
            {
                let mut v1: i32 = (self.ram2[3][9i32 as usize] as i32);
                let mut s1: i32 = self.eram_unpack(
                    ((self.ram2[1][10i32 as usize] as u32).wrapping_add(self.tv_counter) as i32),
                    0,
                );
                self.eram_pack(
                    ((self.ram2[1][4i32 as usize] as u32).wrapping_add(self.tv_counter) as i32),
                    (self.ram1[1][4i32 as usize] as i32),
                );
                let mut m1: i32 =
                    ((multi(s1, ((v1).wrapping_shr(8i32 as u32) as i8))).wrapping_shr(5i32 as u32));
                let mut m2: i32 = ((multi(
                    (self.ram1[1][5i32 as usize] as i32),
                    ((v1).wrapping_shr(8i32 as u32) as i8),
                ))
                .wrapping_shr(5i32 as u32));
                let mut t2: i32 = (addclip20(
                    (s1 as u32),
                    ((((m1).wrapping_shr(1i32 as u32)) ^ 1048575i32) as u32),
                    (1i32 as u32),
                ) as i32);
                self.ram1[1][5i32 as usize] = addclip20(
                    (t2 as u32),
                    (((m2).wrapping_shr(1i32 as u32)) as u32),
                    ((m2 & 1i32) as u32),
                );
            }
            {
                let mut v1: i32 = (self.ram2[3][10i32 as usize] as i32);
                let mut s1: i32 = self.eram_unpack(
                    ((self.ram2[1][11i32 as usize] as u32).wrapping_add(self.tv_counter) as i32),
                    0,
                );
                self.eram_pack(
                    ((self.ram2[1][5i32 as usize] as u32).wrapping_add(self.tv_counter) as i32),
                    (self.ram1[0][0i32 as usize] as i32),
                );
                let mut m1: i32 =
                    ((multi(s1, ((v1).wrapping_shr(8i32 as u32) as i8))).wrapping_shr(5i32 as u32));
                let mut m2: i32 = ((multi(
                    (self.ram1[0][1i32 as usize] as i32),
                    ((v1).wrapping_shr(8i32 as u32) as i8),
                ))
                .wrapping_shr(5i32 as u32));
                let mut t2: i32 = (addclip20(
                    (s1 as u32),
                    ((((m1).wrapping_shr(1i32 as u32)) ^ 1048575i32) as u32),
                    (1i32 as u32),
                ) as i32);
                self.ram1[0][1i32 as usize] = addclip20(
                    (t2 as u32),
                    (((m2).wrapping_shr(1i32 as u32)) as u32),
                    ((m2 & 1i32) as u32),
                );
                self.eram_pack(
                    ((self.ram2[1][9i32 as usize] as u32).wrapping_add(self.tv_counter) as i32),
                    (self.ram1[1][1i32 as usize] as i32),
                );
            }
            {
                let mut v1: i32 = (self.ram2[3][2i32 as usize] as i32);
                let mut v2: i32 = (self.ram1[1][5i32 as usize] as i32);
                rcadd[2i32 as usize] =
                    ((multi(v2, ((v1).wrapping_shr(8i32 as u32) as i8))).wrapping_shr(5i32 as u32));
                rcadd2[2i32 as usize] =
                    ((multi(v2, ((v1 & 255i32) as i8))).wrapping_shr(5i32 as u32));
            }
            {
                let mut v1: i32 = (self.ram2[3][3i32 as usize] as i32);
                let mut v2: i32 = (self.ram1[1][5i32 as usize] as i32);
                rcadd[3i32 as usize] =
                    ((multi(v2, ((v1).wrapping_shr(8i32 as u32) as i8))).wrapping_shr(5i32 as u32));
                rcadd2[3i32 as usize] =
                    ((multi(v2, ((v1 & 255i32) as i8))).wrapping_shr(5i32 as u32));
            }
            {
                let mut v1: i32 = (self.ram2[3][4i32 as usize] as i32);
                let mut v2: i32 = (self.ram1[0][1i32 as usize] as i32);
                rcadd[4i32 as usize] =
                    ((multi(v2, ((v1).wrapping_shr(8i32 as u32) as i8))).wrapping_shr(5i32 as u32));
                rcadd2[4i32 as usize] =
                    ((multi(v2, ((v1 & 255i32) as i8))).wrapping_shr(5i32 as u32));
            }
            {
                let mut v1: i32 = (self.ram2[3][5i32 as usize] as i32);
                let mut v2: i32 = (self.ram1[0][1i32 as usize] as i32);
                rcadd[5i32 as usize] =
                    ((multi(v2, ((v1).wrapping_shr(8i32 as u32) as i8))).wrapping_shr(5i32 as u32));
                rcadd2[5i32 as usize] =
                    ((multi(v2, ((v1 & 255i32) as i8))).wrapping_shr(5i32 as u32));
                let mut key: i32 = 1i32;
                let mut okey: i32 =
                    ((((self.ram2[3][7i32 as usize] as i32) & 32i32) != 0i32) as i32);
                let mut active: i32 = (((key != 0) && (okey != 0)) as i32);
                let mut kon: i32 = (((key != 0) && !(okey != 0)) as i32);
                let mut b15: bool = (((self.ram2[3][8i32 as usize] as i32) & 32768i32) != 0i32);
                let mut b6: bool = (((self.ram2[3][7i32 as usize] as i32) & 64i32) != 0i32);
                let mut b7: bool = (((self.ram2[3][7i32 as usize] as i32) & 128i32) != 0i32);
                let mut address_end: i32 = (self.ram1[3][0i32 as usize] as i32);
                let mut address_loop: i32 = (self.ram1[3][2i32 as usize] as i32);
                let mut sub_phase: i32 = ((self.ram2[3][8i32 as usize] as i32) & 16383i32);
                sub_phase = sub_phase.wrapping_add(i32::from(self.step));
                let mut sub_phase_of: i32 = (((sub_phase).wrapping_shr(14i32 as u32)) & 7i32);
                if (self.nfs != 0) {
                    self.ram2[3][8i32 as usize] =
                        ((((self.ram2[3][8i32 as usize] as i32) & !16383i32)
                            | (sub_phase & 16383i32)) as u16);
                }
                let mut address_cnt: i32 = (self.ram1[3][4i32 as usize] as i32);
                let mut cmp1a: i32 = (if b15 { address_loop } else { address_end });
                let mut address_cmp: bool = ((cmp1a & 1048575i32) == (address_cnt & 1048575i32));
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
                    (((address_cnt2).wrapping_sub(((address_add).wrapping_sub(address_sub))))
                        & 1048575i32)
                } else {
                    (((address_cnt2).wrapping_add(((address_add).wrapping_sub(address_sub))))
                        & 1048575i32)
                });
                b15 = (b6 && (((b15 as i32) ^ (address_cmp as i32)) != 0));
                let mut cmp1b: i32 = (if b15 { address_loop } else { address_end });
                address_cmp = ((cmp1b & 1048575i32) == (address_cnt & 1048575i32));
                if (sub_phase_of >= 1i32) {
                    next_address = address_cnt;
                    next_b15 = b15;
                }
                if ((active != 0) && (self.nfs != 0)) {
                    self.ram1[3][4i32 as usize] = (next_address as u32);
                }
                if (self.nfs != 0) {
                    self.ram2[3][8i32 as usize] = ((((self.ram2[3][8i32 as usize] as i32)
                        & !32768i32)
                        | ((next_b15 as i32).wrapping_shl(15i32 as u32)))
                        as u16);
                }
                let mut t1: i32 = address_loop;
                let mut t2: i32 = ((self.ram1[3][4i32 as usize]).wrapping_sub((t1 as u32)) as i32);
                let mut t3: i32 = (address_end).wrapping_sub(t2);
                let mut t4: i32 = (self.ram1[3][4i32 as usize] as i32);
                self.ram2[1][10i32 as usize] = (t3 as u16);
                self.ram2[1][11i32 as usize] = (t4 as u16);
            }
        }
        self.ram1[3][1i32 as usize] = (0i32 as u32);
        self.ram1[3][3i32 as usize] = (0i32 as u32);
        (*self.rcsum)[0i32 as usize] = 0i32;
        (*self.rcsum)[1i32 as usize] = 0i32;
        (rcadd, rcadd2)
    }
    fn eram_unpack(&mut self, addr: i32, kind: i32) -> i32 {
        eram_unpack(self.eram, addr, kind)
    }
    #[inline]
    fn eram_pack(&mut self, addr: i32, val: i32) {
        eram_pack(self.eram, addr, val)
    }
}

trait WaveSource {
    fn byte(&mut self, address: u32, scale: bool) -> u8;
    fn deltas(&mut self, _address: u32) -> Option<u32> {
        None
    }
}

impl WaveSource for &[u8] {
    #[inline(always)]
    fn byte(&mut self, address: u32, _: bool) -> u8 {
        crate::read_wave(self, address)
    }
}

#[cfg(feature = "pcm-window")]
impl WaveSource for (&[u8], &mut crate::wave_window::WaveWindow) {
    #[inline(always)]
    fn byte(&mut self, address: u32, scale: bool) -> u8 {
        self.1.read(self.0, address, scale)
    }

    #[inline(always)]
    fn deltas(&mut self, address: u32) -> Option<u32> {
        self.1.deltas(self.0, address)
    }
}

// Render one voice without modifying any other slot or the global mixer.
// IRQ candidates are committed by the mixer in slot order.
#[inline(always)]
fn render_voice(
    ram1: &mut [u32; 8],
    ram2: &mut [u16; 16],
    mut source: impl WaveSource,
    nfs: bool,
    tv_counter: u32,
    keyed: bool,
    step: i32,
    routes: Option<[i32; 2]>,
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
    let initial_direction = b15;
    let mut sub_phase: i32 = ((ram2[8i32 as usize] as i32) & 16383i32);
    let mut interp_ratio: i32 = (((sub_phase).wrapping_shr(7i32 as u32)) & 127i32);
    sub_phase = (sub_phase).wrapping_add(step);
    let mut sub_phase_of: i32 = (((sub_phase).wrapping_shr(14i32 as u32)) & 7i32);
    if (nfs) {
        ram2[8i32 as usize] =
            ((((ram2[8i32 as usize] as i32) & !16383i32) | (sub_phase & 16383i32)) as u16);
    }
    // Ping-pong playback can run backwards for thousands of steps.
    // Read the four bytes in ascending address order in either direction.
    // Leave endpoints, bank crossings and transient direction flags to
    // the chip walk below. Without ping-pong, b15 clears after tap 0.
    let descending = b7 ^ b15;
    // Mirror the 20-bit offset so position and phase always advance.
    let mirror = if descending { 0xfffff } else { 0 };
    let start = address ^ mirror;
    let distance = ((cmp1 ^ mirror) - start) & 0xfffff;
    let packed = if (!b15 || b6) && distance >= 4 {
        let first = (address - (mirror & 3)) & 0xfffff;
        source.deltas(((hiaddr << 20) | first) as u32)
    } else {
        None
    };
    let (
        [samp0, samp1, samp2, samp3],
        [nibble_cmp3, nibble_cmp4, nibble_cmp5],
        next_address,
        usenew,
        next_b15,
    ) = if let Some(word) = packed {
        let carry = sub_phase_of.min(4);
        let next = ((start + carry) & 0xfffff) ^ mirror;
        let word = if descending { word.swap_bytes() } else { word };
        let samples = word.to_le_bytes().map(|byte| byte as i8 as i32);
        // Which of taps 1..3 still use tap 0's scale?
        let pos = start & 15;
        (
            samples,
            [pos < 15, pos < 14, pos < 13],
            next,
            (next ^ address) & 0xffff0 != 0,
            b15,
        )
    } else {
        let mut address_cnt: i32 = address;
        let mut samp0: i32 =
            ((source.byte(((hiaddr << 20) | address_cnt) as u32, false) as i8) as i32);
        let mut address_cmp: bool = (((if b15 { address_loop } else { address_end }) & 1048575i32)
            == (address_cnt & 1048575i32));
        let mut next_address: i32 = address_cnt;
        let mut usenew = false;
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
        let mut samp1: i32 =
            ((source.byte(((hiaddr << 20) | address_cnt) as u32, false) as i8) as i32);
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
        let mut samp2: i32 =
            ((source.byte(((hiaddr << 20) | address_cnt) as u32, false) as i8) as i32);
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
        let mut samp3: i32 =
            ((source.byte(((hiaddr << 20) | address_cnt) as u32, false) as i8) as i32);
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
        (
            [samp0, samp1, samp2, samp3],
            [nibble_cmp3, nibble_cmp4, nibble_cmp5],
            next_address,
            usenew,
            next_b15,
        )
    };
    if ((active != 0) && (nfs)) {
        ram1[4i32 as usize] = (next_address as u32);
    }
    if (nfs) {
        ram2[8i32 as usize] = ((((ram2[8i32 as usize] as i32) & !32768i32)
            | ((next_b15 as i32).wrapping_shl(15i32 as u32)))
            as u16);
    }
    // The first tap always uses the current scale. Even when the other
    // three do too, a four-sample carry can latch the next block's scale.
    let latch_scale = keyed && nfs && (usenew || kon != 0);
    let newnibble = if nibble_cmp3 && nibble_cmp4 && nibble_cmp5 && !latch_scale {
        old_nib
    } else {
        // Scale bytes contain two 16-sample blocks. Follow the original
        // direction here, before any turn during the four-tap walk.
        let base = if !b6 && nibble_cmp1 {
            address_loop
        } else {
            address
        };
        // Bit 4 selects the half of the byte. At a ping-pong endpoint
        // the next block lies in the opposite direction. An ordinary
        // loop uses the loop address directly, without stepping a block.
        let high = base & 16 != 0;
        let advance = b6 || !nibble_cmp1;
        let backwards = b6 && (initial_direction != nibble_cmp1);
        let mut offset = base >> 5;
        if advance && active != 0 && (high ^ b7 ^ backwards) {
            offset += if b7 ^ backwards { -1 } else { 1 };
        }
        let byte = source.byte(((hiaddr << 20) | (offset & 0xfffff)) as u32, true);
        let upper = high ^ (advance && okey != 0);
        i32::from(if upper { byte >> 4 } else { byte & 15 })
    };
    let old_shift = (10 - old_nib) & 15;
    let new_shift = (10 - newnibble) & 15;
    let shift = |same| if same { old_shift } else { new_shift };
    let s0 = old_shift;
    let s1 = shift(nibble_cmp3);
    let s2 = shift(nibble_cmp4);
    let initial = sx20(ram1[5] as i32);
    let mut reference = initial;
    if sub_phase_of >= 1 {
        reference = add_delta(reference, samp0 << 10, s0);
    }
    if sub_phase_of >= 2 {
        reference = add_delta(reference, samp1 << 10, s1);
    }
    if sub_phase_of >= 3 {
        reference = add_delta(reference, samp2 << 10, s2);
    }
    if sub_phase_of >= 4 {
        reference = add_delta(reference, samp3 << 10, shift(nibble_cmp5));
    }
    // Interpolation starts from the previous reference, independently
    // of how many whole samples the phase accumulator advanced.
    let [p0, p1, p2] = interpolate_products(interp_ratio as usize, [samp0, samp1, samp2]);
    let test = add_delta(initial, p0, s0);
    let test = add_delta(test, p1, s1);
    let test = add_delta(test, p2, s2);
    let mut reg1: i32 = (ram1[1i32 as usize] as i32);
    let mut reg3: i32 = (ram1[3i32 as usize] as i32);
    let mut reg2_6: i32 = (((ram2[6i32 as usize] as i32).wrapping_shr(8i32 as u32)) & 127i32);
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
        let v3 = test.wrapping_sub(subvar);
        let mut mult4: i32 =
            (v3).wrapping_mul(((((filter).wrapping_shr(8i32 as u32)) as i8) as i32));
        let mut mult5: i32 =
            (v3).wrapping_mul((((((filter).wrapping_shr(1i32 as u32)) & 127i32) as i8) as i32));
        let mut v4: i32 = ((reg1).wrapping_add(((mult4).wrapping_shr(6i32 as u32))))
            .wrapping_add((((mult4).wrapping_shr(5i32 as u32)) & 1i32));
        let mut v5: i32 = ((v4).wrapping_add(((mult5).wrapping_shr(13i32 as u32))))
            .wrapping_add((((mult5).wrapping_shr(12i32 as u32)) & 1i32));
        ram1[1i32 as usize] = saturate20(v5) as u32;
        ram1[5] = reference as u32 & 0xfffff;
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
        let sample2 = gain20(sx20(sample), volmul1);
        let sample3 = gain20(sample2, volmul2);
        let [pan, rc] = if active != 0 {
            routes.unwrap_or_else(|| [expand_pair(ram2[1]), expand_pair(ram2[2])])
        } else {
            [0; 2]
        };
        let (sampl, sampr) = stereo_mul_shift5(sample3, pan);
        let (rc0, rc1) = stereo_mul_shift5(sample3, rc);
        if keyed && nfs {
            let scale = if latch_scale { newnibble } else { old_nib };
            ram2[7] = (ram2[7] & 0x0fff) | 0x20 | ((scale as u16) << 12);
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
/// The first batch also runs shared effects before its voices. Dispatch the
/// second batch first to overlap those effects with the second worker.
pub struct PcmVoiceBatch<'a> {
    before: Option<&'a mut (dyn FnMut() + Send)>,
    batch: VoiceInputs<'a>,
    keys: u32,
    selected: u32,
    ram1: &'a mut [[u32; 8]],
    ram2: &'a mut [[u16; 16]],
    #[cfg(feature = "pcm-window")]
    windows: &'a mut [crate::wave_window::WaveWindow],
    routes: Option<&'a [[i32; 2]]>,
    out: &'a mut [VoiceMix],
}

impl PcmVoiceBatch<'_> {
    pub fn render(mut self) {
        #[cfg(feature = "pcm-profile")]
        let core = usize::from(self.before.is_none());
        if let Some(before) = self.before.take() {
            #[cfg(feature = "pcm-profile")]
            crate::pcm_trace_stage(0, 2);
            before();
        }
        #[cfg(feature = "pcm-profile")]
        crate::pcm_trace_stage(core, 3);
        let mut selected = self.selected;
        while selected != 0 {
            let slot = selected.trailing_zeros() as usize;
            selected &= selected - 1;
            let ram1 = &mut self.ram1[slot];
            let ram2 = &mut self.ram2[slot];
            #[cfg(feature = "pcm-window")]
            let window = &mut self.windows[slot];
            self.out[slot] = render_voice(
                ram1,
                ram2,
                #[cfg(feature = "pcm-window")]
                (self.batch.waves, window),
                #[cfg(not(feature = "pcm-window"))]
                self.batch.waves,
                self.batch.nfs,
                self.batch.tv_counter,
                self.keys & (1 << slot) != 0,
                self.batch.pitch[(ram2[7] & 31) as usize].into(),
                self.routes.map(|r| r[slot]),
            );
        }
    }
}

#[cfg(all(test, feature = "pcm-window"))]
#[test]
fn packed_deltas_match_address_walk_at_boundaries() {
    let waves: [u8; 256] = core::array::from_fn(|i| (i * 53 + 0x73) as u8);
    let mut window = crate::wave_window::WaveWindow::EMPTY;
    // Both line parities, ROM mirroring and the 20-bit address wrap.
    for base in [0, 16, 240, 0xffff0] {
        for pos in 0..16 {
            for distance in 0..=5 {
                for (flags, direction) in [
                    (0x3020, 0),
                    (0x3060, 0),
                    (0x3060, 0x8000),
                    (0x30a0, 0),
                    (0x30e0, 0x8000),
                ] {
                    for step in [0, 0x4000, 0x8000, 0xc000, 0xffff] {
                        let mut a = [0u32; 8];
                        a[4] = base + pos;
                        let backwards = (flags & 0x80 != 0) ^ (direction != 0);
                        let endpoint = if backwards {
                            a[4].wrapping_sub(distance)
                        } else {
                            a[4] + distance
                        } & 0xfffff;
                        a[0] = if direction == 0 { endpoint } else { 42 };
                        a[2] = if direction != 0 { endpoint } else { 42 };
                        let mut b = [0; 16];
                        b[7] = flags;
                        b[8] = direction | 1;
                        let (mut c, mut d) = (a, b);
                        let expected =
                            render_voice(&mut a, &mut b, &waves[..], true, 0, true, step, None);
                        let actual = render_voice(
                            &mut c,
                            &mut d,
                            (&waves[..], &mut window),
                            true,
                            0,
                            true,
                            step,
                            None,
                        );
                        assert_eq!((expected, a, b), (actual, c, d));
                    }
                }
            }
        }
    }
}

#[test]
fn scale_latch_can_change_without_a_tap_crossing() {
    let waves = [0x73; 64];
    // At offset 12 all four taps use the old scale. Key-on loads the
    // low nibble, and only a full four-step carry reaches the high one.
    for (flags, step, scale) in [(0x9000, 0, 3), (0x9020, 0xc000, 9), (0x9020, 0xffff, 7)] {
        let mut a = [0; 8];
        a[0] = 63;
        a[4] = 12;
        let mut b = [0; 16];
        b[7] = flags;
        b[8] = 1;
        render_voice(&mut a, &mut b, &waves[..], true, 0, true, step, None);
        assert_eq!(b[7], (scale << 12) | 0x20);
    }
}

#[cfg(all(test, feature = "pcm-batched"))]
#[test]
fn dropped_rows_cannot_replay_samples_sends_or_irqs() {
    let waves = [0; 256];
    let mut em = Emulator::new(&[], &[], &waves);
    let render = |a: PcmVoiceBatch<'_>, b: PcmVoiceBatch<'_>| {
        a.render();
        b.render();
    };
    for slot in [0, 12, 27] {
        em.pcm.ram2[slot][4] = 0x100;
    }
    em.pcm_update_live(1, 3, render);
    for slot in [0, 12, 27] {
        em.live.results[slot] = (100, 200, 300, 400, true);
    }

    // Row 27 finishes. Row 0 is a release tail and gets stolen.
    // Selection can change even when no render is due.
    em.pcm.ram2[27][4] = 0;
    em.pcm.ram2[0][4] = 0;
    em.pcm.ram2[0][10] = 1;
    em.pcm_update_live(em.pcm.cycles, 1, render);
    assert_eq!(em.live.stolen, 1);
    em.pcm_update_live(em.pcm.cycles + 1, 1, render);
    assert_eq!(em.live_voice_mask(), 1 << 12);
    assert_eq!(em.live.results, [VoiceMix::default(); 28]);
    assert_eq!(em.pcm.irq_assert, 0);
    assert_eq!(
        (em.pcm.accum_l, em.pcm.accum_r, em.pcm.rcsum),
        (0, 0, [0; 2])
    );

    em.live.results[12] = (1, 2, 3, 4, true);
    em.PCM_Reset();
    assert_eq!(em.live.rendered, 0);
    assert_eq!(em.live.results, [VoiceMix::default(); 28]);
}

#[cfg(all(test, feature = "pcm-batched"))]
#[test]
fn pitch_follows_ram2_commit_and_reset() {
    let mut em = Emulator::new(&[], &[], &[]);
    for slot in 0..32 {
        em.PCM_Write(0x3e, slot);
        em.PCM_Write(0x10, 0xab);
        assert_eq!(em.live.pitch[slot as usize], 0);
        em.PCM_Write(0x11, slot + 1);
        assert_eq!(em.live.pitch[slot as usize], 0xab01 + u16::from(slot));
    }
    em.pcm.ram2[31][7] = 30;
    assert_eq!(PcmEffects::new(&mut em.pcm).step, 0xab1f);
    em.PCM_Reset();
    assert_eq!(em.live.pitch, [0; 32]);
}

#[cfg(all(test, feature = "pcm-batched"))]
#[test]
fn routing_follows_ram2_commit_and_reset() {
    let mut em = Emulator::new(&[], &[], &[]);
    em.PCM_Write(0x3e, 27);
    em.PCM_Write(0x12, 0x80);
    assert_eq!(em.live.routes[27], [0, 0]);
    em.PCM_Write(0x13, 0x7f);
    em.PCM_Write(0x14, 1);
    em.PCM_Write(0x15, 0xff);
    assert_eq!(em.live.routes[27], [(-128 << 16) | 127, 0x1ffff]);
    assert_eq!(em.pcm.ram2[27][1..3], [0x807f, 0x1ff]);
    em.PCM_Reset();
    assert_eq!(em.live.routes[27], [0, 0]);
}

#[cfg(all(test, feature = "pcm-batched"))]
#[test]
fn effects_and_voices_can_run_concurrently() {
    extern crate std;
    let waves = [0x51; 256];
    let mut serial = Emulator::new(&[], &[], &waves);
    let mut parallel = Emulator::new(&[], &[], &waves);
    let mut seed = 0x31415926u32;
    let mut random = || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        seed
    };
    for nfs in [0, 1] {
        serial.pcm.nfs = nfs;
        serial.pcm.voice_mask = (1 << 28) - 1;
        serial.pcm.voice_mask_pending = serial.pcm.voice_mask;
        for row in &mut serial.pcm.ram1 {
            for word in row {
                *word = random() & 0xfffff;
            }
        }
        for row in &mut serial.pcm.ram2 {
            for word in row {
                *word = random() as u16;
            }
        }
        for word in &mut serial.pcm.eram {
            *word = random() as u16;
        }
        parallel.pcm = serial.pcm;
        parallel.frames = serial.frames;
        parallel.checksum = serial.checksum;
        for _ in 0..32 {
            let target = serial.pcm.cycles + 1;
            serial.pcm_update_with_workers(target, 28, |a, b| {
                a.render();
                b.render();
            });
            parallel.pcm_update_with_workers(target, 28, |a, b| {
                std::thread::scope(|scope| {
                    let worker = scope.spawn(|| b.render());
                    a.render();
                    worker.join().unwrap();
                });
            });
            assert_eq!(serial.pcm, parallel.pcm);
            assert_eq!(serial.checksum, parallel.checksum);
            assert_eq!(serial.frames, parallel.frames);
        }
    }
}
