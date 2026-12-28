#![no_std]
#![no_main]

mod clock;
#[cfg(feature = "h8-async")]
mod h8_io;
#[cfg(feature = "h8-async")]
mod h8_panel;
#[cfg(feature = "h8-async")]
mod lcd;
#[cfg(feature = "h8-boot")]
mod pcm_boot;

#[cfg(feature = "h8-async")]
use h8_io::Controller;

mod spi_wire;
#[allow(dead_code)]
mod assets {
    include!(concat!(env!("OUT_DIR"), "/assets.rs"));
}

use assets::*;
use embassy_rp::pac;
use jv880_core::{pcm_link::Command, Emulator};
use rtt_target::{rprintln, rtt_init_print};

static mut EMULATOR: Emulator<'static> = Emulator::new(ROM1, ROM2, &[0]);
static mut LINK: core::mem::MaybeUninit<Controller> = core::mem::MaybeUninit::uninit();

fn now() -> u32 {
    pac::TIMER0.timerawl().read()
}

#[cortex_m_rt::entry]
fn main() -> ! {
    rtt_init_print!(rtt_target::ChannelMode::NoBlockSkip, 4096);
    let reset = pac::POWMAN.chip_reset().read();
    let p = clock::init(SYS_HZ, CORE_MV);
    rprintln!(
        "H8 start {} MHz {} mV CHIP_RESET={:08x} brownout={}",
        SYS_HZ / 1_000_000,
        CORE_MV,
        reset.0,
        reset.had_bor()
    );
    #[cfg(feature = "h8-async")]
    h8_io::start(p);
    #[cfg(not(feature = "h8-async"))]
    run(Controller::new(p.PIN_17, p.PIN_21, p.PIN_20, SYS_HZ));
}

fn run(controller: Controller, #[cfg(feature = "h8-async")] mut port: h8_panel::Port) -> ! {
    // SAFETY: Only this entrypoint on the H8 core owns the emulator and
    // link. Core 0 in the split build owns only the other queue endpoints.
    let link = unsafe { (&mut *core::ptr::addr_of_mut!(LINK)).write(controller) };
    let em = unsafe { &mut *core::ptr::addr_of_mut!(EMULATOR) };
    em.attach_pcm_link(link);
    rprintln!("H8 core {} at {} Hz", pac::SIO.cpuid().read(), SYS_HZ);
    #[cfg(feature = "h8-midi")]
    {
        em.reset(NVRAM);
        port.run(em, 128_000);
        rprintln!("H8 booted, MIDI ready={} traps={}", em.midi_ready, em.traps);
        let mut cursor = 0;
        let mut active = 0;
        loop {
            port.run(em, 16_000);
            assert_eq!(em.traps, 0);
            // Snapshot at most four times a second while processing MIDI.
            // An idle link needs no extra reads once the release tails end.
            if cursor != em.uart_read_ptr || active != 0 {
                let slots = active_slots(em);
                if cursor != em.uart_read_ptr || active != slots {
                    let received =
                        (em.uart_read_ptr.wrapping_sub(cursor)) % em.uart_buffer.len() as u32;
                    rprintln!(
                        "H8 consumed {} MIDI bytes, PCM active slots={}",
                        received,
                        slots
                    );
                }
                cursor = em.uart_read_ptr;
                active = slots;
            }
        }
    }
}

#[cfg(feature = "h8-async")]
fn active_slots(em: &mut Emulator<'_>) -> u8 {
    // The first checksum request latches the timing and audio report.
    em.remote_pcm_command(Command::ChecksumByte(0));
    #[cfg(feature = "h8-midi")]
    {
        let mut field = |n| {
            u32::from_le_bytes(core::array::from_fn(|i| {
                em.remote_pcm_command(Command::TimingByte(n + i as u8))
                    .unwrap()
            }))
        };
        rprintln!(
            "I2S backlogged_steps={} max_backlog_frames={} stalls={} drops={} peak={}",
            field(16),
            field(20),
            field(32),
            field(36),
            field(40)
        );
    }
    em.remote_pcm_command(Command::TimingByte(28)).unwrap()
}

#[panic_handler]
fn panic(info: &core::panic::PanicInfo) -> ! {
    rprintln!("PANIC: {}", info);
    loop {
        cortex_m::asm::wfe();
    }
}
