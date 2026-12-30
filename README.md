# Pico JV-880

## Introduction

Pico JV-880 is a port of [mini-jv880](https://github.com/Sterr1/Mini-JV880pi)
to two Raspberry Pi Pico 2 boards, running standalone firmware. It supports
the base waveform ROMs, MIDI input and all front-panel inputs, with a
correctly sized 24×2 character LCD.

Audio output is 32 kHz I2S. Support for other outputs is pending.

## Building and programming

Builds require the `thumbv8m.main-none-eabihf` Rust target,
`arm-none-eabi-objcopy` and the `probe-rs` CLI. Place the ROM files in `roms/`,
or set `JV_ROM_DIR` to their directory. ROM files are excluded from Git.

Power both boards and connect the debug probe to the H8 board, using the
wiring below.

- `cargo run -- --build-only` builds the firmware.
- `cargo run` programs and starts the H8 board.
- `cargo run -- --waveforms` provisions the PCM waveform flash, then starts
  the firmware. If provisioning is interrupted, rerun this command.
- `cargo run -- --build-only --waveforms` builds the programming images.

The LCD shows waveform provisioning progress, including the verified block
count and percentage. A successful transfer displays `PCM verified 100% 64/64`
until normal firmware starts; failures display an error code, flash offset
and stage.

## Technical details

The workspace separates emulation from the board implementation:

| Directory | Crate | Responsibility |
|---|---|---|
| `h8/` | `jv880-h8` | H8 CPU, memory map, timers, UART and front-panel/LCD emulation |
| `pcm/` | `jv880-pcm` | PCM registers, voices, effects and sample generation |
| `bus/` | `jv880-bus` | Register bus interface and timed packet encoding |
| `firmware/` | `jv880-firmware` | Board entry points, SPI/DMA, I2S, GPIO and multicore scheduling |
| `xtask/` | `jv880` | Host build and programming tools |

The emulation crates are `no_std` and depend only on the shared bus crate.
Host fixtures connect H8 and PCM through an in-memory bus adapter.

One Pico 2 emulates the H8 controller, with emulation on core 1 and SPI, MIDI
and LCD handling on core 0. The other handles PCM synthesis with 28 tones,
per-voice SRAM waveform windows, Cortex-M33 DSP arithmetic and a 13/15 voice
split between its cores. Playback clocks are 360 MHz at 1.30 V for H8 and
400 MHz at 1.50 V for PCM.

Waveform provisioning uses the probe-rs Rust library. The host streams the
4 MiB image through two 64 KiB SRAM buffers on H8. H8 loads a flash worker
onto PCM through GP10/GP11 and transfers blocks over SWD. CRCs protect the
transfers, and PCM verifies each block by flash readback before acknowledging
it. Both boards run at 150 MHz during programming.

Provisioning takes about 78 seconds with a Pico debug probe at 4 MHz SWD,
excluding builds and firmware loading.

## Wiring

### Controller and front panel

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

### Audio output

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

Check the LCD module supply, backlight and logic requirements. Power a KY-040
encoder from 3.3 V; connect CLK to GP2, DT to GP3 and SW to GP12.

## Linux MIDI bridge

The Linux MIDI bridge forwards ALSA channel messages to the UART input,
preserving their channels. Build it with
`cc -O2 -o out/midi-bridge midi_bridge.c -lasound`. To connect a keyboard,
run it with the ALSA source name and UART path:

```sh
out/midi-bridge "Arturia KeyStep 37:0" /dev/ttyUSB0
```

For MIDI file playback, omit the source and run `aplaymidi` in another terminal:

```sh
out/midi-bridge /dev/ttyUSB0
aplaymidi -p "JV-880 Pico:0" song.mid
```

The bridge skips SysEx, clock and transport messages. It exits on Ctrl-C or
when the selected keyboard disconnects, releasing sustain and held notes on
all channels.

## Licence

This project retains the original emulator copyright and licence notices.
See LICENSE and the notices in individual source files. ROM assets must be
supplied locally.

## Acknowledgements

This project stands on the shoulders of giants. Special thanks to:

- [Sterr1](https://github.com/Sterr1) for [Mini-JV880pi](https://github.com/Sterr1/Mini-JV880pi), from which this project was extracted
- [giulioz](https://github.com/giulioz) for idea run Mini-JV880(Nuked-SC55) on Raspberry Pi
- [plamikcho](https://github.com/plamikcho) for some modifications of [giulioz](https://github.com/giulioz) code
- [nukeykt](https://github.com/nukeykt) for the [Nuked SC-55](https://github.com/nukeykt/Nuked-SC55) emulator, on which this synth is based on
- [probonopd](https://github.com/probonopd) for [MiniDexed](https://github.com/probonopd/MiniDexed), which served as basis for this version
- [rsta2](https://github.com/rsta2) for [Circle](https://github.com/rsta2/circle), the library to run code on bare metal Raspberry Pi (without a Linux kernel or operating system) and for the bulk of the MiniDexed code
- [smuehlst](https://github.com/smuehlst) for [circle-stdlib](https://github.com/smuehlst/circle-stdlib), a version with Standard C and C++ library support
