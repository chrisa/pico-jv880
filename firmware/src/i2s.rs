//! PCM Pico PIO0 generates both clocks. One FIFO word is one stereo frame.
use embassy_rp::{
    bind_interrupts,
    peripherals::{PIN_13, PIN_14, PIN_15, PIO0},
    pio::{
        program::pio_asm, Config, Direction, FifoJoin, InterruptHandler, Pio, ShiftConfig,
        ShiftDirection, StateMachine,
    },
    Peri,
};

bind_interrupts!(struct Irqs {
    PIO0_IRQ_0 => InterruptHandler<PIO0>;
});

// Leave room for the word pulled into the output shift register on enable.
const QUEUED_FRAMES: u8 = 5;

pub struct Audio {
    sm: StateMachine<'static, PIO0, 0>,
    pub stalls: u32,
    pub drops: u32,
    pub peak: u32,
}

impl Audio {
    pub fn new(
        pio: Peri<'static, PIO0>,
        data: Peri<'static, PIN_13>,
        bclk: Peri<'static, PIN_14>,
        ws: Peri<'static, PIN_15>,
    ) -> Self {
        let mut pio = Pio::new(pio, Irqs);
        let data = pio.common.make_pio_pin(data);
        let bclk = pio.common.make_pio_pin(bclk);
        let ws = pio.common.make_pio_pin(ws);
        // Side bits are WS:BCLK. Change data on falling edges. WS switches
        // on the preceding word's LSB, one bit before the next MSB.
        let program = pio_asm!(
            ".side_set 2",
            ".wrap_target",
            "set x, 14       side 0b01",
            "left:",
            "out pins, 1     side 0b00",
            "jmp x-- left    side 0b01",
            "out pins, 1     side 0b10",
            "set x, 14       side 0b11",
            "right:",
            "out pins, 1     side 0b10",
            "jmp x-- right   side 0b11",
            "out pins, 1     side 0b00",
            ".wrap",
        );
        let loaded = pio.common.load_program(&program.program);
        let mut cfg = Config::default();
        cfg.use_program(&loaded, &[&bclk, &ws]);
        cfg.set_out_pins(&[&data]);
        cfg.fifo_join = FifoJoin::TxOnly;
        cfg.shift_out = ShiftConfig {
            auto_fill: true,
            threshold: 32,
            direction: ShiftDirection::Left,
        };
        // 64 instructions/frame. Use the actual PLL clock after overclocking.
        // At 400 MHz the 16.8 divider is exactly 195 + 80/256.
        cfg.clock_divider = ((crate::SYS_HZ / 8_000) as u16).into();
        cfg.clock_divider >>= 8;
        let mut sm = pio.sm0;
        sm.set_config(&cfg);
        sm.set_pin_dirs(Direction::Out, &[&data, &bclk, &ws]);
        Self {
            sm,
            stalls: 0,
            drops: 0,
            peak: 0,
        }
    }

    pub fn start(&mut self) {
        // Prime the joined TX FIFO with silence. Keep clocks running across
        // subsequent emulated resets, including the benchmark phase changes.
        let prime = QUEUED_FRAMES + u8::from(!self.sm.is_enabled());
        while self.sm.tx().level() < prime {
            self.sm.tx().push(0);
        }
        self.sm.set_enable(true);
        self.sm.tx().stalled();
        self.clear_stats();
    }

    // Each autopull removes one stereo frame. Level retains multiple missed
    // pulls, unlike a single PIO flag. Only this core writes the FIFO.
    #[inline]
    pub fn frames_due(&mut self) -> u8 {
        QUEUED_FRAMES.saturating_sub(self.sm.tx().level())
    }

    pub fn clear_stats(&mut self) {
        self.stalls = 0;
        self.drops = 0;
        self.peak = 0;
    }

    #[inline]
    pub fn submit(&mut self, pair: [u32; 2]) {
        let tx = self.sm.tx();
        self.stalls += u32::from(tx.stalled());
        // MAX98357A supports 32 kHz but not 64 kHz. The two outputs of
        // this PCM step share one mix, with low-bit error feedback.
        let frame = average_pair(pair);
        if tx.try_push(frame) {
            let l = ((frame >> 16) as i16).unsigned_abs();
            let r = (frame as i16).unsigned_abs();
            self.peak = self.peak.max(u32::from(l.max(r)));
        } else {
            self.drops += 1;
        }
    }
}

fn average_pair([a, b]: [u32; 2]) -> u32 {
    // Widen each signed channel before adding. Round halfway cases up.
    let mean = |x: u32, y: u32| {
        let sum = i32::from(x as i16) + i32::from(y as i16);
        u32::from(((sum + 1) >> 1) as u16)
    };
    (mean(a >> 16, b >> 16) << 16) | mean(a, b)
}
