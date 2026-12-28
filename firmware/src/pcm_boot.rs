// SPDX-License-Identifier: GPL-2.0-or-later
// Adapted from econet_adapter/kernel/swd_upload.c and swd_upload.h
// Copyright (C) 2021-2025 Chris Andrews <chris@nodnol.org>
//! Boot the other Pico 2 over two wires. Its entire flash is waveform ROM.

use crate::{now, SYS_HZ};
use embassy_rp::{
    gpio::{Flex, Level, Output, Pull},
    pac,
    peripherals::{PIN_10, PIN_11},
    Peri,
};
use rtt_target::rprintln;

// Keep the payload in H8 flash, outside the code/data copied to its SRAM.
#[link_section = ".rom_assets"]
static IMAGE: [u8; include_bytes!(env!("JV_PCM_BIN")).len()] = *include_bytes!(env!("JV_PCM_BIN"));
const SRAM: u32 = 0x2000_0000;
const _: () = assert!(IMAGE.len() >= 8 && IMAGE.len() <= 512 * 1024 && IMAGE.len() % 4 == 0);

const DP_SELECT: u8 = 0xb1;
const DP_RDBUFF: u8 = 0xbd;
const AP_CSW: u8 = 0xa3;
const AP_TAR: u8 = 0x8b;
const AP_DRW_READ: u8 = 0x9f;
const AP_DRW_WRITE: u8 = 0xbb;
const DHCSR: u32 = 0xe000_edf0;

pub fn load(clk: Peri<'static, PIN_10>, io: Peri<'static, PIN_11>) {
    let mut swd = Swd {
        clock: Output::new(clk, Level::Low),
        data: Flex::new(io),
    };
    swd.data.set_pull(Pull::Up);
    let sp = word(&IMAGE[..4]);
    let reset = word(&IMAGE[4..8]);
    assert_eq!(sp, SRAM + 512 * 1024);
    assert!(reset & 1 == 1 && (SRAM..SRAM + IMAGE.len() as u32).contains(&reset));
    delay_us(100_000);
    let start = now();
    swd.connect();
    rprintln!("PCM SWD halted, writing {} SRAM bytes", IMAGE.len());
    swd.upload();
    rprintln!(
        "PCM SWD readback verified in {} us",
        now().wrapping_sub(start)
    );
    swd.boot_ram();
    swd.write_bits(0, 8);
    swd.clock.set_low();
    swd.data.set_as_input();
    delay_us(20_000);
}

fn word(bytes: &[u8]) -> u32 {
    u32::from_le_bytes(bytes.try_into().unwrap())
}

fn delay_us(us: u32) {
    let start = now();
    while now().wrapping_sub(start) < us {
        core::hint::spin_loop();
    }
}

struct Swd {
    clock: Output<'static>,
    data: Flex<'static>,
}

impl Swd {
    fn write_bits(&mut self, mut bits: u32, count: u32) {
        self.data.set_as_output();
        for _ in 0..count {
            self.clock.set_low();
            self.data.set_level(if bits & 1 == 0 {
                Level::Low
            } else {
                Level::High
            });
            cortex_m::asm::delay(SYS_HZ / 16_000_000);
            self.clock.set_high();
            cortex_m::asm::delay(SYS_HZ / 16_000_000);
            bits >>= 1;
        }
    }

    fn read_bits(&mut self, count: u32) -> u32 {
        self.data.set_as_input();
        let mut bits = 0;
        for i in 0..count {
            self.clock.set_low();
            cortex_m::asm::delay(SYS_HZ / 16_000_000);
            bits |= u32::from(self.data.is_high()) << i;
            self.clock.set_high();
            cortex_m::asm::delay(SYS_HZ / 16_000_000);
        }
        bits
    }

    fn request(&mut self, header: u8) {
        for _ in 0..1000 {
            self.write_bits(header.into(), 8);
            let ack = self.read_bits(4) >> 1; // turnaround, then 3 ACK bits
            if ack == 1 {
                return;
            }
            self.read_bits(1);
            self.write_bits(0, 8);
            assert_eq!(ack, 2, "PCM SWD request {header:02x}, ACK {ack}");
        }
        panic!("PCM SWD WAIT timeout on {header:02x}");
    }

    fn read(&mut self, header: u8) -> u32 {
        self.request(header);
        let data = self.read_bits(32);
        let parity = self.read_bits(2) & 1; // parity and turnaround
        assert_eq!(
            parity,
            data.count_ones() & 1,
            "PCM SWD parity on {header:02x}"
        );
        data
    }

    fn write(&mut self, header: u8, data: u32) {
        self.request(header);
        self.read_bits(1);
        self.write_bits(data, 32);
        self.write_bits(data.count_ones() & 1, 1);
    }

    fn store(&mut self, addr: u32, value: u32) {
        self.write(AP_TAR, addr);
        self.write(AP_DRW_WRITE, value);
    }

    fn fetch(&mut self, addr: u32) -> u32 {
        self.write(AP_TAR, addr);
        self.read(AP_DRW_READ);
        self.read(DP_RDBUFF)
    }

    fn power_on(&mut self) {
        self.write(0x81, 0x0f); // ABORT, clear sticky errors
        self.write(DP_SELECT, 0);
        self.write(0xa9, 0x5000_0020); // CTRL/STAT debug + system power
        for _ in 0..100 {
            if self.read(0x8d) & 0xa000_0000 == 0xa000_0000 {
                return;
            }
        }
        panic!("PCM SWD power timeout");
    }

    fn connect(&mut self) {
        // ADI dormant-to-SWD selection alert, activation, line reset.
        self.write_bits(0xff, 8);
        for value in [0x6209_f392, 0x8685_2d95, 0xe3dd_afe9, 0x19bc_0ea2] {
            self.write_bits(value, 32);
        }
        self.write_bits(0, 4);
        self.write_bits(0x1a, 8);
        self.write_bits(0, 8);
        self.write_bits(u32::MAX, 32);
        self.write_bits(0x000f_ffff, 28);
        assert_eq!(self.read(0xa5), 0x4c01_3477, "expected RP2350 DPIDR");
        self.power_on();
        // RP-AP rescue resets both cores without a connection to RUN.
        self.write(DP_SELECT, 0x80000);
        for value in [0x8000_0000, 0] {
            self.write(AP_CSW, value);
            self.read(DP_RDBUFF);
        }
        delay_us(10_000);
        self.power_on();
        self.write(DP_SELECT, 0x2d00); // core 0 ADIv6 MEM-AP
        self.write(AP_CSW, 0x0200_0012); // privileged Secure, increment words
        self.store(DHCSR, 0xa05f_0003);
        for _ in 0..100 {
            if self.fetch(DHCSR) & (1 << 17) != 0 {
                return;
            }
        }
        panic!("PCM SWD halt timeout");
    }

    fn upload(&mut self) {
        // Reset TAR at each 1 KiB boundary. MEM-AP reads are posted, so
        // prime the pipeline and collect the final word through RDBUFF.
        for (block, bytes) in IMAGE.chunks(1024).enumerate() {
            let addr = SRAM + block as u32 * 1024;
            self.write(AP_TAR, addr);
            for chunk in bytes.chunks_exact(4) {
                self.write(AP_DRW_WRITE, word(chunk));
            }
            self.write(AP_TAR, addr);
            self.read(AP_DRW_READ);
            for (i, chunk) in bytes.chunks_exact(4).enumerate() {
                let header = if (i + 1) * 4 == bytes.len() {
                    DP_RDBUFF
                } else {
                    AP_DRW_READ
                };
                assert_eq!(
                    self.read(header),
                    word(chunk),
                    "PCM SRAM at {:#x}",
                    addr + i as u32 * 4
                );
            }
        }
    }

    fn boot_ram(&mut self) {
        // Mirror the RP2350 ROM's varm_reboot RAM_IMAGE sequence. The ROM
        // initializes the CPU and launches the IMAGE_DEF in SRAM. A bare
        // jump to the Rust reset vector skips that setup after rescue.
        // PAC pointers below are *addresses on the other Pico*.
        const MAGIC: u32 = 0xb007_c0d3;
        const RAM_IMAGE: u32 = 3;
        let wd = pac::WATCHDOG;
        self.store(wd.ctrl().as_ptr() as u32, 0);
        self.store(pac::PSM.wdsel().as_ptr() as u32, !1);
        self.store(wd.scratch2().as_ptr() as u32, SRAM);
        self.store(wd.scratch3().as_ptr() as u32, IMAGE.len() as u32);
        self.store(wd.scratch6().as_ptr() as u32, RAM_IMAGE);
        self.store(wd.scratch7().as_ptr() as u32, MAGIC);
        self.store(wd.scratch4().as_ptr() as u32, MAGIC);
        self.store(wd.scratch5().as_ptr() as u32, MAGIC ^ MAGIC.wrapping_neg());
        self.store(wd.load().as_ptr() as u32, 2000);
        let tick = pac::TICKS.watchdog_ctrl().as_ptr() as u32;
        if self.fetch(tick) & 1 == 0 {
            self.store(pac::TICKS.watchdog_cycles().as_ptr() as u32, 12);
            self.store(tick, 1);
        }
        self.store(pac::SYSCFG.auxctrl().as_ptr() as u32 | 0x2000, 1);
        self.store(wd.ctrl().as_ptr() as u32, 1 << 30);
        self.read(DP_RDBUFF);
    }
}

// Initial provisioning streams through a 64 KiB H8 mailbox. A ROM-booted
// PCM SRAM worker calls flash routines while PCM core 1 stays parked.
#[cfg(feature = "flash-programmer")]
pub fn program(clk: Peri<'static, PIN_10>, io: Peri<'static, PIN_11>) -> ! {
    let mut swd = Swd {
        clock: Output::new(clk, Level::Low),
        data: Flex::new(io),
    };
    swd.data.set_pull(Pull::Up);
    swd.connect();
    assert!(
        IMAGE.len() <= 0x50000,
        "PCM image overlaps flash worker buffer"
    );
    swd.upload();
    swd.store(pac::WATCHDOG.scratch0().as_ptr() as u32, 0x464c5348);
    swd.boot_ram();
    // Reconnect MEM-AP without resetting the now-running worker.
    delay_us(100_000);
    swd.power_on();
    swd.write(DP_SELECT, 0x2d00);
    swd.write(AP_CSW, 0x02000012);
    loop {
        crate::flash_ready();
        let offset = unsafe { core::ptr::read_volatile(core::ptr::addr_of!(crate::FLASH_OFFSET)) };
        assert!(offset < 0x400000 && offset % 65536 == 0);
        let bytes = unsafe {
            core::slice::from_raw_parts(core::ptr::addr_of!(crate::FLASH_BLOCK).cast::<u8>(), 65536)
        };
        let start = now();
        while swd.fetch(0x20060000) != 1 {
            assert!(
                now().wrapping_sub(start) < 10_000_000,
                "PCM flash worker startup"
            );
        }
        swd.put(0x20050000, bytes);
        swd.store(0x20060004, offset);
        swd.store(0x20060000, 2);
        let start = now();
        loop {
            let status = swd.fetch(0x20060000);
            if status == 1 {
                break;
            }
            assert_eq!(status, 2, "PCM flash verification failed");
            assert!(
                now().wrapping_sub(start) < 10_000_000,
                "PCM flash worker timeout"
            );
        }
        unsafe {
            core::ptr::write_volatile(
                core::ptr::addr_of_mut!(crate::FLASH_COMPLETED),
                offset / 65536 + 1,
            );
        }
    }
}

#[cfg(feature = "flash-programmer")]
impl Swd {
    fn put(&mut self, addr: u32, bytes: &[u8]) {
        for (block, bytes) in bytes.chunks(1024).enumerate() {
            self.write(AP_TAR, addr + block as u32 * 1024);
            for chunk in bytes.chunks_exact(4) {
                self.write(AP_DRW_WRITE, word(chunk));
            }
        }
    }
}
