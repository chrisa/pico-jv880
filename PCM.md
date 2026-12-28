# PCM Pico workload

This maps the live `pcm-async` build selected by [xtask](xtask/src/main.rs). Counts are from source, with all selected tones busy. The default live cap is 12. Set JV_PCM_SLOTS at build time to test 1–28 slots.

## One 31.25 µs step

![PCM flow at 28 tones](docs/pcm.svg)

Regenerate the diagram with `node docs/pcm.mjs` using the [JavaScript source](docs/pcm.mjs).

The two DAC samples come from the **previous** accumulation, with low-bit feedback. Submission happens after rendering. The I²S PIO clocks rendering. Core 0 polls the TX FIFO and replaces each word consumed below the five-frame target. It checks register traffic between catch-up steps. One step advances 625 emulated cycles and emits one packed stereo frame at 32 kHz.

### Control and I/O

* [H8 transfer](firmware/src/h8_io.rs) clocks a [16 × 16-bit packet](core/src/pcm_link.rs) carrying up to seven timed writes. Both ends use DMA for the request. PCM polls completion, queues writes, pushes three reply halfwords by CPU, drains dummy RX and rearms. H8 uses DMA again for the reply. READY gates the phases. This is already interrupt-free on the PCM side. GP20 carries the emulated chip IRQ.
* [Register accesses](core/src/pcm.rs#L77) include staged RAM values, key masks, waveform byte lookup and read latches. Reads wait for earlier writes and their timestamp. Reads at 0–3 commit pending masks, 0x3e acknowledges IRQ and 0x3f returns the wave byte. A write acknowledgement can precede execution.
* [I²S](firmware/src/i2s.rs) averages signed 16-bit channels with upward rounding, tracks peak, stalls and drops, then tries one FIFO push. PIO0 SM0 already shifts the bits and generates both clocks. Payload is 128 kB/s.

### Compute and storage

[Selection](core/src/pcm.rs#L431) scans 28 rows, preferring to steal old release tails. [Core 1](firmware/src/pcm_dual.rs) waits through the serial work. The workers share a 32-entry pitch snapshot and own disjoint state rows. Each runs its rows sequentially.

| Per selected row | Shape and dependencies | At 28 per step |
|---|---|---|
| Address generator | 20-bit offset, 4 bank bits, 14-bit fractional phase, 7-bit interpolation index, loop/reverse/IRQ tests | 28 state transitions |
| [Flash](firmware/src/pcm_ram.rs) | One byte selects a 4-bit scale, four signed delta bytes, unmapped banks return zero | 140 logical byte lookups |
| [Reconstruction](core/src/pcm.rs#L1864) | Up to four rounded saturating reference updates and three interpolation table products | 84 interpolation products |
| Filter and envelopes | Recursive filter state, three calc_tv calls with 15-bit levels, two successive gain stages | 84 envelope calls |
| Pan and sends | Signed 20-bit sample × four signed 8-bit coefficients | 28 × 4 i32 results plus IRQ flags |

[Shared work](core/src/pcm.rs#L493) includes packed effect RAM reads and writes, modulation, feedback and return taps. The [mixer](core/src/pcm.rs#L1432) always visits all 28 rows. It rounds and saturates each addition to 20 bits, inserts effects at specific slots and accepts the first eligible IRQ. Independent partial sums can change clipping.

## What to try first

At 400 MHz there are 12,500 elapsed cycles per step. Subtract serial work and synchronization **once**, then divide by 14 for the average budget on the slower worker. Even with zero overhead the ceiling is 893 cycles per tone. Saving 140 serial cycles buys only 10 more cycles per tone.

1. Measure selection, output/effects, dispatch, each batch, join wait, mix and SPI service separately with cycle counters. Compare 12 and 28 sustained tones, repeated versus distinct waves, high pitch, loop turns and register bursts. Track worst steps, late events and FIFO faults alongside averages. Compare the same timed trace against an uncapped scalar reference with matching row selection, including IRQ, latch and audio values.
2. Try a straight-line path for a forward run clear of loop, bank and scale boundaries. Load four adjacent bytes together where safe, sign-extend individually and retain the existing boundary path. Check XIP misses first. 4.48 million logical byte lookups/s need not mean 4.48 million flash transactions. Only trial DMA into double-buffered SRAM windows for predictable runs with enough reuse to cover setup and contention.
3. Test overlap of core 1 voices with core 0 effects. Check pitch, counter and key dependencies before dispatch, split borrows and rebalance by measured cost. Keep the final reduction ordered.
4. [Arithmetic](core/src/pcm_helpers.rs) already uses SSAT #20 in the local PCM ELF. The paired build enables pcm-m33-dsp for both direct XIP and SRAM windows. Two signed 20-bit lanes exceed one word. Safer packed candidates include unpacking deltas and averaging the two stereo frames. For a packed ceiling mean, take the per-lane arithmetic half of XOR and subtract it from OR using independent halfword subtraction. Check opposite extremes and negative odd sums. This only saves work once per step.
5. For regular SPI service, trial H8-clocked fixed slots carrying posted writes or idle padding and returning the previous completed response full duplex. Use alternating DMA buffers, explicit available space and a response-valid flag. Preserve read barriers and bound added latency. Measure burst demand before fixing slot frequency. A 16-word slot every step needs 8.192 Mbit/s before gaps. For audio, trial PIO TX DREQ-paced DMA only if jitter warrants buffering. Guard against stale replay and account for added latency. HSTX would replace serialization already handled by PIO and leaves the transform untouched.

Peripheral reference [RP2350 datasheet](https://pip-assets.raspberrypi.com/categories/1214-rp2350/documents/RP-008373-DS-2-rp2350-datasheet.pdf).

## Variability with both workers fixed at 14 rows

### Wave address trace

Host run of the local ROMs using the batched core, 12 cycles per H8 instruction, 128,000 boot frames. Queue MIDI channel 1 note-ons for keys 48 through 75 in ascending order, velocity 100, on the startup sound. Run 32,000 more internal frames. Record the five read_wave arguments per row inside render_voice. Discard the first 3,200 steps after posting, retaining the preceding step for comparisons. All 28 rows met the live selection predicate throughout the remaining 12,800 steps. Rows 0–13 and 14–27 model the two cores. This measures addresses, not flash transactions or hardware timing.

| Per step | Individual bytes | Aligned 16-byte blocks |
|---|---:|---:|
| Distinct across all rows, mean | 139.24 | 48.59 |
| In both workers' sets, mean | 0.14 | 2.17 |
| New relative to each row's own previous set, summed mean | 15.81 | 0.99 |
| Same sum, 99th percentile | 21 | 4 |
| Same sum, peak | 25 | 7 |

### Rolling SRAM experiment

Build with `JV_PCM_WINDOW=1 cargo run -- --build-only` to enable [per-row windows](core/src/wave_window.rs). Leave the variable unset for direct XIP. Both use the PIO clock. Each row has a two-block sample ring indexed by block parity and a separate scale block. Full address tags cover jumps, reverse and bank changes. The 28 windows take 1,680 bytes with tags on the M33. A miss synchronously copies 16 bytes via XIP, with no DMA or speculative reads.

Replaying the trace through those tags gives 0.99 refills per step on average during sustain, 4 at p99 and 7 maximum. The 56-refill outlier was step zero only, with no rows selected by the live predicate. The all-row simulation filled 28 empty scale blocks and 28 sample blocks from one identical ROM block. Every subsequent step, including note attacks, needed at most seven refills. The windowed M33 build issues four word loads per refill, so the sustained trace averages 3.95 XIP word loads per step and peaks at 28. All 140 logical lookups still check tags. These are software copies, not measured flash bus transactions. The direct and windowed host builds produced identical stereo samples for 32,000 steps after the note-ons followed by 32,000 steps after the corresponding note-offs.

Share immutable blocks by passing the same SRAM pointer to both workers when already known to match. Measure lookup cost before introducing a global directory. Test cold starts, unison, unrelated patches and high pitches separately. A sustain trace gives no worst-case bound on simultaneous refills.

### Interrupt audit

In the local 400 MHz PCM ELF, SPI0, DMA IRQs and SysTick resolve to the default handler. Embassy RP 0.10 installs four peripheral handlers with distinct code. TIMER0_IRQ_0 has no scheduled alarm in the playback loop, PIO0_IRQ_0 has no FIFO waiter or PIO IRQ instruction, IO_IRQ_BANK0 has no armed GPIO wait, and SIO_IRQ_FIFO supports multicore control. Worker dispatch uses an atomic pointer. GP20 is an output to H8. Verify actual exception entry counts on the board before attributing any jitter to interrupts.

### Other timing variation

* A 28-slot cap still skips unselected rows. A fixed schedule requires the full mask and a fixed split. Check idle row writeback and H8 readback against the scalar implementation.
* Phase carry advances zero to four deltas. Direction, boundaries, key transitions and IRQ eligibility change control flow. Envelope paths depend on speed, state and the shared counter, so updates can coincide. Effect packing depends on magnitude. Source branches may compile to conditional instructions.
* Equal row counts leave unequal completion times. Measure worker durations separately from join wait, including SRAM contention, concurrent XIP reads and DMA traffic.
* The server drains due writes before checking FIFO demand. Up to 128 queued events plus a new packet can become eligible together. Reply polling, DMA rearming, FIFO faults and optional report printing also vary. Preserve event order and read barriers if moving transport to fixed slots.
* The H8 report counts steps that still have a FIFO deficit immediately after submission and the largest such deficit in frames. A deficit consumes reserve. A TX stall means the PIO actually ran dry. Once stalled the PIO clock stops until the next push, so FIFO level cannot measure the duration of an underrun.

## On-board windowed trial

Run `JV_PCM_SLOTS=28 JV_PCM_WINDOW=1 cargo run` for the full cap. The H8 leaves slot selection to the PCM build. With PIO pacing and the startup patch, a sequence of 3 to 7 simultaneous MIDI notes at velocity 40 produced 12 active tones without stalls, then 16 with sustained stalls and a five-frame FIFO deficit. The last reported count was 20 before the H8 timed out waiting for READY to fall. The same timeout occurred separately at the 12-slot cap. Its cause is unresolved.


## M33 implementation

The live PCM expands signed coefficient bytes into pairs of halfwords at RAM2 low-byte commit. Raw registers remain unchanged. The worker reads each phase’s three 12-bit weights in two words. SMULWB and SMULWT applied to a signed delta shifted left 14 give the exact product shifted right two. Pan and sends use the same instructions with the signed 20-bit sample shifted left 11 to retain the mixer rounding bit.

Reference, interpolation, gain and mix sums stay sign-extended until stored. The largest absolute unscaled reference contribution is 128 × 1024, and the interpolated one is at most 128 × 4095 / 4. Both fit signed 20 bits. Only the redundant operand conversions were removed. Each addition still saturates, since a positive increment at +524287 followed by a negative increment would produce a different result if combined. The high gain term and the mixer inputs still wrap to 20 bits before carry.

On-board trials used `JV_PCM_WINDOW=1 JV_PCM_SLOTS=16 cargo run` and the same five low-velocity chords. Counts are cumulative PIO TX stall observations, not CPU cycle measurements. The earlier packed read build recorded 46,463. The old DSP backend alone recorded 59,387, the updated voice path recorded 89,594, and adding signed mixing brought the count to 21,007. These are single runs under live scheduling. Do not infer per-instruction speedups from them.

At 14 slots the combined image ran the sequence twice. After 300 MIDI bytes the cumulative audio counters showed 4,726 backlogged steps, maximum deficit one frame, no TX stalls and no drops. H8 timing still showed lag during the heavier chords. Reproduce with `JV_PCM_SLOTS=14 JV_PCM_WINDOW=1 cargo run`. The build default remains 12 slots.
