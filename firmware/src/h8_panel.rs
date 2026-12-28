//! UART0 and write-only HD44780 bus, owned by the boot core.
use crate::{now, SYS_HZ};
use embassy_rp::{
    gpio::{Level, Output},
    pac,
    peripherals::{PIN_1, UART0},
    Peri,
};
use heapless::spsc::{Consumer, Producer};
use jv880_core::{state::LcdState, Emulator};

pub struct Port {
    pub wheel: u32,
    pub midi: Consumer<'static, u8>,
    pub lcd: Producer<'static, LcdState>,
}

impl Port {
    pub fn run(&mut self, em: &mut Emulator<'_>, frames: u32) {
        // Poll the input queue every 250 us. The emulated UART still
        // controls when a byte is visible to the H8 firmware.
        assert_eq!(frames % 16, 0);
        let end = em.frames + u64::from(frames);
        while em.frames < end {
            if em.midi_ready {
                while (em.uart_write_ptr + 1) % em.uart_buffer.len() as u32 != em.uart_read_ptr {
                    let Some(byte) = self.midi.dequeue() else {
                        break;
                    };
                    em.MCU_PostUART(byte);
                }
            }
            em.mcu_button_pressed = BUTTONS.load(Relaxed);
            // Leave the gate array interrupt latched until the ROM reads it.
            if em.ga_int_trigger == 0 && em.frames % 64 == 0 {
                let delta = WHEEL.load(Relaxed).wrapping_sub(self.wheel) as i32;
                if delta != 0 {
                    em.MCU_EncoderTrigger(i32::from(delta > 0));
                    self.wheel = self.wheel.wrapping_add_signed(delta.signum());
                }
            }
            em.run_frames(16, crate::MCU_CYCLES);
            if em.frames % 1280 == 0 {
                // A missed display refresh can wait until the next snapshot.
                let _ = self.lcd.enqueue(em.lcd);
            }
        }
    }
}

pub struct Panel {
    pub controls: Controls,
    pub midi: Producer<'static, u8>,
    pub screens: Consumer<'static, LcdState>,
    pub display: Display,
    pub bytes: u32,
    pub errors: u32,
    pub dropped: u32,
}

impl Panel {
    pub fn init_uart(_uart: Peri<'static, UART0>, _rx: Peri<'static, PIN_1>) {
        // clk_peri follows the reprogrammed clk_sys, not the HAL's cached rate.
        let uart = pac::UART0;
        let div64 = (u64::from(SYS_HZ) * 4 + 15625) / 31250;
        uart.uartcr().write(|w| w.set_uarten(false));
        uart.uartibrd()
            .write(|w| w.set_baud_divint((div64 / 64) as u16));
        uart.uartfbrd()
            .write(|w| w.set_baud_divfrac((div64 % 64) as u8));
        uart.uartlcr_h().write(|w| {
            w.set_wlen(3);
            w.set_fen(true);
        });
        pac::PADS_BANK0.gpio(1).modify(|w| {
            w.set_iso(false);
            w.set_ie(true);
            w.set_pue(true);
            w.set_pde(false);
        });
        pac::IO_BANK0.gpio(1).ctrl().write(|w| w.set_funcsel(2));
        // Benchmark mode uses the PL011's internal loopback. GP0 is never driven.
        uart.uartcr().write(|w| {
            w.set_rxe(true);
            w.set_txe(!cfg!(feature = "h8-midi"));
            w.set_lbe(!cfg!(feature = "h8-midi"));
            w.set_uarten(true);
        });
    }

    pub fn poll_midi(&mut self) {
        while !pac::UART0.uartfr().read().rxfe() {
            let word = pac::UART0.uartdr().read();
            if word.oe() || word.fe() || word.pe() || word.be() {
                self.errors += 1;
                continue;
            }
            if self.midi.enqueue(word.data()).is_err() {
                self.dropped += 1;
            } else {
                self.bytes += 1;
            }
        }
    }

    pub fn poll(&mut self) {
        self.poll_midi();
        self.controls.poll();
        self.display.poll(&mut self.screens);
    }
}

// One address, glyph byte, or character per poll. After power-on the long
// LCD instruction delays are always spent doing other work.
pub struct Display {
    rs: Output<'static>,
    enable: Output<'static>,
    data: [Output<'static>; 4],
    next: u32,
    shadow: LcdState,
    frame: Option<LcdState>,
    pos: usize,
    pub updates: u32,
}

impl Display {
    pub fn new(rs: Output<'static>, enable: Output<'static>, data: [Output<'static>; 4]) -> Self {
        let mut lcd = Self {
            rs,
            enable,
            data,
            next: 0,
            shadow: LcdState::ZERO,
            frame: None,
            pos: 0,
            updates: 0,
        };
        // Establish 4-bit mode even when only the Pico has been reset.
        delay_us(50_000);
        for wait in [5_000, 200, 200] {
            lcd.nibble(3);
            delay_us(wait);
        }
        lcd.nibble(2);
        delay_us(100);
        for cmd in [0x28, 0x08, 0x01, 0x06, 0x0c] {
            lcd.byte(false, cmd);
            delay_us(if cmd == 1 { 2_500 } else { 80 });
        }
        lcd.shadow.LCD_CG.fill(0xff);
        lcd.shadow.LCD_Data.fill(b' ');
        lcd.shadow.LCD_D = 1;
        lcd.next = now();
        lcd
    }

    fn nibble(&mut self, bits: u8) {
        for (i, pin) in self.data.iter_mut().enumerate() {
            pin.set_level(if bits & (1 << i) == 0 {
                Level::Low
            } else {
                Level::High
            });
        }
        // Allow setup, E pulse width, and hold time at the actual system clock.
        let delay = SYS_HZ.div_ceil(1_000_000);
        cortex_m::asm::delay(delay);
        self.enable.set_high();
        cortex_m::asm::delay(delay);
        self.enable.set_low();
        cortex_m::asm::delay(delay);
    }

    fn byte(&mut self, data: bool, value: u8) {
        self.rs
            .set_level(if data { Level::High } else { Level::Low });
        self.nibble(value >> 4);
        self.nibble(value & 15);
        self.next = now().wrapping_add(60);
    }

    fn poll(&mut self, screens: &mut Consumer<'static, LcdState>) {
        if self.frame.is_none() {
            let Some(frame) = screens.dequeue() else {
                return;
            };
            let prev = &self.shadow;
            let glyphs = frame.LCD_CG != prev.LCD_CG;
            let text = frame.LCD_Data[..24] != prev.LCD_Data[..24]
                || frame.LCD_Data[40..64] != prev.LCD_Data[40..64];
            let cursor = frame.LCD_DD_RAM != prev.LCD_DD_RAM
                || frame.LCD_D != prev.LCD_D
                || frame.LCD_C != prev.LCD_C
                || frame.LCD_B != prev.LCD_B;
            if !glyphs && !text && !cursor {
                // Keep the deadline current even after long idle periods.
                self.next = now();
                return;
            }
            self.frame = Some(frame);
            self.pos = if glyphs {
                0
            } else if text {
                65
            } else {
                115
            };
        }
        if (now().wrapping_sub(self.next) as i32) < 0 {
            return;
        }
        let frame = self.frame.as_ref().unwrap();
        let (data, byte) = match self.pos {
            0 => (false, 0x40),
            1..=64 => (true, frame.LCD_CG[self.pos - 1]),
            65 => (false, 0x80),
            66..=89 => (true, frame.LCD_Data[self.pos - 66]),
            90 => (false, 0xc0),
            91..=114 => (true, frame.LCD_Data[40 + self.pos - 91]),
            115 => (false, 0x80 | frame.LCD_DD_RAM as u8),
            _ => (
                false,
                8 | (frame.LCD_D as u8) << 2 | (frame.LCD_C as u8) << 1 | frame.LCD_B as u8,
            ),
        };
        self.byte(data, byte);
        self.pos += 1;
        if self.pos == 117 {
            self.shadow = self.frame.take().unwrap();
            self.updates += 1;
        }
    }
}

fn delay_us(us: u32) {
    let start = now();
    while now().wrapping_sub(start) < us {
        core::hint::spin_loop();
    }
}

// Core 0 samples the panel. Each atomic is an independent snapshot.
use core::sync::atomic::{AtomicU32, Ordering::Relaxed};
use embassy_rp::gpio::Input;
use jv880_core::constants::*;

static BUTTONS: AtomicU32 = AtomicU32::new(0);
static WHEEL: AtomicU32 = AtomicU32::new(0);

const KEYS: [i32; 8] = [
    MCU_BUTTON_ENTER,
    MCU_BUTTON_CURSOR_L,
    MCU_BUTTON_CURSOR_R,
    MCU_BUTTON_PATCH_PERFORM,
    MCU_BUTTON_EDIT,
    MCU_BUTTON_PREVIEW,
    MCU_BUTTON_DATA,
    MCU_BUTTON_TONE_SELECT,
];

pub struct Controls {
    pins: [Input<'static>; 10],
    history: [u8; 8],
    previous: u8,
    edges: i8,
    sampled: u32,
    buttons_at: u32,
}

impl Controls {
    pub fn new(pins: [Input<'static>; 10]) -> Self {
        let mut c = Self {
            pins,
            history: [0; 8],
            previous: 0,
            edges: 0,
            sampled: now(),
            buttons_at: now(),
        };
        c.previous = c.ab();
        c
    }

    fn ab(&self) -> u8 {
        (self.pins[0].is_low() as u8) << 1 | self.pins[1].is_low() as u8
    }

    fn poll(&mut self) {
        let t = now();
        if t.wrapping_sub(self.sampled) < 100 {
            return;
        }
        self.sampled = t;
        let ab = self.ab();
        // A leading B increments. Contact bounce retraces the same edge.
        const STEP: [i8; 16] = [0, -1, 1, 0, 1, 0, 0, -1, -1, 0, 0, 1, 0, 1, -1, 0];
        if self.previous ^ ab == 3 {
            self.edges = 0;
        } else {
            self.edges += STEP[((self.previous << 2) | ab) as usize];
        }
        self.previous = ab;
        if self.edges.abs() == 4 {
            WHEEL.store(
                WHEEL
                    .load(Relaxed)
                    .wrapping_add_signed(self.edges.signum() as i32),
                Relaxed,
            );
            self.edges = 0;
        }

        if t.wrapping_sub(self.buttons_at) < 1000 {
            return;
        }
        self.buttons_at = t;
        let mut mask = BUTTONS.load(Relaxed);
        for (i, key) in KEYS.iter().enumerate() {
            let h = &mut self.history[i];
            *h = (*h << 1) | self.pins[i + 2].is_low() as u8;
            if *h == 255 {
                mask |= 1 << key;
            }
            if *h == 0 {
                mask &= !(1 << key);
            }
        }
        BUTTONS.store(mask, Relaxed);
    }
}
