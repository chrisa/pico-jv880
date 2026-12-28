#![no_std]
#![no_main]
mod clock;
mod flash_protocol;
mod lcd;
mod pcm_boot;
mod programmer_display;
use embassy_rp::pac;
use flash_protocol::*;

const SYS_HZ: u32 = 150_000_000;
fn now() -> u32 {
    pac::TIMER0.timerawl().read()
}

#[no_mangle]
pub static mut FLASH_MAILBOX: [u32; MAILBOX_WORDS] = [0; MAILBOX_WORDS];

fn mailbox_read(index: usize) -> u32 {
    // Aligned atomic control words are shared with the LCD core and debugger.
    unsafe {
        core::sync::atomic::AtomicU32::from_ptr(
            core::ptr::addr_of_mut!(FLASH_MAILBOX)
                .cast::<u32>()
                .add(index),
        )
        .load(core::sync::atomic::Ordering::Acquire)
    }
}
fn mailbox_write(index: usize, value: u32) {
    unsafe {
        core::sync::atomic::AtomicU32::from_ptr(
            core::ptr::addr_of_mut!(FLASH_MAILBOX)
                .cast::<u32>()
                .add(index),
        )
        .store(value, core::sync::atomic::Ordering::Release);
    }
}
fn fail(error: u32, detail: u32) -> ! {
    mailbox_write(ERROR, error);
    mailbox_write(DETAIL, detail);
    cortex_m::asm::dmb();
    mailbox_write(STATUS, FAILED);
    loop {
        cortex_m::asm::wfe();
    }
}

#[cortex_m_rt::entry]
fn main() -> ! {
    mailbox_write(STAGE, STAGE_INIT);
    mailbox_write(MAGIC, MAGIC_VALUE);
    rtt_target::rtt_init_print!();
    let p = clock::init(SYS_HZ, 1100);
    programmer_display::start(
        p.CORE1, p.PIN_4, p.PIN_5, p.PIN_6, p.PIN_7, p.PIN_8, p.PIN_9,
    );
    pcm_boot::program(p.PIN_10, p.PIN_11)
}
#[panic_handler]
fn panic(info: &core::panic::PanicInfo) -> ! {
    rtt_target::rprintln!("programmer failed: {}", info);
    fail(ERR_PANIC, 0)
}
