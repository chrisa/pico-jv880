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
#[cfg(not(feature = "flash-programmer"))]
use rtt_target::rprintln;

// Keep the payload in H8 flash, outside the code/data copied to its SRAM.
#[link_section = ".rom_assets"]
#[cfg(not(feature = "flash-programmer"))]
static IMAGE: [u8; include_bytes!(env!("JV_PCM_BIN")).len()] = *include_bytes!(env!("JV_PCM_BIN"));
#[cfg(feature = "flash-programmer")]
#[link_section = ".rom_assets"]
static IMAGE: [u8; include_bytes!(env!("JV_PCM_WORKER_BIN")).len()] =
    *include_bytes!(env!("JV_PCM_WORKER_BIN"));
const SRAM: u32 = 0x2000_0000;
const _: () = assert!(IMAGE.len() >= 8 && IMAGE.len() <= 512 * 1024 && IMAGE.len() % 4 == 0);

const DP_SELECT: u8 = 0xb1;
const DP_RDBUFF: u8 = 0xbd;
const AP_CSW: u8 = 0xa3;
const AP_TAR: u8 = 0x8b;
const AP_DRW_READ: u8 = 0x9f;
const AP_DRW_WRITE: u8 = 0xbb;
const DHCSR: u32 = 0xe000_edf0;

#[cfg(not(feature = "flash-programmer"))]
pub fn load(clk: Peri<'static, PIN_10>, io: Peri<'static, PIN_11>) {
    let mut swd = Swd {
        clock: Output::new(clk, Level::Low),
        data: Flex::new(io),
    };
    swd.data.set_pull(Pull::Up);
    let sp = word(&IMAGE[..4]);
    let reset = word(&IMAGE[4..8]);
    // PCM core 0 starts at the top of SRAM8, above the upload region.
    assert_eq!(sp, SRAM + 516 * 1024);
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

// Host streams into two H8-owned slots; PCM has one dedicated SRAM buffer.
#[cfg(feature = "flash-programmer")]
pub fn program(clk: Peri<'static, PIN_10>, io: Peri<'static, PIN_11>) -> ! {
    use crate::{flash_protocol::*, mailbox_read as get, mailbox_write as set};
    let mut swd = Swd {
        clock: Output::new(clk, Level::Low),
        data: Flex::new(io),
    };
    swd.data.set_pull(Pull::Up);
    set(STAGE, STAGE_CONNECT);
    swd.connect();
    set(STAGE, STAGE_WORKER);
    assert!(
        IMAGE.len() <= 0x10000,
        "PCM worker exceeds reserved image RAM"
    );
    swd.upload();
    // Control RAM is NOLOAD: clear stale state before starting a fresh worker.
    swd.store(PCM_CONTROL, PCM_STARTING);
    swd.boot_ram();
    delay_us(100_000);
    swd.power_on();
    swd.write(DP_SELECT, 0x2d00);
    swd.write(AP_CSW, 0x0200_0012);
    swd.wait_worker(10_000_000);
    set(STAGE, STAGE_HOST);
    cortex_m::asm::dmb();
    set(STATUS, RUNNING);
    for sequence in 0..BLOCKS {
        let index = sequence % SLOTS;
        let slot = slot(index);
        set(STAGE, STAGE_HOST);
        set(OFFSET, (sequence * BLOCK_BYTES) as u32);
        let start = now();
        while get(slot + SLOT_STATE) != READY {
            if now().wrapping_sub(start) > 60_000_000 {
                crate::fail(ERR_TIMEOUT, 0);
            }
        }
        cortex_m::asm::dmb();
        set(slot + SLOT_STATE, BUSY);
        let offset = get(slot + SLOT_OFFSET);
        let length = get(slot + SLOT_LENGTH);
        if get(slot + SLOT_SEQUENCE) != sequence as u32
            || offset != (sequence * BLOCK_BYTES) as u32
            || !valid_block(offset, length)
        {
            set(slot + SLOT_ERROR, ERR_COMMAND);
            crate::fail(ERR_COMMAND, sequence as u32);
        }
        // Host relinquished this slot until DONE; no overlapping references
        // exist while it writes the other slot through the debug MEM-AP.
        let bytes = unsafe {
            core::slice::from_raw_parts(
                core::ptr::addr_of!(crate::FLASH_MAILBOX)
                    .cast::<u8>()
                    .add(buffer(index) * 4),
                BLOCK_BYTES,
            )
        };
        let crc = crc32(bytes);
        if crc != get(slot + SLOT_CRC) {
            set(slot + SLOT_ERROR, ERR_CRC);
            crate::fail(ERR_CRC, crc);
        }
        set(STAGE, STAGE_UPLOAD);
        let start = now();
        swd.put(PCM_BUFFER, bytes);
        set(slot + SLOT_UPLOAD_US, now().wrapping_sub(start));
        swd.store(PCM_CONTROL + (PCM_OFFSET * 4) as u32, offset);
        swd.store(PCM_CONTROL + (PCM_LENGTH * 4) as u32, length);
        swd.store(PCM_CONTROL + (PCM_CRC * 4) as u32, crc);
        swd.read(DP_RDBUFF); // Drain posted writes before publishing the command.
        set(STAGE, STAGE_FLASH);
        let start = now();
        swd.store(PCM_CONTROL, PCM_BUSY);
        swd.read(DP_RDBUFF);
        swd.wait_worker(30_000_000);
        set(slot + SLOT_FLASH_US, now().wrapping_sub(start));
        for (dst, src) in [
            (SLOT_ERASE_US, PCM_ERASE_US),
            (SLOT_PROGRAM_US, PCM_PROGRAM_US),
            (SLOT_VERIFY_US, PCM_VERIFY_US),
        ] {
            set(slot + dst, swd.fetch(PCM_CONTROL + (src * 4) as u32));
        }
        set(COMPLETED, sequence as u32 + 1);
        cortex_m::asm::dmb();
        set(slot + SLOT_STATE, DONE);
    }
    swd.write_bits(0, 8);
    swd.clock.set_low();
    swd.data.set_as_input();
    cortex_m::asm::dmb();
    set(STATUS, FINISHED);
    loop {
        cortex_m::asm::wfe();
    }
}

#[cfg(feature = "flash-programmer")]
impl Swd {
    fn wait_worker(&mut self, timeout: u32) {
        use crate::flash_protocol::*;
        let start = now();
        loop {
            let state = self.fetch(PCM_CONTROL);
            if state == PCM_READY {
                return;
            }
            if state == PCM_FAILED {
                let error = self.fetch(PCM_CONTROL + (PCM_ERROR * 4) as u32);
                let detail = self.fetch(PCM_CONTROL + (PCM_DETAIL * 4) as u32);
                crate::fail(error, detail);
            }
            if state != PCM_STARTING && state != PCM_BUSY {
                crate::fail(ERR_WORKER, state);
            }
            if now().wrapping_sub(start) > timeout {
                crate::fail(ERR_TIMEOUT, state);
            }
            delay_us(1000);
        }
    }

    fn put(&mut self, addr: u32, bytes: &[u8]) {
        for (block, bytes) in bytes.chunks(1024).enumerate() {
            self.write(AP_TAR, addr + block as u32 * 1024);
            for chunk in bytes.chunks_exact(4) {
                self.write(AP_DRW_WRITE, word(chunk));
            }
            // Force completion and check sticky MEM-AP errors per burst.
            self.read(DP_RDBUFF);
            let status = self.read(0x8d);
            assert_eq!(status & 0xb2, 0, "PCM SWD sticky error {status:08x}");
        }
    }
}
