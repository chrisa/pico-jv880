//! Start at the rated clock, raise voltage, then change PLL_SYS from SRAM.
use embassy_rp::{
    clocks::{ClockConfig, CoreVoltage},
    pac,
};

pub fn init(hz: u32, millivolts: u32) -> embassy_rp::Peripherals {
    // RP2350's regulator interface is locked after power-up. Embassy 0.10's
    // voltage setter writes VSEL but does not unlock this interface first.
    pac::POWMAN.vreg_ctrl().modify(|w| {
        w.0 = (w.0 & 0xffff) | (0x5afe << 16);
        w.set_unlock(true);
    });
    while pac::POWMAN.vreg().read().update_in_progress() {}
    let mut initial = ClockConfig::system_freq(150_000_000).unwrap();
    initial.core_voltage = match millivolts {
        1100 => CoreVoltage::V1_10,
        1150 => CoreVoltage::V1_15,
        1200 => CoreVoltage::V1_20,
        1250 => CoreVoltage::V1_25,
        _ => CoreVoltage::V1_30,
    };
    let peripherals = embassy_rp::init(embassy_rp::config::Config::new(initial));
    while pac::POWMAN.vreg().read().update_in_progress() {}
    let initial_vsel = match millivolts {
        1100 => 11,
        1150 => 12,
        1200 => 13,
        1250 => 14,
        _ => 15,
    };
    assert_eq!(
        pac::POWMAN.vreg().read().vsel(),
        initial_vsel,
        "regulator voltage write was ignored"
    );
    if millivolts > 1300 {
        pac::POWMAN.vreg_ctrl().modify(|w| {
            w.0 = (w.0 & 0xffff) | (0x5afe << 16);
            w.set_disable_voltage_limit(true);
        });
        pac::POWMAN.vreg().modify(|w| {
            w.0 = (w.0 & 0xffff) | (0x5afe << 16);
            // Above 1.4 V the regulator steps are no longer 50 mV.
            w.set_vsel(match millivolts {
                1350 => 16,
                1400 => 17,
                1500 => 18,
                1600 => 19,
                _ => unreachable!(),
            });
        });
        while pac::POWMAN.vreg().read().update_in_progress() {}
        cortex_m::asm::delay(1_500_000);
        let expected = match millivolts {
            1350 => 16,
            1400 => 17,
            1500 => 18,
            1600 => 19,
            _ => unreachable!(),
        };
        assert_eq!(
            pac::POWMAN.vreg().read().vsel(),
            expected,
            "extended regulator voltage write was ignored"
        );
    }
    if hz == 150_000_000 {
        return peripherals;
    }
    let config = ClockConfig::system_freq(hz).expect("unachievable system clock");
    let pll_config = config.xosc.unwrap().sys_pll.unwrap();
    assert_eq!(pll_config.output_frequency(12_000_000), hz);
    // Both code and clock-changing routines execute in SRAM. Keep QSPI at or
    // below 100 MHz even when the CPU runs at 400-500 MHz.
    let divider = hz.div_ceil(100_000_000).max(2) as u8;
    cortex_m::asm::dsb();
    pac::QMI.mem(0).timing().modify(|w| {
        w.set_clkdiv(divider);
        w.set_rxdelay(divider);
    });
    // QMI requires a dummy memory access after the divider write and before
    // changing clk_sys. Use the uncached, non-allocating XIP alias to force it.
    // SAFETY: this alias maps the first readable word of the on-board flash.
    unsafe {
        core::ptr::read_volatile(0x1400_0000 as *const u32);
    }
    cortex_m::asm::dsb();
    cortex_m::asm::isb();
    cortex_m::interrupt::free(|_| {
        use pac::clocks::vals::{ClkSysCtrlAuxsrc, ClkSysCtrlSrc};
        pac::CLOCKS
            .clk_sys_ctrl()
            .modify(|w| w.set_src(ClkSysCtrlSrc::CLK_REF));
        while pac::CLOCKS.clk_sys_selected().read() != pac::clocks::regs::ClkSysSelected(1) {}
        let pll = pac::PLL_SYS;
        pll.pwr().write(|w| {
            w.set_pd(true);
            w.set_vcopd(true);
            w.set_postdivpd(true);
            w.set_dsmpd(true);
        });
        pll.cs().write(|w| w.set_refdiv(pll_config.refdiv));
        pll.fbdiv_int().write(|w| w.set_fbdiv_int(pll_config.fbdiv));
        pll.pwr().modify(|w| {
            w.set_pd(false);
            w.set_vcopd(false);
        });
        while !pll.cs().read().lock() {}
        pll.prim().write(|w| {
            w.set_postdiv1(pll_config.post_div1);
            w.set_postdiv2(pll_config.post_div2);
        });
        pll.pwr().modify(|w| w.set_postdivpd(false));
        pac::CLOCKS.clk_sys_div().write(|w| w.set_int(1));
        pac::CLOCKS.clk_sys_ctrl().modify(|w| {
            w.set_auxsrc(ClkSysCtrlAuxsrc::CLKSRC_PLL_SYS);
            w.set_src(ClkSysCtrlSrc::CLKSRC_CLK_SYS_AUX);
        });
        while pac::CLOCKS.clk_sys_selected().read() != pac::clocks::regs::ClkSysSelected(2) {}
    });
    // This harness uses TIMER0 (1 MHz from clk_ref) and RTT only. HAL's cached
    // clk_sys/peripheral frequencies still describe 150 MHz; do not add UART,
    // SPI or other clock-dependent HAL drivers here without updating them.
    peripherals
}
