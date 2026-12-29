#![no_std]
#![no_main]

mod clock;
#[cfg(feature = "pcm-async")]
mod i2s;
#[cfg(feature = "pcm-async")]
mod pcm_async;
mod pcm_dual;
mod spi_wire;
use jv880_core::Emulator;
use rtt_target::{rprintln, rtt_init_print};

include!(concat!(env!("OUT_DIR"), "/pcm_snapshot.rs"));

const WAVE_BYTES: usize = 4 * 1024 * 1024;
const WAVE_BASE: *const u8 = 0x1000_0000 as *const u8;
static mut EMULATOR: Emulator<'static> = Emulator::new(&[], &[], &[]);

fn wave_flash() -> &'static [u8] {
    let modes = [(3, 100_000_000), (2, 100_000_000), (0, 50_000_000)];
    for (mode, max_hz) in modes {
        let divider = SYS_HZ.div_ceil(max_hz).max(2) as u8;
        // SAFETY: This image runs entirely in SRAM. Core 1 has yet to start,
        // no flash slice exists, and nothing else accesses XIP here.
        let hash = unsafe {
            use embassy_rp::rom_data::{flash_flush_cache, flash_select_xip_read_mode};
            flash_select_xip_read_mode(mode, divider);
            flash_flush_cache();
            (0..WAVE_BYTES).fold(0x811c9dc5u32, |hash, offset| {
                let byte = core::ptr::read_volatile(WAVE_BASE.add(offset));
                (hash ^ u32::from(byte)).wrapping_mul(0x01000193)
            })
        };
        if hash == FLASH_HASH {
            rprintln!(
                "waveform flash verified, XIP mode={} divider={}",
                mode,
                divider
            );
            // SAFETY: The validated region remains mapped and immutable.
            return unsafe { core::slice::from_raw_parts(WAVE_BASE, WAVE_BYTES) };
        }
        rprintln!("XIP mode={} waveform hash={:08x}", mode, hash);
    }
    panic!("waveform flash differs from local ROM image");
}

#[cortex_m_rt::entry]
fn main() -> ! {
    rtt_init_print!(rtt_target::ChannelMode::NoBlockSkip, 4096);
    // SAFETY: No application code or state resides in flash. Put XIP into a
    // known readable state before clock::init performs its dummy flash read.
    unsafe {
        use embassy_rp::rom_data::{connect_internal_flash, flash_enter_cmd_xip, flash_exit_xip};
        connect_internal_flash();
        flash_exit_xip();
        flash_enter_cmd_xip();
    }
    let peripherals = clock::init(SYS_HZ, CORE_MV);
    let waves = wave_flash();
    pcm_dual::start(peripherals.CORE1);
    // SAFETY: Only core 0 owns the emulator.
    let em = unsafe { &mut *core::ptr::addr_of_mut!(EMULATOR) };
    em.waves = waves;

    #[cfg(feature = "pcm-async")]
    pcm_async::server(
        em,
        i2s::Audio::new(
            peripherals.PIO0,
            peripherals.PIN_13,
            peripherals.PIN_14,
            peripherals.PIN_15,
        ),
        peripherals.PIN_20,
        peripherals.PIN_21,
        peripherals.DMA_CH0,
        peripherals.DMA_CH1,
    );
}

#[panic_handler]
fn panic(info: &core::panic::PanicInfo) -> ! {
    rprintln!("PANIC: {}", info);
    loop {
        cortex_m::asm::wfe();
    }
}

#[cfg(feature = "pcm-picoem")]
#[path = "../../bench/picoem/restore.rs"]
mod restore;

// Enter directly from the simulator. Retain the normal worker via main.
#[cfg(feature = "pcm-picoem")]
#[no_mangle]
pub extern "C" fn benchmark(slots: usize) -> ! {
    use jv880_core::state::PcmState;
    let em = unsafe { &mut *core::ptr::addr_of_mut!(EMULATOR) };
    em.waves = unsafe { core::slice::from_raw_parts(WAVE_BASE, WAVE_BYTES) };
    em.pcm = include!(concat!(env!("OUT_DIR"), "/chord.rs"));
    restore::live_registers(em);
    loop {
        em.pcm_update_live(em.pcm.cycles + 1, slots, pcm_dual::render);
        #[cfg(feature = "pcm-profile")]
        jv880_core::pcm_trace_stage(0, 6);
        unsafe {
            core::ptr::write_volatile(
                core::ptr::addr_of_mut!(REPORT),
                [
                    em.output[0],
                    em.output[1],
                    em.live_voice_mask(),
                    em.frames as u32,
                ],
            );
        }
    }
}

#[cfg(feature = "pcm-picoem")]
#[no_mangle]
static mut REPORT: [u32; 4] = [0; 4];
