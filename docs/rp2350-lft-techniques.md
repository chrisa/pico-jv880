# RP2350 techniques from Linus Åkesson's demos

Recorded on 28 December 2026 as a reference for PCM-emulation optimization.

This document brings together a concise technical inventory of the Kaleidoscopico web article and detailed notes from the presentation transcript supplied in this conversation. The presentation notes follow its chapters and preserve its numerical examples, causal explanations, unsuccessful hypothesis and eventual fix. The final section contains our own interpretation for pico-jv880. Proposed applications there have not been benchmarked merely by being listed here.

The two demos have different video and audio architectures. Their clocks, sample rates, output precision, memory allocation and synthesis workloads must be kept separate. Neither is a benchmark of JV-880 emulation.

## Sources and attribution

- Linus Åkesson, [Kaleidoscopico technical article](https://www.linusakesson.net/scene/kaleidoscopico/index.php), read on 28 December 2026. Section names below refer to the author's headings. The web article is summarized, rather than reproduced.
- User-supplied presentation transcript, approximately 00:01–54:48, discussing **Sum Ergo Demonstro**. No video URL was supplied for this presentation. Timestamps refer to that transcript. Automatic-transcription errors such as “risk 5,” “weight state,” “pallet,” and “berrycentric” are normalized to RISC-V, wait state, palette, and barycentric where the intended term is clear.
- Local implementation references are linked in the final section. Those observations describe this checkout, rather than claims made by Åkesson.

No music, soundtrack, score or instrument recording is included. Audio sections describe the synthesis and output machinery.

## Kaleidoscopico article inventory

Technical inventory from the [article](https://www.linusakesson.net/scene/kaleidoscopico/index.php). Its diagrams and listings remain useful companion references.

- Platform. Pico 2, RISC-V, approximately 17,000 assembly lines.
- Timing. 130 MHz system, 65 MHz VGA, 1024×768/60 physical, 512×384 logical.
- Video. Three pixel state machines, fourth timing/border. PWM horizontal sync, PIO vertical sync.
- Palette. Four-bit pixels, six colors, transparent/repeat/escape commands. Computed PIO jumps, bit-reversed paired colors, bit-15 enable.
- Streaming. 65 DMA words/line for scrolling. Empty FIFO at CPU/DMA handover. Aligned rings provide tiling.
- Copper. Two independent wait/store streams.
- Audio. 48.363 kHz, 2,688-cycle PWM. Twelve channels, four phase-modulation operators/channel, resonant filters, stereo main/delay sends.
- Arithmetic. 16.16, residual feedback, unrolled operators, 512-halfword sine table.
- Control. Frame-rate playback, twelve run-length-encoded event streams, separate instruments.
- Memory. Dedicated 4 KiB banks for hot code/globals. Global pointer spans their boundary.
- Framework. Prepare/main/normal-blanking/fade-blanking callbacks. Preparation overlaps preceding fade. Explicit ownership/inheritance.
- Greetings. Lempel–Ziv assets, copper scrolling, interpolator rotozoom, scheduled dependencies.
- Landscape. Interpolator raymarching, separately dithered packed pixels. DMA-checksum randomness through PIO backpressure.

## Presentation notes, chapter 1, introduction, 00:01–01:49

The talk presents selected implementation details of Sum Ergo Demonstro on a Pico 2 with an RP2350. It concentrates on low-level hardware use and identifies two main contributions.

1. Layered graphics generated through PIO and delivered to the digital-video HSTX peripheral, including the discovery and repair of a timing problem.
2. An interpolator configuration that turns a triangle coverage test into a single output-value comparison.

Between these topics, the speaker examines a compact RISC-V routine for converting accumulated image counters into logarithmic brightness indices. The talk moves from system architecture through signal generation to individual instruction sequences and arithmetic.

## Presentation notes, chapter 2, architecture, 01:50–05:43

### Resources and memory placement

The system has two active CPU cores and 520 KiB of SRAM. The talk divides that into a 512 KiB main region and two 4 KiB banks with dedicated bus interfaces. External flash supplies program storage through a cache. SRAM accesses do not go through that cache.

The other resources discussed are sixteen DMA channels, PWM, three PIO blocks, HSTX, timers, interrupt control and clock generators. Each PIO block contains four state machines. The demo uses the RISC-V cores, with a nominal rated frequency of 150 MHz stated in the talk.

Core 0 computes the visual effects. Its approximately 300 KiB codebase executes through flash/XIP and its cache. Core 1 handles functions closely coupled to signal timing. Its recurring scanline loop executes from one dedicated SRAM bank. Keeping unrelated accesses away from that bank isolates its instruction fetches from other system traffic.

The second dedicated bank is used later for the digital-video scanline buffer. This gives critical code fetches and critical buffer traffic separate bus resources. Main SRAM still holds shared data such as palettes, and its accesses can contend.

### Why the later demo uses sampled audio

In the earlier architecture described by the speaker, core 1 sets up video hardware at the start of a line and uses the remainder for real-time FM synthesis. In the later demo, core 1 participates throughout the line. That leaves too little time for the same synth engine, so it mixes eight sampled channels instead.

The sample data occupies 64 KiB of RAM. Audio is calculated once per video line, at approximately 31,500 samples/second. PWM runs at twice that rate, approximately 63 kHz, and each computed sample is emitted twice. The higher carrier moves PWM noise further above the audio band. In this setup the trade-off reduces output resolution from thirteen bits to twelve.

These figures belong to the presentation's later demo. They must not be substituted for the Kaleidoscopico article's FM-synthesis figures.

## Presentation notes, chapter 3, pixel composition, 05:44–18:20

### Framebuffer capacity motivates layered representations

The physical digital-video resolution is 640×480, or 307,200 pixels. A sixteen-bit framebuffer would consume 614,400 bytes, already larger than available SRAM. An eight-bit indexed framebuffer consumes 307,200 bytes. One fits, but two for conventional front/back buffering do not.

At 320×240 and one byte per pixel, each framebuffer takes 76,800 bytes. Two consume 153,600 bytes, leaving space for other data. Many effects therefore use lower-resolution buffers, while text, outlines and other layers retain physical-pixel detail. Composition must combine layers with independently chosen resolutions.

The numbers above are exact arithmetic for the geometries in the transcript. The speaker rounds these to roughly 600, 300 and 75 kilobytes.

### PIO output priority as a graphics compositor

For analog VGA, digital pins feed resistor networks that produce the red, green and blue voltages. A PIO state machine can consume a DMA pixel stream and update those pins with precise timing.

Several state machines may drive overlapping output bits. Higher-numbered machines take priority. A layer can stop driving its outputs to expose the layer below. Thus the pin-output arbitration itself can perform transparency and layer selection.

The earlier design uses four bits per color component, making twelve output bits in total. Its limited per-layer palette is implemented through PIO instruction dispatch, as outlined in the article inventory. The important general mechanism is that output-enable and priority can implement composition without the CPU calculating a final pixel for every layer.

### Why HSTX needs a different arrangement

The digital-video path carries three serial streams with ten-bit encoded units representing intensities or synchronization. HSTX performs the bit encoding and serialization and has an input buffer. Software supplies final pixels and synchronization commands, using DMA.

HSTX accepts a single combined stream. It does not provide the PIO state machines' output-priority compositor. Separately collecting each state's RX stream would also lose that compositor, since those streams are independent of the shared output arbitration.

One conceivable workaround is to drive GPIO pins and read the combined result back. The speaker had used that kind of arrangement on another microcontroller. It ties up pins and allows external circuitry to interfere.

### DEBUG_PADOUT exposes the combined result internally

The PIO register named `DBG_PADOUT` in hardware documentation, referred to as “debug pad out” in the transcript, exposes the output values currently produced by the PIO block. The speaker found it in the register reference.

This allows software or DMA to read the combined output after state-machine priority selection without routing the PIO output to physical pads. The corresponding physical pins can serve unrelated functions.

The data can now be a full word. It need not represent a final RGB color. The demo makes it a pointer to a palette entry in RAM. Each layer can form pointers into a different palette, with a different number of index bits. The selected pointer is then dereferenced and its color forwarded toward HSTX.

The separation is useful because the PIO does bit assembly, output enable and arbitration, while an ordinary memory read does the palette lookup.

### Building palette pointers inside the PIO

The example state-machine program consumes four index bits per pixel.

For zero, it prepares a zero output and follows a path padded to match the ordinary pixel path. For a nonzero index, it starts from a constant prefix in Y and concatenates the index into the low bits of ISR. It then emits ISR as the shared output value. Program wrapping supplies an implicit branch.

Both paths require five PIO cycles per pixel in the first design. Transparency has a fixed timing cost, rather than a data-dependent one.

Palette entries are padded to thirty-two bits and require word-aligned pointers. Instead of adding an instruction to append two zero bits, the state machine maps its thirty-two output bits beginning at pin position two. The mapping rotates the two most significant bits around into positions zero and one. The prefix is chosen with those bits zero, so this performs the required left shift without another instruction.

The output-enable selector is then assigned to bit 29 of the assembled value. SRAM pointers beginning in the `0x20000000` region have that bit set. Nonzero palette pointers consequently enable their own output. The zero value disables output and exposes lower-priority layers. No separate enable bit needs to be maintained.

A state machine can also modify only selected output bits. It can therefore change part of a palette address supplied by a lower layer, implementing particular blending or translucency effects through palette selection.

### DMA ring addressing makes repeated graphics cheap

A naturally aligned tile with a power-of-two width can be read using the DMA ring feature. Low address bits wrap while the higher address bits retain the selected tile row. Horizontal repetition no longer requires storing a full-width repeated bitmap.

Each PIO layer can have its own pixel rate, palette address and DMA source. A full-screen composition can therefore use several small repeating resources instead of several full-size framebuffers.

## Presentation notes, chapter 4, rasterlines, 18:21–29:06

### Chained DMA is one possible palette-lookup engine

A timer-paced channel could sample the composed pointer from the PIO output register. Writing that pointer to a trigger alias of a second channel could cause the second channel to copy the palette entry into HSTX.

This would leave both CPU cores available for other computation. The speaker instead uses core 1 to perform the lookups because of the scanline scheduling requirements described next. The choice is evaluated in terms of the whole machine's workload and bus traffic.

### Vertical and horizontal splits

Horizontal blanking provides enough time to reconfigure the upcoming line's PIO and DMA settings. This makes vertical bands with different buffers, palettes and resolutions straightforward. Repeating one source line supplies vertical upscaling. A layer occupying only a vertical subregion need not store transparent pixels for the rest of the frame.

A fifth visible region can appear despite there being four state machines by changing the configuration partway through a line. That region is a separate horizontal segment, bounded by vertical and horizontal splits. It does not introduce a fifth independently transparent state-machine layer.

Changing all required registers takes hundreds of cycles. It cannot be done between adjacent pixels that arrive every five cycles.

### A scanline buffer converts slack into reconfiguration time

The demo reserves 640 thirty-two-bit words, 2,560 bytes, in the other dedicated SRAM bank. This buffer holds one line of final colors.

During blanking, the system configures the first segment and begins filling the buffer. HSTX DMA begins consuming it later, after the producer has accumulated a lead. At a horizontal split, production pauses while registers are reconfigured, while HSTX continues consuming already-produced colors.

If production and consumption have equal average rates, every reconfiguration spends some of that initial lead. The speaker's timing permits setup at line start and one additional split in this case.

With the producer running faster, its lead grows during productive segments. That accumulated slack can fund further splits. Their placement still matters. Several early splits packed together can consume the lead before it has been replenished.

The star example uses this to move a small detailed region horizontally over an otherwise continuous background. Lower layers are configured to continue seamlessly across segment boundaries.

### Core 1 performs useful work while it waits

Core 1 alternates register setup with waiting for a segment to finish. Segment sizes range from a full line to a single pixel. That variability makes arbitrary unrelated computation difficult to schedule safely in the gaps.

Palette lookup is naturally proportional to segment length, so it is an appropriate job for those gaps. Core 1 reads a composed pointer, loads the palette color, stores it in the scanline buffer, advances the output pointer and repeats.

### Load dependencies and instruction scheduling

A straightforward loop contains five instructions per pixel, but needs six cycles on Hazard3 because it uses the loaded pointer immediately. The load-to-use dependency inserts a cycle.

The speaker distinguishes this from loading a color and immediately storing that value. That load/store sequence does not suffer the same penalty in the demonstrated pipeline.

Reordering independent instructions can fill the delay. Another optimization unrolls the loop over two pixels. Memory operands use constant offsets, so the pointer update and loop branch can be shared across the two pixels. This lowers the average to four instructions per pixel. Leaving one load-use delay brings the iteration time to the desired five cycles/pixel.

Odd-length segments require entering the unrolled loop at the appropriate half. This detail is part of making unrolling work for arbitrary segment boundaries.

### Keep the preceding lookup result in a register

Regular high-priority palette reads interfere with core 0's accesses to shared SRAM. In flat-color runs, and especially with low-resolution pixels repeated at physical resolution, many of these reads retrieve the same value.

The two unrolled halves use different registers for their pointer values. Each half can compare the current pointer to the preceding pointer. If they match, the previously loaded color remains valid and the palette read can be skipped.

The demonstrated paths are balanced. A taken forward branch costs two cycles. An untaken branch plus the load costs one cycle each. Reordering the remaining instructions avoids the unwanted load-use stall.

For a horizontally doubled layer, every other physical pixel repeats the same logical pixel. The optimization can halve its palette traffic. The gain is reduced contention for the other core, even when this core's own cycles per emitted pixel remain unchanged.

## Presentation notes, chapter 5, the jitter bug, 29:07–39:12

### Symptoms

Initially, core 1 reads one composed pixel every five cycles and the picture is stable. The speaker then increases the CPU frequency while retaining the video clock. At some clock ratios, the right side of the picture flickers.

A delayed read shifts the timing relative to the PIO stream. Further delays accumulate, eventually causing missed pixels. Frame-to-frame variation in those delays becomes visible jitter.

At twice the original operating rate, the image becomes stable again. The frequency quoted is 252 MHz. That initially appears to be an acceptable workaround. Later, unrelated core 0 traffic to another PIO makes the jitter return.

### Plausible explanation that turned out to be wrong

The first theory was that another transaction on the shared peripheral path might already be in progress when core 1 requested its PIO read. Priority cannot preempt an in-progress transaction. If HSTX writes inserted wait states, certain relative clock phases might delay the read.

Integer clock ratios could line up the accesses so those delays fit into gaps. Noninteger ratios could repeatedly move them into conflict. This seemed to explain the observations.

The speaker then rejects that theory. The HSTX write register in question accepts DMA writes without those assumed wait states. The proposed mechanism was inconsistent with the documented peripheral behavior.

This distinction matters. The account is a debugging history, and the first explanation should not be recorded as the established hardware behavior.

### Actual explanation attributed to RP2350-E27

The transcript identifies an erratum involving miswired bus-priority signals, described as erratum 27. The intended priority for core 1 works on SRAM but does not produce the corresponding peripheral-bus priority. The speaker reports that core 0 instead gets the higher peripheral priority, leaving core 1 and DMA lower.

This explains why core 0 talking to another PIO can disturb core 1's precisely timed PIO reads. It also explains why a favorable frequency ratio can hide the problem without restoring the assumed timing guarantee.

This document preserves the transcript's description. The exact affected silicon revisions and current erratum wording have not been independently established here. Any implementation relying on priorities should check the applicable RP2350 datasheet and errata.

### Repair the protocol so delays do not accumulate

The solution retains the fast producer, dedicated banks and useful priority settings, but removes the dependency on perfectly periodic CPU reads.

Each PIO state machine prepares its next output in ISR and waits for a designated PIO IRQ flag. Core 1 acknowledges consumption by setting the flag. The PIO wait consumes and clears that signal, then emits the prepared output and continues preparing the next value.

The IRQ is being used as a hardware handshake. It does not mean taking a CPU interrupt on every pixel.

If the flag is already set, the PIO wait takes one cycle. The nominal producer interval becomes six cycles/pixel instead of five. If the CPU is delayed, the PIO holds its output until consumption is acknowledged. The delay no longer makes CPU and producer drift irreversibly apart.

### Place the handshake in a previously wasted cycle

The CPU's pointer load has an otherwise unproductive load-use gap. The revised loop fills it with a write to the PIO IRQ-force register. The write requests the next outputs after the current combined pointer has been sampled.

The four state machines use different IRQ bits. A single write can advance any selected subset of them.

The unrolled loop uses two different request masks, one for each physical pixel. High-resolution layers set their bit in both masks. A doubled low-resolution layer sets its bit in only one. Choosing which mask contains the bit also determines whether the segment starts with the first or second half of a doubled pixel.

The PIO programs no longer need separate delay machinery for low-resolution pixels or a separate partial-pixel-start case. CPU-side request masks express that choice.

The two-pixel unrolling now serves three purposes together.

1. It amortizes loop maintenance.
2. It makes the preceding pointer and color available for avoiding repeated palette reads.
3. It expresses different resolution and alignment choices through alternating handshake masks.

The lesson is that a little extra explicit synchronization can simplify code and tolerate variable bus timing while still meeting the output deadline.

## Presentation notes, chapter 6, RISC-V effect arithmetic, 39:13–44:51

### Fractal-flame counters and logarithmic display

The fractal-flame effect visits image positions iteratively, incrementing a counter at each visit. Its image accumulates across frames. The speaker reports around 50,000 iterations per frame. A separate text layer is redrawn each frame.

The counters require at least sixteen bits. A direct sixteen-bit indexed display would need an impractically large palette. The desired displayed brightness is approximately logarithmic in the count, because that reveals the distribution of visits more effectively than a linear display.

Using only the high byte of each counter and putting the logarithm in a palette loses too much detail between representable levels.

### Four instructions produce a compact approximate logarithm

The routine runs after incrementing a counter, so the normal input is nonzero. Counting leading zeros produces an exponent-like quantity. For a nonzero sixteen-bit input in a thirty-two-bit register, that count ranges from 16 to 31. The transcript mentions 15 in a counter-overflow situation as an edge case outside the normal assumption.

The algorithm then normalizes the count by shifting it left by the leading-zero count. Its highest set bit moves to bit 31. The three bits immediately below it supply a small mantissa.

Conceptually, the encoding does the following.

1. `CLZ` obtains the leading-zero count.
2. A variable left shift normalizes the nonzero input.
3. Hazard3's multiple-bit extraction immediate instruction selects bits 28–30 as a value from 0 to 7.
4. `SH3ADD` combines eight times the leading-zero count with those mantissa bits.

For the normal sixteen-bit input range, the resulting index occupies 128–255. One bit of the byte is fixed, leaving 128 effective codes.

The table can be generated offline. For each exponent/mantissa code, estimate the input count represented and use its logarithm to choose the displayed brightness. The code does not need to evaluate a logarithm at runtime.

The speaker would have used a shift-by-four-and-add instruction to combine a four-bit mantissa into a full byte of effective codes if one existed in this instruction set. Doing the shift and add separately costs more instructions. He chooses the faster loop with fewer brightness levels because it yields more effect iterations per frame.

This is a deliberate visual-quality trade-off. Applying a comparable approximation to emulation would require a separate decision about accuracy.

## Presentation notes, chapter 7, interpolator arithmetic, 44:52–54:48

### A configured address generator with side effects on reads

Each CPU core has two dedicated interpolators. Each interpolator has two accumulator registers and three base registers.

In the mode described, reading the combined output forms a sum from base 2 and shifted/masked accumulator values. The same read advances both accumulators by adding bases 0 and 1 respectively.

This can represent two fixed-point coordinates. The shifts remove fractional bits, masks select coordinate fields, and base 2 supplies a texture origin. Each output read can therefore produce a texture address and advance the sampling position at once.

The address interpretation depends on the programmed shifts, masks, bases and memory layout. The device is doing a configured combination of arithmetic and bit selection.

### Affine texture mapping from barycentric coordinates

A triangle's screen-space vertices define barycentric weights `a`, `b`, `c` for any screen position. The weights sum to one. Within the triangle they are all nonnegative. Outside it, at least one becomes negative.

Each barycentric weight is affine in screen coordinates. Moving by one pixel horizontally changes it by a constant amount. Moving down one line also changes it by a constant amount.

Properties attached to vertices, such as color or texture coordinates, can be expressed as weighted sums using those barycentric coordinates. Their horizontal and vertical increments can be precomputed. The interpolator then follows the affine property across pixels with repeated additions.

The demo uses one interpolator for texture coordinates and the other for the triangle coverage test described next.

### Bounding-box traversal

Compute the minimum and maximum x and y of the triangle's vertices. Visit candidate pixels in that bounding rectangle, one line at a time.

At the upper-left candidate pixel, calculate the barycentric weights and the horizontal and vertical increments. A candidate is inside the triangle when none of its weights is negative.

This method can visit many rejected pixels for long, thin or otherwise unfavorable triangles. The speaker accepts that trade-off for the many small triangles used in the effect.

### Combine three sign tests into one interpolator result

The coverage interpolator tracks `a` and `b` using 16.16 fixed point. Define one unit as `U = 2^16 = 65,536`, so the third coordinate is

```text
c = U - a - b
```

Configure the interpolator to keep bits 0–29 from each accumulator and set base 2 to `-U`. Its full output is conceptually

```text
r = (a & 0x3fffffff) + (b & 0x3fffffff) - U
```

For nonnegative in-range `a` and `b`, the mask preserves their values. Then `r = -c`. If `c` is negative, `r` is positive and the candidate should be rejected.

For a negative coordinate within the intended bounds, masking off the highest two bits turns it into a large positive value. That also makes the result positive. Thus a single positive-result test rejects a negative `a`, negative `b` or negative `c`.

An explicit sufficient range for this reasoning is `-2^29 <= a,b < 2^29`. Negative masked values then remain large enough to dominate the subtraction, and the full sum remains within signed thirty-two-bit range. This bound is our explanation of the range requirement. The transcript states that coordinates are kept within sensible bounds without supplying this exact inequality.

Inside the triangle, `r <= 0`. Outside, within the valid bounds, `r > 0`. Pixels on an edge produce a zero weight and pass the stated test. A general renderer would still need to decide its shared-edge fill convention separately.

The arithmetic relies on both the coordinate bounds and the actual configured output interpretation. It is not valid to apply the mask transformation to arbitrary unbounded signed inputs.

### Advance both interpolators before branching

Both interpolators must advance for each visited candidate, including rejected candidates, so that their coordinates remain aligned.

The loop first reads the coverage output, then reads the texture-coordinate output, then tests the first result. That second read also occupies the interval that would otherwise produce a load-use stall when testing the first result immediately.

The hardware configuration has folded coordinate advancement, selected-bit extraction, addition and three inside/outside conditions into a very small CPU loop. The second interpolator provides useful work in a pipeline dependency gap.

## Cross-cutting principles from the supplied transcript

### Optimize the whole data path

The demos arrange representations so that a later hardware operation has less work to do. Examples include emitting complete palette pointers, using an address bit as output enable, choosing an output mapping that supplies alignment, and preparing tables offline for a cheap runtime index.

A useful optimization can make one component's cycle count unchanged while reducing traffic and improving another component's throughput. Avoiding repeated palette loads is the clearest example.

### Reserve independent resources for critical paths

Hot code and the scanline buffer occupy separate dedicated SRAM banks. Shared data is accessed only where needed. This addresses instruction/data contention directly, beyond simply saying that all code is in RAM.

The available banks are finite. Placement requires a size budget and an account of code fetches, loads, stores, DMA and stack traffic. A routine larger than a bank cannot be made isolated merely by assigning it a section name.

### Spend buffer slack deliberately

The scanline producer accumulates a lead, spends it on reconfiguration, and rebuilds it during faster production. Average throughput and the minimum remaining lead both matter. A cluster of slow operations can fail even if a long-run average appears acceptable.

### Prefer an explicit consumption protocol when timing varies

A cycle-exact schedule can fail when an unmodeled bus interaction adds occasional delays. The repaired PIO protocol waits for consumption rather than assuming it. Hardware assists still execute at their nominal speed whenever the consumer keeps up.

### Unroll for data lifetime and protocol structure

Unrolling can do more than save branches. It can retain a preceding result in a different register, expose independent instructions for scheduling and express alternating control masks. These effects may matter more than the eliminated loop instruction.

### Separate invariant preparation from repeated execution

Choose tables, masks, offsets and data layouts before entering the hot loop. The examples move palette construction, affine increments, output prefixes and logarithmic mapping out of repeated pixel work.

## Implications for pico-jv880, our analysis

### What the utilization result can and cannot buy

Our emulator has a 31.25 µs audio-step period. At 400 MHz this gives 12,500 cycles on each core. It advances 625 emulated chip cycles and emits one packed stereo frame per step.

At the time of these notes, the revised overlap benchmark averages approximately 12,004 cycles for fourteen selected tones and 13,038 cycles for sixteen. These are emulated measurements of a captured chord with the current picoem patches, not on-board measurements of every possible workload. The more detailed record is in [PCM.md](../PCM.md).

Making core 1 busier can recover scheduling losses, but it does not remove the arithmetic and state transitions for each additional tone. Twenty-eight tones require materially less work per tone, less repeated shared work, a better use of hardware, or some combination. The demos supply examples of how representations and hardware configuration can change the amount of software work required.

### Current implementation references

| Component | Local implementation | Why it matters |
|---|---|---|
| Tone rendering and effects | [core/src/pcm.rs](../core/src/pcm.rs) | Phase/address generation, delta reconstruction, envelopes, filter, routing, effects and ordered reduction. |
| Arithmetic primitives | [core/src/pcm_helpers.rs](../core/src/pcm_helpers.rs) | Fixed-point behavior and the current M33 DSP operations. |
| Waveform windows | [core/src/wave_window.rs](../core/src/wave_window.rs) | Per-tone scale/delta blocks and packed delta reads. |
| Multicore dispatch | [firmware/src/pcm_dual.rs](../firmware/src/pcm_dual.rs) | Shared job publication and the join. |
| Audio pacing | [firmware/src/i2s.rs](../firmware/src/i2s.rs) | PIO FIFO target, stall observations and packed output. |
| Benchmark and traces | [bench/picoem](../bench/picoem/) | Repeatable captured workload, phase timeline and emulator fixes. |

### Candidate 1, isolate and shrink the hot instruction path

Our render code already executes from SRAM. The transcript suggests a more specific experiment involving dedicated bank placement and a much smaller critical kernel.

Measure the actual sizes and call graph of the tone kernel, reconstruction, filter and envelope helpers. Identify a compact region worth isolating. Keep its frequently used data, stack and the other core's traffic from defeating the chosen placement.

A separate instruction port is valuable only if fetch contention is a significant part of the cost. Our current picoem setup omits dual-core SRAM contention, so it cannot establish the hardware gain from this experiment by itself. Instruction counts and functional correctness can still be checked there. Contention claims require an improved model or board measurements.

### Candidate 2, map address arithmetic onto the interpolators

A tone repeatedly advances a fixed-point position, extracts an integer sample position and derives fractional/table indices. This resembles some of the operations the interpolator can combine.

Before implementation, express exactly which tone address-generation operations can be represented by its shift/mask/base/add modes. Account for bank bits, wrapping, loop ends, reverse playback, saturations and IRQ decisions. Those cases remain part of the emulated chip's behavior.

Each core has two interpolators, while a worker renders several independent tones. Saving and restoring accumulator/base/control state for every tone may erase the savings. A useful experiment must count those writes as well as the cheap output reads. It may be more profitable to batch multiple operations for one tone while its configuration is live.

The peripheral's name does not mean it automatically performs our weighted waveform reconstruction. The concrete opportunity is in the operations its configured data path actually supports.

### Candidate 3, keep decoded or fetched values live

The repeated-palette optimization suggests looking for repeated waveform positions, unchanged scale blocks, repeated coefficient words and lookup results. Our per-tone SRAM windows already avoid some repeated flash traffic. A register-resident value may also avoid a window lookup or tag check, but costs registers and may increase spills elsewhere.

Check repeated and distinct waveforms separately. Confirm whether the target bottleneck is flash refill, SRAM access, tag checking or arithmetic. A fast-path assumption about consecutive positions must not silently cross a loop, bank, scale or reverse boundary.

### Candidate 4, specialize stable register state

The graphics examples do substantial preparation before starting a line. PCM register values often remain stable over many sample steps, suggesting that some masks, routing values, coefficient arrangements or mode decisions could be prepared when writes commit.

Our live path already caches routing values. The next step is to identify other repeated derivations whose dependencies are fully known. Precomputation must be invalidated at the correct timed write boundary. It must not observe a future register value early or keep an old value after the chip should have changed it.

Separate ordinary forward playback from unusual transitions only where the fast-path preconditions can be checked cheaply and the fallback is exact.

### Candidate 5, inspect machine instructions and dependencies

The transcript's exact load penalties describe Hazard3. Our firmware currently uses Cortex-M33 and its DSP instructions, so those cycle counts cannot simply be transferred.

The transferable method is to inspect generated instructions, load-to-use dependencies, spills, loop maintenance, duplicated sign extension and live register values. Compare a small handwritten kernel where a specific cost is demonstrated. Count setup and call overhead too.

Packed M33 arithmetic must preserve the emulated widths, signs, rounding and saturation order. A wider or reordered expression can be numerically different even if it uses fewer instructions.

### Candidate 6, evaluate PIO/DMA as a narrowly defined helper

PIO can shift, mask by representation, dispatch through instructions, synchronize, and assemble values. DMA can move data and reprogram another transfer. The demos use those capabilities as a pipeline, with the representation chosen to suit each stage.

For PCM, specify a particular helper operation before deciding to offload it. Potential areas to investigate include data unpacking, bounded table-address assembly and predictable transfers. Include the cost of delivering inputs, retrieving outputs, configuring channels and sharing the bus.

Recursive filters, per-tone state dependencies and ordered saturating accumulation do not vanish when a stream is moved through PIO. A helper is useful only if the complete transaction costs less than doing its operation in the CPU pipeline.

The DMA-checksum randomness example demonstrates creative repurposing, but it is not a reason to introduce randomness into deterministic chip emulation. Its relevant architectural lesson is the demand-paced producer connected through a FIFO.

### Candidate 7, distinguish throughput from reserve

Our audio FIFO already provides a limited reserve. A larger buffer can absorb a bounded slow interval, but cannot sustain a workload whose average production rate is below 32 kHz.

The scanline-buffer example suggests reporting cumulative reserve as well as per-step durations. Record when expensive transitions cluster, how much reserve they consume and how quickly ordinary steps repay the deficit. The existing projected-underrun model is a starting point, with board-visible TX stalls still needed for confirmation.

### Exactness and measurement requirements

The visual examples sometimes trade precision for iteration count, including the logarithmic color mapping and reduced-resolution buffers. Our default requirement remains preserving the chip behavior implemented by the current emulator. An approximation would need to be named and evaluated separately.

For any candidate, compare output words and internal state against the reference, including loop turns, bank changes, IRQ/latch behavior and timed writes. Use the emulator for rapid comparisons within the parts it models. Check board-dependent bus timing, flash behavior and contention on actual hardware or a validated extension to the model.

The immediate research question is how to remove repeated CPU operations from the tone path while retaining its exact behavior. The sources give several ways to formulate that question, without establishing in advance which one reaches twenty-eight tones.
