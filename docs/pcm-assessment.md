# PCM optimization assessment at 400 MHz

The normal build now fixes the tested implementation and cap at 28 tones. Use `cargo run`. Old build switches in the historical trials below are retained only as experiment descriptions. The checkpoint is commit `53d2798`. Diagnostic picoem fixture and profiling controls remain available.

## Ordered mixer spans

**The hardware completed six 28-tone chords with zero I²S stalls or drops.** The [board log](../out/mix-board-28.log) confirms 28 active slots for each chord and all 252 MIDI bytes received without errors or drops. After the final release ended, the backlog counter reached 5,088 steps with a maximum deficit of one frame. The earlier progress count at the sixth chord boundary was 5,001. H8 timing still lagged, with a cumulative timestamp adjustment of 3,843 ms at 13,999 ms of emulated time.

The tested build uses `JV_PCM_WINDOW=1 JV_PCM_SLOTS=28 cargo run`, PCM at 400 MHz and H8 at 360 MHz. Send notes 48, 52, 55, 59, 62, 65 and 69 on channel 1 at velocity 40, hold for 1.5 seconds, release and wait 1.5 seconds, six times. This covers one startup patch and a short sequence. The source cap still defaults to 12. The connected pair has the 28-slot image installed.


The renderer now reduces consecutive slot spans and inserts effects explicitly at slots 16, 17, 20, 21, 22 and 27. Each sample and send retains its original rounding and saturation. The first eligible IRQ still wins, and the RAM1 snapshot remains immediately before the last voice.

| 28-tone capture, 1,024 steps | Before | Span mixer | Saved |
|---|---:|---:|---:|
| Sustain mean | 14,129.4 | 13,606.8 | 522.6 |
| Release at 1 s mean | 14,144.9 | 13,622.9 | 522.0 |
| Sustain min–max | 13,669–14,901 | 13,144–14,374 | |
| Release min–max | 13,676–15,032 | 13,149–14,508 | |

Both DAC checksums match the previous renderer. An independent host comparison checked output, full chip state and interrupt levels across 2,048 steps from randomised RAM1, RAM2 and delay RAM, varying the cap between zero and 28 and exercising saturated sums. Core tests passed with windowed, batched and default features.

Prefix mixing before the join was implemented and checked, but increased register spills in the compiled voice batch. The best overlap variant took 13,936 cycles over a 256-step trial. Explicit spans without overlap performed better. The [overlap prototype](../out/mixing-overlap.patch) stays in the ignored output directory. The main renderer still joins before reduction.

Nearby splits also lost time in the overlap build. With the same explicit spans and inline prefix reduction, 13/15 voices took 13,956 cycles, 12/16 took 14,304 and 14/14 took 14,716 in 256-step trials. The default remains 13/15.

## Release playback and pitch copies

The updated [24-tone board replay](../out/pitch-board-24.log) completed six chords with zero I²S stalls or drops and a final backlog of 20 steps, at most one frame. All 216 UART bytes arrived without errors or drops. The previous build logged 55,114 stall observations. These are single runs on the startup patch. H8 timing lag remains separate.

At one second after note-off, 13 of 24 voices were travelling backwards through ping-pong loops. The previous packed path handled only forward playback. Reading ascending bytes and reversing the word now handles both directions, with the full chip walk retained for endpoints, bank crossings and transient direction flags. The implementation mirrors the 20-bit address for carry and block tests. A 500,000-case comparison matched original samples, IRQ candidates and both voice state rows. Boundary tests cover both directions, reverse flags, turns and bank edges.

The live renderer now caches all 32 pitch words at RAM2 low-byte commit. Snapshot restoration replays those commits alongside pan and sends. Callers that directly edit chip state retain a fresh snapshot. Effects receive their one selected pitch instead of copying the 32-word array. Tests cover all 32 commits, effects pitch selection and reset.

| 24-tone capture | Mean cycles |
|---|---:|
| Original, 1 s after note-off | 15,750.4 |
| Effects pitch alone | 15,680.9 |
| Plus cached live pitch | 15,490.0 |
| Plus backwards packed reads | 12,697.4 |
| Combined, 0.5 s after note-off | 12,691.8 |
| Combined, early sustain | 12,674.3 |

Each run measured 1,024 steps at quantum 1. Output checksums match the baseline at sustain and 1 s release. The simulator still projects underruns because the mean exceeds 12,500 cycles. Hardware completed this trial without stalls, so simulator timing remains a comparison tool rather than a board deadline guarantee.

Reproduce release captures with `JV_PCM_CHORD_NOTES=6 JV_PCM_RELEASE_MS=1000 JV_PCM_PC=1 bench/picoem/run.sh 1024 1`. The fixture holds notes for 1.5 seconds, posts note-offs, runs H8 for the requested milliseconds and then freezes writes. This captures a release state, rather than replaying the entire live release.

## Earlier 24-tone hardware trial

The [24-tone board log](../out/tv-board-24.log) confirms that all six chords reached 24 active slots. The final report after all voices finished recorded **55,114 I²S TX stall observations**, 167,892 backlogged steps, a maximum deficit of five frames and zero failed FIFO pushes. The UART received all 216 bytes without errors or drops. H8 had advanced its timestamp offset by 3,765 ms by 15,499 ms of emulated time.

The stall count was unchanged from the note-on report to the note-off report for each chord. All increases fell between a note-off report and the next note-on report or the final idle report. The six increases were 11,934, 5,432, 4,869, 11,492, 8,495 and 12,892. These are periodic snapshots, so transition timing is approximate. The release tails are the next workload to profile. The frozen sustain in picoem misses this part of playback.

Use `JV_PCM_WINDOW=1 JV_PCM_SLOTS=24 cargo run` and the 20-tone procedure below with note 65 added. Each chord was held for 1.5 seconds followed by a 1.5-second gap. The 20-tone build remains the highest cap tested without stalls in this series.

## Fixed buffers on core 0

The [20-tone board replay](../out/tv-board-scratch.log) completed the same six chords with **zero I²S stalls and drops**. The final backlog count was 51 steps with a maximum deficit of one frame, compared with 91 steps in the prior run. These are single runs. All 180 MIDI bytes arrived without errors or drops. H8 timing remains a separate issue. Its cumulative timestamp adjustment reached 1,760 ms by 17,249 ms of emulated time.

| Tones | Previous mean | Fixed buffers mean | Fixed buffers min–max | First projected underrun |
|---|---:|---:|---:|---|
| 14 | 9,396.5 | 9,151.0 | 8,902–9,617 | none |
| 16 | 10,117.4 | 9,874.6 | 9,587–10,444 | none |
| 20 | 11,509.8 | 11,270.0 | 10,924–12,032 | none |
| 24 | 12,962.7 | 12,705.2 | 12,304–13,265 | 252 |
| 28 | 14,380.5 | 14,109.2 | 13,635–14,863 | 31 |

Each picoem run measured 1,024 steps at quantum 1. The output checksums match the previous build at all five caps. At 24 tones the mean still exceeds the 12,500-cycle budget by 205.2 cycles before live I/O. The benchmark skips the SPI server, so it only exercises the results change.

### Where core 0's stack goes

The [SPI server](../firmware/src/pcm_async.rs) owns a static 1,024-byte queue for 128 events. Its indices still reset on the reset command. The [batched renderer](../core/src/pcm.rs) keeps 560 bytes of voice results and a four-byte mask per emulator. Workers overwrite selected rows before ordered reduction. Only rows leaving the last rendered mask need clearing. A selection change without a chip step leaves that mask intact. A regression test covers finished and stolen voices, stale sends and IRQs, a no-step update and reset.

| Live windowed 20-slot release frame | Before | After |
|---|---:|---:|
| Entry and main | 32 | 32 |
| SPI server | 1,408 | 384 |
| Command including PCM update | 1,288 | 624 |
| Voice batch | 264 | 264 |
| Effects callback | 96 | 96 |
| Total bytes | 3,088 | 1,400 |

These disassembly estimates include saved registers on the normal effects path. Interrupts and error paths can add further nesting. Picoem's direct benchmark entry measured 1,264 bytes on core 0 and 360 on core 1 at 20 tones.

## Envelope table and 20 tones

**The PCM Pico sustained 20 active tones through six five-note chords.** The [board log](../out/tv-board-20.log) shows 91 backlogged steps, a maximum deficit of one frame, zero I²S TX stalls and zero drops. The UART received all 180 bytes without errors. This is a short startup-patch trial. The H8 still fell behind and advanced its scheduling offset by a cumulative 1,640 ms by 16,249 ms of emulated time. This correction moves future event timestamps forward when the H8 lags. The [H8 timing logic](../firmware/src/h8_io.rs) records that separately from PCM FIFO stalls.

The board ran `JV_PCM_WINDOW=1 JV_PCM_SLOTS=20 cargo run` with the clocks and procedure below, adding MIDI note 62 to each chord. The default cap remains 12. The [20-tone timeline](../out/pcm-timeline-20.html) is a separate simulator trace.

| Tones | Mean before table | Mean with table | With table min–max | First projected underrun with table |
|---|---:|---:|---:|---|
| 14 | 10,796.0 | 9,396.5 | 9,152–9,861 | none |
| 16 | 11,671.2 | 10,117.4 | 9,835–10,682 | none |
| 20 | 13,343.2 | 11,509.8 | 11,149–12,287 | none |
| 24 | — | 12,962.7 | 12,549–13,536 | 110 |
| 28 | 16,830.0 | 14,380.5 | 13,906–15,137 | 27 |

Each run measured 1,024 sustain steps at quantum 1. At 20 tones this saved 1,833.4 cycles per step. The original build projected an underrun at step 55. A separate replay used the pre-table host core to check both DAC words and the selected mask at each step. At 24 tones the mean is still 463 cycles above the deadline, at 28 it is 1,881 cycles above, before live I/O.

The [implemented decoder](../core/src/pcm_helpers.rs) packs the counter shift, arithmetic shift, ramp flag, scaled increment and level-write mask into one 32-bit word for each of 256 speeds. It is 1,024 bytes in SRAM. Groups 0–A ramp by a fixed amount. Groups B–F scale the distance to the target. C–F gate writes independently of gain updates. The M33 compiler inlined the three roles and the live voice batch occupies 3,852 bytes. The original prototype used a different word layout.

An isolated comparison checked the original and new helper's level and gain for 37,748,736 cases. It covered all speeds, all 4,096 relevant counter phases, both activity states, all three roles and six levels per speed/phase pair including target crossings, with varied targets. The unit tests cover crossing, rounding, high-bit masking, inactive filter setup and deferred writes.

## Dedicated stacks on the PCM Pico

**The board kept up with 16 tones in both runs.** After the waveform changes, moving the two stacks to SRAM8 and SRAM9 reduced the number of steps that left the I²S FIFO behind by one frame. The counter measures backlog after submission. It does not measure cycles saved.

| Stack placement | Backlogged steps | Maximum deficit | TX stalls | Drops |
|---|---:|---:|---:|---:|
| Striped SRAM, before | 2,034 | 1 | 0 | 0 |
| Separate banks, after | 278 | 1 | 0 | 0 |

One run per build on the same pair, H8 at 360 MHz and PCM at 400 MHz. Use `JV_PCM_WINDOW=1 JV_PCM_SLOTS=16 cargo run`. After MIDI ready, send channel 1 notes 48, 52, 55 and 59 at velocity 40 together, hold for 1.5 seconds, send note-offs with velocity zero, then wait 1.5 seconds. Repeat six times in total. Both runs received 144 MIDI bytes with zero UART errors or drops and reached 16 active slots. The live H8 still reported occasional timing lag. The [before](../out/stack-board-before.log) and [after](../out/stack-board-after.log) logs are local. Code alignment and event timing can affect this comparison. The result does not isolate the cost of bus collisions.

The [PCM linker script](../firmware/pcm-ram-memory.x) gives core 0 a descending stack from 0x20081000 down to 0x20080000 and core 1 from 0x20082000 down to 0x20081000. The [loader](../firmware/src/pcm_boot.rs) checks the new initial SP. Both stacks stay outside the SWD payload. Cortex-M-RT sets MSPLIM on reset and Embassy sets it on core 1 startup. The [worker setup](../firmware/src/pcm_dual.rs) initializes its NOLOAD storage before launch.

The live windowed release disassembly accounts for 3,096 bytes along core 0's normal effects path. The entry frames use 32 bytes, server 1,408, command handling 1,288, voice rendering 272 and effects 96. That leaves about 1,000 bytes for additional nesting. Interrupts and error paths may exceed this static estimate. The stacks are separate but some data still crosses cores, including the job and pitch snapshot on the core 0 stack.

The [simulator harness](../bench/picoem/src/main.rs) now checks the vector and linked bounds, samples SP after each render quantum and uses free main SRAM for its idle instruction. A one-cycle quantum covers each instruction. Direct entry skips live startup, the SPI queue and I²S service, so these depths apply only to the benchmark.

| Tones | Peak bytes, core 0 / 1 | Mean cycles | Min–max | First projected underrun |
|---|---:|---:|---:|---|
| 14 | 2,064 / 392 | 10,796.0 | 10,573–11,309 | none |
| 16 | 2,064 / 392 | 11,671.2 | 11,422–12,306 | none |
| 28 | 1,696 / 392 | 16,830.0 | 16,398–17,659 | 12 |

All three 1,024-step output checksums matched the preceding waveform build. Picoem omits dual-core bank arbitration. A control replay of the same new ELF with the former simulated stack tops (0x20080000 and 0x20070000) gave identical mean, minimum and maximum cycles at 14 and 16 tones. The small simulated slowdown versus the previous build came from rebuilding the guest, which also moved the voice batch by four bytes.

## Waveform addressing before stack relocation

The slowest of 1,024 measured steps at 16 tones left 282 cycles of the 12,500-cycle budget in picoem. The live cap defaults to 12.

| Tones | Previous mean | New mean | New min–max | First projected underrun, before → after |
|---:|---:|---:|---:|---|
| 14 | 11,995.1 | 10,717.0 | 10,495–11,234 | none → none |
| 16 | 13,032.9 | 11,583.9 | 11,331–12,218 | 90 → none |
| 28 | 19,244.9 | 16,807.5 | 16,373–17,648 | 8 → 12 |

The new build saves 2,437.4 elapsed cycles per step at 28 tones (12.7%). Both DAC words and the selection mask matched the native reference throughout. Output checksums matched the previous build at all three caps. A separate host comparison against the previous voice function checked the mix, IRQ candidate and both RAM rows for 500,000 randomised cases, including addresses near loop and bank boundaries, with direct and windowed reads.

Adding the experimental envelope table to this build in isolation gave **14,521.2 cycles** at 28 tones (14,019–15,293, first projected underrun at step 25). That leaves another 2,021.2 cycles to save on average before live I/O. This was the earlier prototype. The integrated version is measured above.

## What was measured

The [picoem benchmark](../bench/picoem/run.sh) boots the native H8 with the local ROMs, plays notes at velocity 40, then freezes register traffic 8,192 DAC samples after posting the chord. Four notes supply sixteen active tones. The new seven-note fixture adds MIDI 62, 65 and 69 and asserts that all 28 tones are active at capture. A cap of 28 on the four-note fixture only exercises sixteen. The fourteen-slot run uses the fresh selection state of the snapshot, without historical note ages.

I found a flaw in the earlier benchmark. The guest and reference restored chip state without rebuilding the separate live renderer's routing cache. That zeroed the new pan and send contributions. Residual audio from the captured accumulators and delay memory was still present. The earlier comparison of 4,096 output pairs at three caps produced identical audio across those caps. That agreement could not validate routing. Both sides now replay the routing register commits and preserve the bus latches. At full polyphony the host also checks samples and full chip state against the path that takes coefficients directly from RAM2.

All results below use one-cycle scheduling, 16 warm-up steps, the SRAM waveform windows, M33 DSP, and the existing effects overlap. The audio period is 12,500 cycles. The timing runs exclude phase markers. Minima, maxima and projected FIFO exhaustion apply to the captured sustain only. They omit ongoing H8 writes, SPI service, real PIO submission and hardware contention. The simulator counts the small benchmark report overhead.

The following envelope comparison and CPU breakdown use the baseline before the waveform changes.

| Active tones | Baseline mean | Baseline min–max | Table mean | Table min–max | First projected underrun, baseline → table |
|---:|---:|---:|---:|---:|---|
| 14 | 11,995.1 | 11,425–13,291 | 10,657.8 | 10,026–11,912 | none → none |
| 16 | 13,032.9 | 12,382–14,382 | 11,541.1 | 10,811–12,863 | 90 → none |
| 28 | 19,244.9 | 18,118–21,141 | 16,706.6 | 15,499–18,531 | 8 → 12 |

Each row covers 1,024 measured steps. The prototype was built in an isolated checkout of the working files. The host reference for these longer trials used the original core. Both DAC words and the selection mask matched at every step. This covers one startup patch and a short sustain. Attacks, releases, changing register traffic, unusual envelope speeds and clipping cases still need separate coverage before adoption. The main checkout now uses the revised table described above.

## Where the cycles go

At 28 tones, core 0 renders thirteen rows after effects and core 1 renders fifteen. The following numbers come from host observation of each core's PC and cycle counter in the uninstrumented image. Entries are exclusive, so a callee's cycles appear in its own row. The columns run concurrently.

| Symbol or group | Core 0 cycles/step | Core 1 cycles/step |
|---|---:|---:|
| Voice batch, including inlined voice arithmetic | 9,987 | 11,496 |
| Envelope helper `calc_tv` | 3,573 | 4,100 |
| Window refill body | 15 | 19 |
| Effects closure | 1,520 | 0 |
| Step setup, dispatch, join and ordered mix in `pcm_update_impl` | 3,786 | 0 |
| Benchmark loop, including selection and reporting | 364 | 0 |
| Worker loop, including polling | 0 | 3,461 |
| Copy helpers | 0 | 169 |

The voice batch, envelope helper and refills alone consume **29,191 core cycles** across the cores, around **1,043 per tone**. Perfect scheduling gives only 25,000 core cycles before paying for anything else. The new waveform path brings those same three groups to 24,743 combined cycles. Even with perfect scheduling that leaves just 257 cycles for all effects, setup, mixing and I/O.

A separate [phase trace](../out/pcm-timeline-full.html) over 128 instrumented steps shows where the idle periods fall. Preparation averaged 1,506 cycles, effects 1,523, core 0 voices 13,651, join wait 767, mixing 1,914 and reporting 64. Core 1 spent 15,691 cycles on voices and 3,735 outside them. The join wait is time that core 1 is already working. Moving more tones to it would increase that wait. Preparation and mixing are better candidates for overlap. These figures include marker overhead.

With those approximate fixed costs, keeping the same division gives core 1 about `(12500 - 1506 - 1914 - 64) / 15 = 601` cycles per tone and core 0 about `(12500 - 1506 - 1523 - 1914 - 64) / 13 = 576`. These are planning targets with no allowance for live I/O. As the voice loop gets cheaper, revisit the split.

## What changed the timing

These shorter controlled trials used the same seven-note fixture and 256 measured steps. The checksum of both output words over the interval was identical in all variants. Only the table candidate was taken through the longer independent comparison above.

| Isolated change | Mean cycles | Change from baseline |
|---|---:|---:|
| Baseline | 19,266.8 | — |
| Force the whole voice into a separate function | 19,980.4 | +713.6 |
| Move just the boundary sample walk to a separate function | 19,340.4 | +73.6 |
| Force inline the original `calc_tv` | 17,778.6 | −1,488.2 |
| Precompute envelope speed fields, compiler chose to inline | 16,722.9 | −2,543.9 |
| Table plus separate whole voice function | 17,422.8 | −1,844.0 |
| Table plus separate boundary walk | 17,122.5 | −2,144.3 |

The [prototype patch](../out/envelope-table.patch) computes one word per speed at compile time. Bits 0–3 hold the mode, bits 4–7 the shift, and bits 9 upward the unsigned ramp magnitude before the sign adjustment. The target, current level, counter-dependent nibble, write cadence, active flag, crossing and distinct volume rules remain dynamic. It preserves the integer algorithm. The analogous idea in the presentation is designing a cheap index and doing the expensive invariant work when constructing the table.

There are 84 calls to [calc_tv](../core/src/pcm_helpers.rs) per full step in the original compiled image. Its prologue saves eight registers. Inlining also makes the three constant envelope roles visible to the optimizer. In the table build the standalone symbol disappears. The fair comparison to forced inlining alone is about 1,056 further cycles per step. That difference includes changes in layout and register allocation. Charging the entire improvement to faster arithmetic would be misleading.

## Instruction choice and data locality

### Waveform addressing

In the baseline, 22.72 of 28 rows per step used a packed word load (81.2%). Starting at offsets 13–15 forced a full address walk even on forward playback. The [window cache](../core/src/wave_window.rs) now combines the last word of one tagged line and the first word of the next for these offsets. This works across either parity without changing the 1,680-byte allocation. The [voice renderer](../core/src/pcm.rs) checks distance to the endpoint modulo 20 bits. It keeps the general walk for possible turns, reverse playback, reads spanning a bank boundary and unmapped ROM.

Both direct and windowed paths now defer the scale lookup until a tap needs another block or the chip must latch a new scale. The saved direction before a turn determines which scale to fetch. At offset 12 a four-step carry can update the scale even though all taps used the previous one. Regression tests cover this, key-on, both line parities, short loops, ping-pong endpoints and wrapping.

The M33 voice batch grew from 2,924 to 3,052 bytes and its local stack reservation from 228 to 236 bytes. Explicit SP-relative loads and stores across both workers fell from 3,685 to 2,721 per step at 28 tones. This stack traffic motivated the board experiment above.

Only 1.12 calls to the refill body occurred per step in the baseline sustain. At 16 bytes per call this is about 0.57 MB/s of logical copies at 32 kHz. The modeled body cost was just 35 combined cycles. The tag checks, address generation and fallback are outside that figure. A software refill need not correspond to a physical flash transaction. Picoem assigns XIP reads cache-hit latency in this path, so hardware misses could change the ranking substantially.

### Shorten live ranges before adding assembly

In the baseline ELF, `PcmVoiceBatch::render` is 2,924 bytes. Its prologue saves nine registers and reserves another 228 bytes. Across both cores it executes roughly 14,932 instructions per step excluding callees. Of those, 3,685 are explicit SP-relative loads and stores, about 132 per tone. They account for roughly 7,481 combined modeled cycles. This count includes stack locals and argument traffic. It is an upper bound on opportunities in those instructions, and some of the underlying data accesses are necessary. It excludes pushes, pops and accesses through other base registers.

The slow path carries address, loop direction, scale-selection flags, samples and next-state results into a common continuation. Splitting it into a separate function by itself lost time in the trial. A better test is to consume packed deltas and old scale locally, returning only updated state and the interpolated sample. Compare cycle counts alongside SP accesses and code size. A shorter instruction stream can still lose through extra memory traffic.

The current M33 code already uses `SXTB`, `SBFX` and arithmetic shifts to unpack deltas, seven `SMULWB/SMULWT` instructions for the three interpolation products and four route products, and `SSAT #20` for clipping. [The helper definitions](../core/src/pcm_helpers.rs) show the scaling. Keep the per-tap rounding and saturation. A dual halfword dot product would combine terms too early. The filter has five ordinary multiplies and the two gain stages another four. Inspect multiply/shift dependencies and independent loads before hand scheduling them. The transcript's Hazard3 cycle rules do not establish M33 timings.

### Eliminate repeated setup and reduction work

The fixed buffers remove the repeated result initialization. The strided gather of the 32 pitch words from RAM2 remains. The effects context also owns a pitch array by value although it needs one indexed pitch. Pass that single value and measure whether LLVM already removed the copy. A live pitch mirror updated at register commit could remove the gather if all writers, resets and fixture restoration maintain it. The routing bug illustrates the failure mode.

A stronger scheduling experiment is to let core 0 reduce its consecutive prefix while core 1 is still rendering. First replace the per-slot switch with ordered spans separated by effects at 16, 17, 20, 21, 22 and 27. Preserve the pre-last-voice RAM1 snapshot and the first eligible IRQ. Core 0 can consume its own outputs in order, then join and continue with core 1's rows. This may also remove part of the temporary result array. At most the measured join interval can be hidden by overlap alone. Separate partial sums would change clipping.

## Hardware opportunities

| Resource | Fit for this renderer | First useful measurement |
|---|---|---|
| Dedicated SRAM8 and SRAM9 | Both now hold stacks. Moving code to these banks would displace one or both stacks. Sharing one copy of a hot function between both cores may concentrate fetch contention. | Compare against the dedicated-stack run above. Measure contested accesses on hardware. The envelope-table batch was 4,212 bytes, too large for one bank. |
| Two interpolators per core | Possible narrow use for fixed shift/mask/address formation, especially a recurring table offset. A JV tone has one phase update per step and its own pitch, bank and loop rules. Reprogramming accumulators for each tone competes with a few CPU shifts, masks and additions. Hardware blend cannot supply three independently clipped signed delta contributions. | Time a complete per-tone sequence including register setup and readback. Leave configuration fixed across tones. Reject a comparison measuring only the POP read. |
| DMA and XIP streaming | Consider batched prefetch only if high-pitch or cold workloads show costly XIP misses. Each voice needs an irregular short run, often already resident. Do not schedule one transfer for every logical lookup. | Count misses and contested reads under unison, unrelated waves, attacks and high pitch. Compare prefetch with synchronous refill including setup, ownership and late completions. |
| Spare PIO state machines | Useful for deterministic bit streams and handshakes. A PIO pointer generator plus DMA lookup adds FIFO and bus transactions to the existing SRAM lookup. PIO priority selects outputs, whereas our mixer adds and clips them. The current PIO I²S serializer already provides hardware pacing. | Only prototype a helper with a concrete input/output word count and measured CPU cost to beat. Use DREQ or explicit consumption flags for variable latency. |
| DMA-paced audio, HSTX and PWM | DMA might reduce FIFO-service jitter on the live board. Changing the serializer cannot recover thousands of voice cycles. Larger buffers consume latency and complicate timed register boundaries. | Compare TX stalls and late register events separately from the unpaced renderer benchmark. |
| FPU, alternate CPU architecture and bus priority | Fixed-width overflow, sign extension, chip rounding and saturation favor the existing integer path. A port would need equivalent DSP operations and a new timing baseline. Priority can move a stall to the other worker. | Inspect actual arbiter counters and silicon errata before relying on priority. Keep the handshake correct with occasional delays. |

For silicon experiments use the Raspberry Pi SDK's [SRAM address map](https://github.com/raspberrypi/pico-sdk/blob/master/src/rp2350/hardware_regs/include/hardware/regs/addressmap.h), [BUSCTRL event selectors](https://github.com/raspberrypi/pico-sdk/blob/master/src/rp2350/hardware_regs/include/hardware/regs/busctrl.h), [XIP access and hit counters](https://github.com/raspberrypi/pico-sdk/blob/master/src/rp2350/hardware_regs/include/hardware/regs/xip.h) and [interpolator configuration](https://github.com/raspberrypi/pico-sdk/blob/master/src/rp2_common/hardware_interp/include/hardware/interp.h). Rotate SRAM bank access and contested-access counters across identical runs. Use deltas over a fixed number of frames and pair them with per-core DWT timing. The present simulator does not reproduce dual-core SRAM arbitration.

## Reproducing the measurements

Run the following from the repository root with the local ROMs. Use `JV_PCM_CHORD_NOTES` to select four through seven notes. Four runs both 14 and 16 slots. Larger chords run at their full active count. The last command captures phase markers separately.

```sh
bench/picoem/run.sh 1024 1
JV_PCM_CHORD_NOTES=5 bench/picoem/run.sh 1024 1
JV_PCM_FULL_CHORD=1 JV_PCM_PC=1 bench/picoem/run.sh 1024 1
JV_PCM_CHORD_NOTES=5 JV_PCM_TRACE=1 bench/picoem/run.sh 128 1
```

The PC profiler requires quantum 1. It records the instruction address before each simulator step and attributes the change in each core's cycle count to that address. Conditional instructions can be skipped by the simulated CPU, so PC visits are a measure of instruction issue locations. The SP count is based on disassembled operands. Keep the matching `out/pcm-pc.elf`, `out/pcm-pc.dis` and `out/pcm-pc-28.csv` together. Run `python3 bench/picoem/pc_summary.py 1024 28` to regenerate the symbol summary from those files. Rebuilds can move addresses. For this particular baseline, the packed word load was at 0x20048ab8 and the refill entry at 0x200492ec.

The earlier prototype patch and measurement logs are local files in the ignored output directory. The current decoder and benchmark are in the source tree.
