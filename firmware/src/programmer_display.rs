//! The spare H8 core owns the LCD while core 0 programs PCM over SWD.
use crate::{flash_protocol::*, lcd::Bus, mailbox_read as get, now};
use core::fmt::{self, Write};
use embassy_rp::{
    gpio::{Level, Output},
    multicore::{spawn_core1, Stack},
    peripherals::{CORE1, PIN_4, PIN_5, PIN_6, PIN_7, PIN_8, PIN_9},
    Peri,
};

struct Line {
    bytes: [u8; 24],
    used: usize,
}
impl Write for Line {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        let n = text.len().min(self.bytes.len() - self.used);
        self.bytes[self.used..self.used + n].copy_from_slice(&text.as_bytes()[..n]);
        self.used += n;
        Ok(())
    }
}
fn line(args: fmt::Arguments<'_>) -> [u8; 24] {
    let mut text = Line {
        bytes: [b' '; 24],
        used: 0,
    };
    let _ = text.write_fmt(args);
    text.bytes
}
fn stage_name(stage: u32) -> &'static str {
    match stage {
        STAGE_INIT => "Starting",
        STAGE_CONNECT => "Connecting",
        STAGE_WORKER => "Loading worker",
        STAGE_HOST => "Receiving",
        STAGE_UPLOAD => "Sending",
        STAGE_FLASH => "Programming",
        _ => "Preparing",
    }
}
fn screen(status: u32, stage: u32, completed: u32, error: u32, offset: u32) -> [[u8; 24]; 2] {
    let completed = completed.min(BLOCKS as u32);
    if status == FAILED {
        let error_name = match error {
            ERR_PANIC => "Firmware panic",
            ERR_TIMEOUT => "Timeout",
            ERR_COMMAND => "Bad command",
            ERR_CRC => "CRC mismatch",
            ERR_VERIFY => "Verify failed",
            _ => "Worker error",
        };
        return [
            line(format_args!("PCM ERROR {error:02} @{offset:06X}")),
            line(format_args!("{}: {}", error_name, stage_name(stage))),
        ];
    }
    if status == STARTING {
        return [
            line(format_args!("PCM flash programmer")),
            line(format_args!("{}...", stage_name(stage))),
        ];
    }
    let mut bar = [b' '; 24];
    bar[0] = b'[';
    bar[23] = b']';
    let filled = (completed * 22 / BLOCKS as u32) as usize;
    bar[1..1 + filled].fill(0xff); // HD44780 full block, independent of CGRAM.
    let top = if status == FINISHED {
        line(format_args!("PCM verified 100% 64/64"))
    } else {
        line(format_args!(
            "{:3}% {:02}/64 {}",
            completed * 100 / BLOCKS as u32,
            completed,
            stage_name(stage)
        ))
    };
    [top, bar]
}
fn write(bus: &mut Bus, data: bool, value: u8) {
    bus.byte(data, value);
    let start = now();
    while now().wrapping_sub(start) < 60 {
        core::hint::spin_loop();
    }
}

pub fn start(
    core: Peri<'static, CORE1>,
    rs: Peri<'static, PIN_4>,
    enable: Peri<'static, PIN_5>,
    d4: Peri<'static, PIN_6>,
    d5: Peri<'static, PIN_7>,
    d6: Peri<'static, PIN_8>,
    d7: Peri<'static, PIN_9>,
) {
    static mut STACK: Stack<2048> = Stack::new();
    // Called once after clock initialization. Only core 1 uses this stack and
    // these GPIOs; its mailbox accesses are atomic and never touch payloads.
    let stack = unsafe { &mut *core::ptr::addr_of_mut!(STACK) };
    spawn_core1(core, stack, move || {
        let mut bus = Bus::new(
            Output::new(rs, Level::Low),
            Output::new(enable, Level::Low),
            [
                Output::new(d4, Level::Low),
                Output::new(d5, Level::Low),
                Output::new(d6, Level::Low),
                Output::new(d7, Level::Low),
            ],
        );
        let mut previous = [[0; 24]; 2];
        loop {
            let frame = screen(
                get(STATUS),
                get(STAGE),
                get(COMPLETED),
                get(ERROR),
                get(OFFSET),
            );
            if frame != previous {
                for (row, text) in frame.iter().enumerate() {
                    write(&mut bus, false, if row == 0 { 0x80 } else { 0xc0 });
                    for &byte in text {
                        write(&mut bus, true, byte);
                    }
                }
                previous = frame;
            }
            let start = now();
            while now().wrapping_sub(start) < 100_000 {
                core::hint::spin_loop();
            }
        }
    });
}
