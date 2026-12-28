//! SPI0 wiring shared by the link probe and PCM benchmark.
use embassy_rp::pac;

pub(crate) fn spi_pin(pin: usize, pull_up: bool) {
    pac::PADS_BANK0.gpio(pin).modify(|w| {
        w.set_iso(false);
        w.set_ie(true);
        w.set_od(false);
        w.set_pue(pull_up);
        w.set_pde(false);
        w.set_schmitt(true);
    });
    pac::IO_BANK0.gpio(pin).ctrl().write(|w| w.set_funcsel(1));
}

#[cfg(any(
    feature = "link-test",
    all(feature = "h8-live", not(feature = "h8-async")),
    feature = "pcm-live"
))]
pub fn send(word: u16) {
    while !pac::SPI0.sr().read().tnf() {
        core::hint::spin_loop();
    }
    pac::SPI0.dr().write(|w| w.set_data(word));
}

#[cfg(any(feature = "link-test", feature = "pcm-spi"))]
pub fn init(peripheral: bool) {
    configure(peripheral, if peripheral { 2 } else { 126 });
}

pub fn configure(peripheral: bool, divider: u8) {
    for pin in [16, 18, 19] {
        spi_pin(pin, false);
    }
    if peripheral {
        spi_pin(17, true);
    }
    pac::SPI0.cr1().write(|w| w.set_ms(peripheral));
    pac::SPI0.cpsr().write(|w| w.set_cpsdvsr(divider));
    pac::SPI0.cr0().write(|w| w.set_dss(15));
    pac::SPI0.cr1().modify(|w| w.set_sse(true));
}

#[cfg(any(feature = "link-dma", feature = "pcm-spi"))]
pub const BURST_WORDS: usize = 32;

#[cfg(any(feature = "link-dma", feature = "pcm-spi"))]
pub fn outbound(sequence: u16, offset: usize) -> u16 {
    sequence ^ (offset as u16).wrapping_mul(40503)
}

#[cfg(any(feature = "link-dma", feature = "pcm-spi"))]
pub fn inbound(offset: usize) -> u16 {
    (offset as u16).wrapping_mul(3571) ^ 0x572e
}

/// Polling controller for the DMA load test. The PCM side uses DMA.
#[cfg(feature = "link-dma")]
pub fn dma_controller(
    cs: embassy_rp::Peri<'static, embassy_rp::peripherals::PIN_17>,
    irq: embassy_rp::Peri<'static, embassy_rp::peripherals::PIN_20>,
    ready: embassy_rp::Peri<'static, embassy_rp::peripherals::PIN_21>,
) -> ! {
    use embassy_rp::gpio::{Input, Level, Output, Pull};
    use rtt_target::rprintln;

    let mut cs = Output::new(cs, Level::High);
    let irq = Input::new(irq, Pull::Down);
    let ready = Input::new(ready, Pull::Down);
    let mut sequence = 0u16;
    rprintln!("Waiting for PCM DMA READY");
    loop {
        while ready.is_low() {
            core::hint::spin_loop();
        }
        let interrupt = irq.is_high();
        for offset in 0..BURST_WORDS {
            cs.set_low();
            send(outbound(sequence, offset));
            while !pac::SPI0.sr().read().rne() || pac::SPI0.sr().read().bsy() {
                core::hint::spin_loop();
            }
            cs.set_high();
            assert_eq!(
                pac::SPI0.dr().read().data(),
                inbound(offset),
                "PCM DMA reply {sequence}/{offset}"
            );
        }
        while irq.is_high() == interrupt {
            core::hint::spin_loop();
        }
        sequence = sequence.wrapping_add(1);
        if sequence % 256 == 0 {
            rprintln!(
                "SPI DMA controller: {} bursts, each {} words",
                sequence,
                BURST_WORDS
            );
        }
    }
}
