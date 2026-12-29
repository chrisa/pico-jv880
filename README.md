# Pico JV-880

Standalone two-Pico-2 firmware extracted from mini-jv880.

Run `cargo run -- --build-only` to build, `cargo run` to program H8, or `cargo run -- --waveforms` to provision PCM flash through H8 first. Both boards must be powered and the debug probe connected to H8. The wiring below is sufficient: PCM needs neither USB nor a BOOTSEL press. Builds require the thumbv8m.main-none-eabihf Rust target and arm-none-eabi-objcopy; the probe-rs CLI is used to start and monitor normal H8 firmware.

Waveform provisioning uses the probe-rs Rust library directly, with no GDB or Python dependency. The host streams the 4 MiB image through two 64 KiB SRAM buffers on H8 while H8 keeps running. H8 loads a dedicated SRAM flash worker onto PCM using GP10/GP11, then transfers each block over SWD. CRCs protect both transfers; PCM erases, programs and checks every word against its transfer buffer before acknowledging a block. Only after all 64 blocks pass does the host restore and start normal H8 firmware. Progress includes transfer and flash-operation timings. If interrupted, rerun `cargo run -- --waveforms` from the beginning. `cargo run -- --build-only --waveforms` builds both programming images without accessing hardware.

Measured on the connected Pico debug probe at 4 MHz SWD: 77.5 seconds for streaming, programming and verifying all 4 MiB, excluding builds and loading H8 firmware. Both programming CPUs run at the rated 150 MHz. The host-to-H8 transfer takes 76.1 seconds and overlaps H8-to-PCM transfers and flash operations, so the host/probe link currently limits throughput.

During provisioning, H8's LCD shows the current stage, verified block count, percentage and a progress bar. The bar advances only after PCM flash readback passes. H8's spare core updates the display independently of SWD transfers; failures leave an error code, flash offset and stage on screen. On success it shows `PCM verified 100% 64/64` until normal firmware takes over.

Normal playback always uses 28 tones, per-voice SRAM waveform windows, M33 DSP arithmetic, dedicated PCM stacks and the fixed 13/15 voice split. The H8 uses its second core for emulation while core 0 handles SPI, MIDI and LCD. Experimental implementation switches have been removed.

Local ROMs are in roms/ and excluded from Git. JV_ROM_DIR overrides this directory. H8 defaults to 360 MHz / 1.30 V and PCM to 400 MHz / 1.50 V.

| H8 GPIO | Connection |
|---|---|
| GP1 | UART0 RX from a 3.3 V UART TX or isolated MIDI receiver, 31,250 baud 8N1 |
| GP2, GP3 | Rotary encoder A, B |
| GP4, GP5 | HD44780-compatible 24×2 LCD RS, E |
| GP6–GP9 | LCD D4–D7 in order, R/W tied to ground |
| GP10, GP11 | PCM SWCLK, SWDIO respectively |
| GP12 | Enter (encoder click) |
| GP13, GP14 | Cursor left, right |
| GP15 | Patch/Perform |
| GP16, GP19 | PCM GP19, GP16 respectively |
| GP17, GP18 | PCM GP17 CS, GP18 SCK |
| GP20, GP21 | PCM GP20 IRQ, GP21 READY |
| GP22 | Edit |
| GP26 | Preview |
| GP27 | Data |
| GP28 | Tone Select |
| GND | Common ground with PCM, LCD and UART logic |

Use dry contacts to H8 GND. The encoder common and switch returns go
to ground. Inputs have internal pull-ups and unused inputs can stay open.
The decoder expects four transitions per detent. Swap A and B to reverse
the direction. Buttons require eight consecutive 1 ms samples.
Power the parallel LCD before resetting H8 so it sees the initialization
sequence. Leave D0–D3 unconnected in four-bit mode.


| PCM Pico GPIO | Physical pin | MAX98357A |
|---|---|---|
| GP13 | 17 | DIN |
| GND | 18 | GND |
| GP14 | 19 | BCLK |
| GP15 | 20 | LRC / WS |

Power the amplifier from its rated supply. The speaker goes between its two
speaker outputs. Keep both speaker leads isolated from ground. See the
[breakout wiring guide](https://learn.adafruit.com/adafruit-max98357-i2s-class-d-mono-amp/pinouts)
for SD and gain settings.


The LCD uses four-bit parallel wiring. Check module supply, backlight and logic requirements. KY-040 encoder power goes to 3.3 V. Its CLK connects to GP2, DT to GP3 and SW to GP12.

The optional Linux keyboard bridge can be compiled with `cc -O2 -o out/midi-bridge midi_bridge.c -lasound`. Run it with the ALSA source name and UART path, for example `out/midi-bridge "Arturia KeyStep 37:0" /dev/ttyUSB0`. It exits when the keyboard disconnects.

This project retains the original emulator copyright and licence notices. See LICENSE and the notices in individual source files. ROM assets are supplied locally and are not included in the commit.
