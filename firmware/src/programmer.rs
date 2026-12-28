#![no_std]
#![no_main]
mod clock;
mod pcm_boot;
use embassy_rp::pac;
const SYS_HZ: u32 = 150_000_000;
fn now() -> u32 {
    pac::TIMER0.timerawl().read()
}
#[no_mangle]
static mut FLASH_BLOCK: [u32; 16384] = [0; 16384];
#[no_mangle]
static mut FLASH_OFFSET: u32 = 0;
#[no_mangle]
pub static mut FLASH_COMPLETED: u32 = 0;
#[inline(never)]
#[no_mangle]
extern "C" fn flash_ready() {
    cortex_m::asm::nop();
}
#[cortex_m_rt::entry]
fn main() -> ! {
    rtt_target::rtt_init_print!();
    let p = clock::init(SYS_HZ, 1100);
    pcm_boot::program(p.PIN_10, p.PIN_11)
}
#[panic_handler]
fn panic(info: &core::panic::PanicInfo) -> ! {
    rtt_target::rprintln!("programmer failed: {}", info);
    flash_failed()
}

#[no_mangle]
#[inline(never)]
fn flash_failed() -> ! {
    loop {
        cortex_m::asm::bkpt();
    }
}
