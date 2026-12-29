//! SPI0 wiring shared by the H8 and PCM boards.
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

pub fn send(word: u16) {
    while !pac::SPI0.sr().read().tnf() {
        core::hint::spin_loop();
    }
    pac::SPI0.dr().write(|w| w.set_data(word));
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
