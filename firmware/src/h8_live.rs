#![no_std]
#![no_main]

mod clock;

mod h8_io;
mod h8_metrics;

mod h8_panel;

mod lcd;

mod pcm_boot;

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

    h8_io::start(p);
}

fn run(controller: Controller, mut port: h8_panel::Port) -> ! {
    // SAFETY: Only this entrypoint on the H8 core owns the emulator and
    // link. Core 0 in the split build owns only the other queue endpoints.
    let link = unsafe { (&mut *core::ptr::addr_of_mut!(LINK)).write(controller) };
    let em = unsafe { &mut *core::ptr::addr_of_mut!(EMULATOR) };
    em.attach_pcm_link(link);
    rprintln!("H8 core {} at {} Hz", pac::SIO.cpuid().read(), SYS_HZ);

    {
        em.reset(NVRAM);
        port.run(em, 128_000);
        rprintln!("H8 booted, MIDI ready={} traps={}", em.midi_ready, em.traps);
        h8_metrics::reset();
        let wall_start = now();
        let emulated_start = em.mcu.cycles;
        let mut reports = 0;
        let mut cursor = 0;
        let mut active = 0;
        loop {
            let started = now();
            port.run(em, 16_000);
            h8_metrics::add(h8_metrics::RUN, now().wrapping_sub(started));
            assert_eq!(em.traps, 0);
            // Snapshot at most four times a second while processing MIDI.
            // An idle link needs no extra reads once the release tails end.
            if cursor != em.uart_read_ptr || active != 0 {
                let started = now();
                let slots = active_slots(em);
                h8_metrics::add(h8_metrics::REPORT, now().wrapping_sub(started));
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
            reports += 1;
            if reports % 4 == 0 {
                let [run, queue, read, control, pace, report] = h8_metrics::snapshot();
                rprintln!("H8 profile wall_us={} emulated_us={} run_us={} queue_us={} read_us={} control_us={} pace_us={} report_us={}",
                    now().wrapping_sub(wall_start), (em.mcu.cycles-emulated_start)/20,
                    run, queue, read, control, pace, report);
            }
        }
    }
}

fn active_slots(em: &mut Emulator<'_>) -> u8 {
    // The first checksum request latches the timing and audio report.
    em.remote_pcm_command(Command::ChecksumByte(0));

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
