//! Core 0 owns the PCM SPI bus, UART0 and LCD. Only core 1 touches the H8.
use crate::{
    h8_panel::{Controls, Display, Panel, Port},
    now, spi_wire, SYS_HZ,
};
use core::{
    hint::spin_loop,
    ptr::addr_of_mut,
    sync::atomic::{compiler_fence, Ordering},
};
use embassy_rp::{
    gpio::{Input, Level, Output, Pull},
    multicore::{spawn_core1, Stack},
    pac::{
        self,
        dma::vals::{DataSize, TreqSel},
    },
};
use heapless::spsc::{Consumer, Producer, Queue};
use jv880_core::{
    pcm_link::{
        captures_read_latch, read_latch_byte, Command, PcmLink, Reply, TimedPacket, PACKET_ACCESSES,
    },
    state::LcdState,
};
use rtt_target::rprintln;

type Request = (Command, u32);
type Response = (u8, u32);

pub fn start(p: embassy_rp::Peripherals) -> ! {
    static mut STACK: Stack<16384> = Stack::new();
    static mut REQUESTS: Queue<Request, 256> = Queue::new();
    static mut REPLIES: Queue<Response, 2> = Queue::new();
    static mut MIDI: Queue<u8, 512> = Queue::new();
    static mut LCD: Queue<LcdState, 4> = Queue::new();
    // SAFETY: main calls this once, before starting core 1. Each endpoint
    // has one owner and the core 1 stack is never accessed by core 0 again.
    let (stack, (tx, requests), (replies, rx), (midi, input), (lcd, screens)) = unsafe {
        (
            &mut *addr_of_mut!(STACK),
            (&mut *addr_of_mut!(REQUESTS)).split(),
            (&mut *addr_of_mut!(REPLIES)).split(),
            (&mut *addr_of_mut!(MIDI)).split(),
            (&mut *addr_of_mut!(LCD)).split(),
        )
    };
    #[cfg(feature = "h8-boot")]
    crate::pcm_boot::load(p.PIN_10, p.PIN_11);
    let display = Display::new(
        Output::new(p.PIN_4, Level::Low),
        Output::new(p.PIN_5, Level::Low),
        [
            Output::new(p.PIN_6, Level::Low),
            Output::new(p.PIN_7, Level::Low),
            Output::new(p.PIN_8, Level::Low),
            Output::new(p.PIN_9, Level::Low),
        ],
    );
    Panel::init_uart(p.UART0, p.PIN_1);
    let mut panel = Panel {
        controls: Controls::new([
            Input::new(p.PIN_2, Pull::Up),
            Input::new(p.PIN_3, Pull::Up),
            Input::new(p.PIN_12, Pull::Up),
            Input::new(p.PIN_13, Pull::Up),
            Input::new(p.PIN_14, Pull::Up),
            Input::new(p.PIN_15, Pull::Up),
            Input::new(p.PIN_22, Pull::Up),
            Input::new(p.PIN_26, Pull::Up),
            Input::new(p.PIN_27, Pull::Up),
            Input::new(p.PIN_28, Pull::Up),
        ]),
        midi,
        screens,
        display,
        bytes: 0,
        errors: 0,
        dropped: 0,
    };
    if !cfg!(feature = "h8-midi") {
        // Check UART0, its divisor and the inter-core MIDI queue without
        // injecting synthetic bytes into the physical input.
        let start = now();
        for byte in [0x90, 48, 100] {
            pac::UART0.uartdr().write(|w| w.set_data(byte));
        }
        while panel.bytes < 3 {
            panel.poll_midi();
            assert!(now().wrapping_sub(start) < 5_000, "UART loopback timed out");
        }
        rprintln!(
            "UART0 internal loopback 3 bytes in {} us",
            now().wrapping_sub(start)
        );
    }
    let ready = Input::new(p.PIN_21, Pull::Down);
    let irq = Input::new(p.PIN_20, Pull::Down);
    // SPI0 at up to 10 MHz. Mode 0 uses hardware FSS, pulsed between 16-bit words.
    let _bus = (
        p.SPI0, p.PIN_16, p.PIN_17, p.PIN_18, p.PIN_19, p.DMA_CH0, p.DMA_CH1,
    );
    spi_wire::configure(false, (SYS_HZ.div_ceil(20_000_000) * 2) as u8);
    spi_wire::spi_pin(17, true);
    pac::SPI0.dmacr().write(|w| {
        w.set_rxdmae(true);
        w.set_txdmae(true);
    });
    rprintln!("Core 0 ready, waiting for PCM");
    #[cfg(feature = "h8-boot")]
    let boot = now();
    while ready.is_low() {
        panel.poll_midi();
        #[cfg(feature = "h8-boot")]
        assert!(
            now().wrapping_sub(boot) < 5_000_000,
            "PCM failed to assert READY after SRAM boot"
        );
    }
    let mut reset = TimedPacket::EMPTY;
    assert!(reset.push(Command::Reset, 0));
    transfer(&ready, &mut panel, &reset);
    rprintln!("PCM reset acknowledged, launching H8 on core 1");
    let controller = Controller {
        tx,
        rx,
        irq,
        epoch: 0,
        offset_us: 0,
        latch: 0,
        timing: Default::default(),
    };
    let port = Port {
        midi: input,
        lcd,
        wheel: 0,
    };
    spawn_core1(p.CORE1, stack, move || crate::run(controller, port));
    service(ready, panel, requests, replies)
}

// Synchronous transfers are confined to core 0. Keep UART reception alive
// while a register read waits for the renderer to reach its timestamp.
fn transfer(ready: &Input<'_>, panel: &mut Panel, packet: &TimedPacket) -> Response {
    let start = now();
    while ready.is_low() {
        panel.poll_midi();
        assert!(now().wrapping_sub(start) < 1_000_000, "PCM READY stuck low");
    }
    dma(&packet.words, &mut [0; jv880_core::pcm_link::PACKET_WORDS]);
    while ready.is_high() {
        panel.poll_midi();
        assert!(
            now().wrapping_sub(start) < 1_000_000,
            "PCM READY stuck high"
        );
    }
    let mut reply = [0; 3];
    dma(&[0; 3], &mut reply);
    assert_eq!(reply[0] & 0xff00, 0x5500, "PCM timed SPI reply");
    (
        reply[0] as u8,
        u32::from(reply[1]) | (u32::from(reply[2]) << 16),
    )
}

fn dma<const N: usize>(tx: &[u16; N], rx: &mut [u16; N]) {
    let spi = pac::SPI0.dr().as_ptr() as u32;
    let receive = pac::DMA.ch(0);
    let send = pac::DMA.ch(1);
    receive.read_addr().write_value(spi);
    receive.write_addr().write_value(rx.as_mut_ptr() as u32);
    send.read_addr().write_value(tx.as_ptr() as u32);
    send.write_addr().write_value(spi);
    compiler_fence(Ordering::SeqCst);
    for (index, channel, request) in [(0, receive, TreqSel::SPI0_RX), (1, send, TreqSel::SPI0_TX)] {
        channel.trans_count().write(|w| w.set_count(N as u32));
        channel.ctrl_trig().write(|w| {
            w.set_treq_sel(request);
            w.set_data_size(DataSize::SIZE_HALFWORD);
            w.set_incr_read(index == 1);
            w.set_incr_write(index == 0);
            w.set_chain_to(index);
            w.set_irq_quiet(true);
            w.set_en(true);
        });
    }
    while receive.ctrl_trig().read().busy()
        || send.ctrl_trig().read().busy()
        || pac::SPI0.sr().read().bsy()
    {
        spin_loop();
    }
    compiler_fence(Ordering::SeqCst);
    core::hint::black_box(tx);
}

fn service(
    ready: Input<'static>,
    mut panel: Panel,
    mut requests: Consumer<'static, Request>,
    mut replies: Producer<'static, Response>,
) -> ! {
    let mut writes = TimedPacket::EMPTY;
    let mut bursts = 0u32;
    let mut sent = 0u32;
    let mut wire_us = 0u32;
    #[cfg(feature = "h8-midi")]
    let mut next_report = now().wrapping_add(5_000_000);
    loop {
        let Some((command, cycle)) = requests.dequeue() else {
            panel.poll();
            continue;
        };
        #[cfg(feature = "h8-midi")]
        if (now().wrapping_sub(next_report) as i32) >= 0 {
            rprintln!("Live H8 uptime_ms={} wire_cycle={} SPI writes={} bursts={} midi={} errors={} dropped={} lcd_updates={}",
                now() / 1000, cycle, sent, bursts, panel.bytes, panel.errors, panel.dropped, panel.display.updates);
            next_report = now().wrapping_add(5_000_000);
        }
        let posted = matches!(command, Command::Write(..));
        if posted && writes.push(command, cycle) && writes.len() < PACKET_ACCESSES {
            continue;
        }
        if command == Command::Step
            && (writes.is_empty() || cycle.wrapping_sub(writes.base_cycle()) < 10_000)
        {
            continue;
        }
        if !writes.is_empty() {
            let retry = posted && writes.len() < PACKET_ACCESSES;
            let start = now();
            transfer(&ready, &mut panel, &writes);
            wire_us += now().wrapping_sub(start);
            bursts += 1;
            sent += writes.len() as u32;
            writes = TimedPacket::EMPTY;
            if retry {
                assert!(writes.push(command, cycle));
            }
            panel.poll();
        }
        if posted || command == Command::Step {
            continue;
        }

        // A control command or read is a FIFO barrier. All preceding write
        // bursts have been acknowledged. The PCM enforces timestamp order.
        let mut request = TimedPacket::EMPTY;
        assert!(request.push(command, cycle));
        let response = transfer(&ready, &mut panel, &request);
        if command == Command::ClearTiming {
            bursts = 0;
            sent = 0;
            wire_us = 0;
        }
        if command == Command::ChecksumByte(3) {
            rprintln!("Core 0 SPI writes={} bursts={} wire_us={} midi={} errors={} dropped={} lcd_updates={}",
                sent, bursts, wire_us, panel.bytes, panel.errors, panel.dropped, panel.display.updates);
        }
        assert!(replies.enqueue(response).is_ok());
        panel.poll();
    }
}

#[derive(Default)]
struct Timing {
    peak: usize,
    stalls: u32,
    pace_us: u32,
    reads: u32,
    cached: u32,
    read_us: u32,
    writes: u32,
    behind: u32,
    max_lag: u32,
}

pub struct Controller {
    tx: Producer<'static, Request>,
    rx: Consumer<'static, Response>,
    irq: Input<'static>,
    epoch: u32,
    offset_us: u32,
    latch: u32,
    timing: Timing,
}

impl Controller {
    fn post(&mut self, command: Command, cycle: u32) {
        if !self.tx.ready() {
            self.timing.stalls += 1;
            while !self.tx.ready() {
                spin_loop();
            }
        }
        assert!(self.tx.enqueue((command, cycle)).is_ok());
        self.timing.peak = self.timing.peak.max(self.tx.len());
    }

    fn report_writes(&mut self, phase: &str) {
        let t = &mut self.timing;
        rprintln!(
            "H8 writes {} count={} behind={} max_behind_us={}",
            phase,
            t.writes,
            t.behind,
            t.max_lag
        );
        t.writes = 0;
        t.behind = 0;
        t.max_lag = 0;
    }
}

impl PcmLink for Controller {
    fn exchange(&mut self, command: Command) -> Reply {
        self.exchange_at(command, 0)
    }

    fn exchange_at(&mut self, command: Command, cycles: u64) -> Reply {
        // Convert before truncating so the 32-bit wire timestamp can wrap
        // after 215 seconds without losing synchronization with TIMER0.
        let due = ((cycles / 20) as u32).wrapping_add(self.offset_us);
        let cycle = (cycles as u32).wrapping_add(self.offset_us.wrapping_mul(20));
        let mut data = 0;
        match command {
            Command::Step => {
                self.post(command, cycle);
                let start = now();
                let target = self.epoch.wrapping_add(due);
                // PCM free-runs even if the H8 is overloaded. Never let a
                // stream of late commands get half a u32 timestamp behind
                // (107 s at 20 MHz), where signed comparisons invert.
                // Move only future timestamps forward, leaving 10 ms of
                // catch-up. Preserve every CPU instruction and bus access.
                #[cfg(feature = "h8-midi")]
                {
                    let lag = start.wrapping_sub(target) as i32;
                    if lag > 50_000 {
                        self.offset_us = self.offset_us.wrapping_add(lag as u32 - 10_000);
                    }
                }
                let deadline = target.wrapping_sub(1000);
                if (start.wrapping_sub(deadline) as i32) < 0 {
                    while (now().wrapping_sub(deadline) as i32) < 0 {
                        spin_loop();
                    }
                    self.timing.pace_us += now().wrapping_sub(start);
                }
            }
            Command::Write(..) => {
                let lag = now().wrapping_sub(self.epoch).wrapping_sub(due) as i32;
                self.timing.writes += 1;
                if lag > 0 {
                    self.timing.behind += 1;
                    self.timing.max_lag = self.timing.max_lag.max(lag as u32);
                }
                self.post(command, cycle);
            }
            Command::Read(reg @ 0x39..=0x3b) => {
                data = read_latch_byte(self.latch, reg).unwrap();
                self.timing.cached += 1;
            }
            _ => {
                let start = now();
                self.post(command, cycle);
                let (byte, latch) = loop {
                    if let Some(response) = self.rx.dequeue() {
                        break response;
                    }
                    spin_loop();
                };
                data = byte;
                match command {
                    Command::Reset => {
                        self.epoch = now();
                        self.offset_us = 0;
                        self.latch = 0;
                    }
                    #[cfg(feature = "h8-midi")]
                    Command::ChecksumByte(0) => {
                        // The snapshot also returns PCM time in the two reply
                        // words normally used by register reads. Track drift
                        // between the two crystal clocks without another RPC.
                        let late_us = (latch.wrapping_sub(cycle) as i32) / 20;
                        self.epoch = now().wrapping_sub(due).wrapping_sub(late_us as u32);
                        if self.timing.writes >= 50_000 {
                            rprintln!(
                                "H8 emulated_ms={} offset_ms={} pcm_lag_us={} stalls={}",
                                cycles / 20_000,
                                self.offset_us / 1000,
                                late_us,
                                self.timing.stalls
                            );
                            self.timing.writes = 0;
                        }
                    }
                    Command::Read(reg) => {
                        if captures_read_latch(reg) {
                            self.latch = latch;
                        }
                        self.timing.reads += 1;
                        self.timing.read_us += now().wrapping_sub(start);
                    }
                    Command::ClearTiming => self.timing = Timing::default(),
                    Command::ClearChecksum => self.report_writes("setup"),
                    Command::ChecksumByte(3) => {
                        self.report_writes("held");
                        let t = &self.timing;
                        rprintln!("Core 1 queue_peak={} stalls={} reads={} cached={} read_wait_us={} pace_wait_us={}",t.peak,t.stalls,t.reads,t.cached,t.read_us,t.pace_us);
                    }
                    _ => {}
                }
            }
        }
        Reply {
            data,
            irq: self.irq.is_high(),
        }
    }
}
