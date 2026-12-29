use core::sync::atomic::{compiler_fence, Ordering};
use embassy_rp::{
    gpio::{Level, Output},
    pac::{
        self,
        dma::vals::{DataSize, TreqSel},
    },
    peripherals::{DMA_CH0, DMA_CH1, PIN_20, PIN_21},
    Peri,
};
use jv880_core::{
    pcm_link::{serve, Command, Reply, TimedPacket, PACKET_WORDS},
    Emulator,
};
use rtt_target::rprintln;

const QUEUE_LEN: usize = 128;

#[derive(Clone, Copy)]
struct Event {
    cycle: u32,
    command: Command,
}

#[derive(Clone, Copy)]
enum SpiState {
    Command,
    Pending(TimedPacket),
    Reply(u8),
}

#[derive(Default)]
struct Timing {
    writes: u32,
    late_writes: u32,
    max_write_late_cycles: u32,
    reads: u32,
    late_reads: u32,
    queue_peak: usize,
    backlogged_steps: u32,
    max_backlog_frames: u32,
    steps: u32,
}

fn reached(current: u32, deadline: u32) -> bool {
    current.wrapping_sub(deadline) as i32 >= 0
}

fn run_command(em: &mut Emulator<'_>, slots: &mut usize, command: Command) -> Reply {
    serve(em, slots, command, |em, target, slots| {
        em.pcm_update_live(target, slots, crate::pcm_dual::render);
    })
}

fn arm(rx: pac::dma::Channel, tx: pac::dma::Channel, request: *mut u16, ready: &mut Output<'_>) {
    static ZERO: u16 = 0;
    rx.write_addr().write_value(request as u32);
    rx.trans_count().write(|w| w.set_count(PACKET_WORDS as u32));
    tx.read_addr().write_value(core::ptr::addr_of!(ZERO) as u32);
    tx.trans_count().write(|w| w.set_count(PACKET_WORDS as u32));
    compiler_fence(Ordering::SeqCst);
    rx.ctrl_trig().write(|w| {
        w.set_data_size(DataSize::SIZE_HALFWORD);
        w.set_treq_sel(TreqSel::SPI0_RX);
        w.set_incr_write(true);
        w.set_chain_to(0);
        w.set_irq_quiet(true);
        w.set_en(true);
    });
    tx.ctrl_trig().write(|w| {
        w.set_data_size(DataSize::SIZE_HALFWORD);
        w.set_treq_sel(TreqSel::SPI0_TX);
        w.set_chain_to(1);
        w.set_irq_quiet(true);
        w.set_en(true);
    });
    pac::SPI0.dmacr().write(|w| {
        w.set_rxdmae(true);
        w.set_txdmae(true);
    });
    while pac::SPI0.sr().read().tfe() {
        core::hint::spin_loop();
    }
    ready.set_high();
}

fn reply(data: u8, read_latch: u32, ready: &mut Output<'_>) -> SpiState {
    pac::SPI0.dmacr().write(|w| {
        w.set_rxdmae(false);
        w.set_txdmae(false);
    });
    crate::spi_wire::send(0x5500 | u16::from(data));
    crate::spi_wire::send(read_latch as u16);
    crate::spi_wire::send((read_latch >> 16) as u16);
    ready.set_low();
    SpiState::Reply(3)
}

pub fn server(
    em: &mut Emulator<'_>,
    mut audio: crate::i2s::Audio,
    irq: Peri<'static, PIN_20>,
    ready: Peri<'static, PIN_21>,
    _rx: Peri<'static, DMA_CH0>,
    _tx: Peri<'static, DMA_CH1>,
) -> ! {
    let mut irq = Output::new(irq, Level::Low);
    let mut ready = Output::new(ready, Level::Low);
    crate::spi_wire::configure(true, 2);
    let rx = pac::DMA.ch(0);
    let tx = pac::DMA.ch(1);
    rx.read_addr().write_value(pac::SPI0.dr().as_ptr() as u32);
    tx.write_addr().write_value(pac::SPI0.dr().as_ptr() as u32);
    let mut request = [0u16; PACKET_WORDS];
    let request = request.as_mut_ptr();
    let mut state = SpiState::Command;
    static mut QUEUE: [Event; QUEUE_LEN] = [Event {
        cycle: 0,
        command: Command::Reset,
    }; QUEUE_LEN];
    // SAFETY: only the non-returning PCM server on core 0 uses this queue.
    let queue = unsafe { &mut *core::ptr::addr_of_mut!(QUEUE) };
    let mut head = 0;
    let mut queued = 0;
    let mut slots = crate::PCM_SLOTS;
    let mut last_render = None;
    let mut playing = false;
    let mut timing = Timing::default();
    let mut checksum = 0;
    let mut report = [0u32; 11];
    arm(rx, tx, request, &mut ready);
    rprintln!("Asynchronous PCM ready, {slots} slots, PIO paced at 32000 Hz");
    loop {
        if matches!(state, SpiState::Command)
            && !rx.ctrl_trig().read().busy()
            && !tx.ctrl_trig().read().busy()
            && !pac::SPI0.sr().read().bsy()
        {
            compiler_fence(Ordering::SeqCst);
            // SAFETY: The aligned request buffer is live and RX DMA is idle.
            let words = core::array::from_fn(|index| unsafe { request.add(index).read_volatile() });
            let packet = TimedPacket::decode(words).expect("invalid timed PCM packet");
            state = SpiState::Pending(packet);
        }

        // Commit queued writes in bus order before the next render boundary.
        // If H8 missed that boundary, apply the write at the next opportunity.
        while queued != 0 && reached(em.pcm.cycles as u32, queue[head].cycle) {
            run_command(em, &mut slots, queue[head].command);
            head = (head + 1) % QUEUE_LEN;
            queued -= 1;
        }

        if let SpiState::Pending(packet) = state {
            let (command, cycle) = packet.event(0).unwrap();
            let late = last_render.filter(|&last| reached(last, cycle));
            match command {
                Command::Reset => {
                    run_command(em, &mut slots, Command::Reset);
                    slots = crate::PCM_SLOTS;
                    queued = 0;
                    head = 0;
                    last_render = None;
                    timing = Timing::default();
                    audio.start();
                    playing = true;
                    irq.set_low();
                    state = reply(0, em.pcm.read_latch, &mut ready);
                }
                Command::Write(..) if queued + packet.len() <= QUEUE_LEN => {
                    for index in 0..packet.len() {
                        let (command, cycle) = packet.event(index).unwrap();
                        timing.writes += 1;
                        if let Some(last) = last_render.filter(|&last| reached(last, cycle)) {
                            timing.late_writes += 1;
                            timing.max_write_late_cycles =
                                timing.max_write_late_cycles.max(last.wrapping_sub(cycle));
                        }
                        if queued == 0 && reached(em.pcm.cycles as u32, cycle) {
                            run_command(em, &mut slots, command);
                        } else {
                            queue[(head + queued) % QUEUE_LEN] = Event { command, cycle };
                            queued += 1;
                            timing.queue_peak = timing.queue_peak.max(queued);
                        }
                    }
                    state = reply(0, em.pcm.read_latch, &mut ready);
                }
                Command::Write(..) => {} // Backpressure only the H8 when full.
                command if queued == 0 && reached(em.pcm.cycles as u32, cycle) => {
                    let data = match command {
                        Command::ClearTiming => {
                            audio.clear_stats();
                            timing = Timing::default();
                            0
                        }
                        Command::ChecksumByte(index) => {
                            if index == 0 {
                                checksum = em.checksum;
                                report = [
                                    timing.writes,
                                    timing.late_writes,
                                    timing.max_write_late_cycles / 20,
                                    timing.steps,
                                    timing.backlogged_steps,
                                    timing.max_backlog_frames,
                                    timing.queue_peak as u32,
                                    jv880_core::workload::active_masked_voices(
                                        em,
                                        em.live_voice_mask(),
                                    ),
                                    audio.stalls,
                                    audio.drops,
                                    audio.peak,
                                ];
                                audio.peak = 0;
                            }
                            checksum.to_le_bytes()[index as usize]
                        }
                        Command::TimingByte(index) => {
                            report[(index / 4) as usize].to_le_bytes()[(index % 4) as usize]
                        }
                        Command::Read(_) => {
                            timing.reads += 1;
                            timing.late_reads += u32::from(late.is_some());
                            run_command(em, &mut slots, command).data
                        }
                        _ => run_command(em, &mut slots, command).data,
                    };
                    irq.set_level(if em.ga_int[5] != 0 {
                        Level::High
                    } else {
                        Level::Low
                    });
                    let extra = if command == Command::ChecksumByte(0) {
                        em.pcm.cycles as u32
                    } else {
                        em.pcm.read_latch
                    };
                    state = reply(data, extra, &mut ready);
                    if command == Command::ChecksumByte(3) {
                        rprintln!(
                            "PCM timed writes={} late={} max_late_us={} reads={} late_reads={} queue_peak={} steps={} backlogged_steps={} max_backlog_frames={}",
                            timing.writes, timing.late_writes, timing.max_write_late_cycles / 20,
                            timing.reads, timing.late_reads, timing.queue_peak, timing.steps,
                            timing.backlogged_steps, timing.max_backlog_frames,
                        );
                    }
                }
                _ => {}
            }
        }

        // Apply due register traffic first, then replenish one consumed
        // frame before servicing the next SPI transaction. Recheck commands
        // between catch-up steps so reads see the correct chip boundary.
        if playing && audio.frames_due() != 0 {
            last_render = Some(em.pcm.cycles as u32);
            let result = run_command(em, &mut slots, Command::Step);
            audio.submit(em.output);
            irq.set_level(if result.irq { Level::High } else { Level::Low });
            timing.steps += 1;
            let backlog = u32::from(audio.frames_due());
            if backlog != 0 {
                timing.backlogged_steps += 1;
                timing.max_backlog_frames = timing.max_backlog_frames.max(backlog);
            }
        }

        if let SpiState::Reply(mut remaining) = state {
            while remaining != 0 && pac::SPI0.sr().read().rne() {
                pac::SPI0.dr().read();
                remaining -= 1;
            }
            if remaining == 0 && !pac::SPI0.sr().read().bsy() {
                arm(rx, tx, request, &mut ready);
                state = SpiState::Command;
            } else {
                state = SpiState::Reply(remaining);
            }
        }
    }
}
