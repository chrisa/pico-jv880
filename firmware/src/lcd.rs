//! Shared four-bit HD44780 bus. Callers allow 60 us after each byte.
use crate::{now, SYS_HZ};
use embassy_rp::gpio::{Level, Output};

pub struct Bus {
    rs: Output<'static>,
    enable: Output<'static>,
    data: [Output<'static>; 4],
}
impl Bus {
    pub fn new(rs: Output<'static>, enable: Output<'static>, data: [Output<'static>; 4]) -> Self {
        let mut lcd = Self { rs, enable, data };
        // Establish 4-bit mode after power-up or a Pico-only reset.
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

    pub fn byte(&mut self, data: bool, value: u8) {
        self.rs
            .set_level(if data { Level::High } else { Level::Low });
        self.nibble(value >> 4);
        self.nibble(value & 15);
    }
}

fn delay_us(us: u32) {
    let start = now();
    while now().wrapping_sub(start) < us {
        core::hint::spin_loop();
    }
}
