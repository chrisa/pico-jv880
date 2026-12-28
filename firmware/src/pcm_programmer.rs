#![no_std]
#![no_main]
mod clock;
mod flash_protocol;
use embassy_rp::{pac, rom_data::*};
use flash_protocol::*;

const SYS_HZ: u32 = 150_000_000;

fn get(index: usize) -> u32 {
    unsafe { (PCM_CONTROL as *const u32).add(index).read_volatile() }
}
fn set(index: usize, value: u32) {
    unsafe { (PCM_CONTROL as *mut u32).add(index).write_volatile(value) }
}
fn publish(state: u32) {
    cortex_m::asm::dmb();
    set(PCM_STATE, state);
}
fn fail(error: u32, detail: u32) -> ! {
    set(PCM_ERROR, error);
    set(PCM_DETAIL, detail);
    publish(PCM_FAILED);
    loop {
        cortex_m::asm::wfe();
    }
}
fn now() -> u32 {
    pac::TIMER0.timerawl().read()
}

#[cortex_m_rt::entry]
fn main() -> ! {
    // Core 1 remains parked by the ROM. Establish readable XIP before HAL
    // clock initialization; afterwards no code/data depends on flash contents.
    cortex_m::interrupt::disable();
    unsafe {
        connect_internal_flash();
        flash_exit_xip();
        flash_select_xip_read_mode(0, 3); // At most 50 MHz after clock init.
        flash_flush_cache();
    }
    let _peripherals = clock::init(SYS_HZ, 1100);
    for i in 0..PCM_WORDS {
        set(i, 0);
    }
    publish(PCM_READY);
    loop {
        if get(PCM_STATE) != PCM_BUSY {
            core::hint::spin_loop();
            continue;
        }
        cortex_m::asm::dmb();
        let offset = get(PCM_OFFSET);
        let length = get(PCM_LENGTH);
        if !valid_block(offset, length) {
            fail(ERR_COMMAND, offset);
        }
        let data = unsafe { core::slice::from_raw_parts(PCM_BUFFER as *const u8, BLOCK_BYTES) };
        let crc = crc32(data);
        if crc != get(PCM_CRC) {
            fail(ERR_CRC, crc);
        }
        unsafe {
            flash_exit_xip();
            let start = now();
            flash_range_erase(offset, BLOCK_BYTES, BLOCK_BYTES as u32, 0xd8);
            set(PCM_ERASE_US, now().wrapping_sub(start));
            let start = now();
            flash_range_program(offset, data.as_ptr(), BLOCK_BYTES);
            set(PCM_PROGRAM_US, now().wrapping_sub(start));
            flash_flush_cache();
            flash_enter_cmd_xip();
            let start = now();
            for i in 0..BLOCK_BYTES / 4 {
                let expected = (PCM_BUFFER as *const u32).add(i).read_volatile();
                let actual = ((0x1000_0000 + offset) as *const u32)
                    .add(i)
                    .read_volatile();
                if actual != expected {
                    fail(ERR_VERIFY, offset + (i * 4) as u32);
                }
            }
            set(PCM_VERIFY_US, now().wrapping_sub(start));
        }
        publish(PCM_READY);
    }
}
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    fail(ERR_PANIC, 0)
}
