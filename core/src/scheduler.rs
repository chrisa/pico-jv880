//! Advance between peripheral events without changing instruction boundaries.
use crate::{constants::*, Emulator};

// TIMER_Clock compares the old counter, then adds six or resets it. Return
// the number of increments that cannot match. A zero compare with its flag
// already set and its IRQ disabled has no further effect (counter stays zero).
#[inline]
fn quiet_ticks(counter: u16, compare: u16, flag: bool, irq: bool) -> u32 {
    if compare == 0 && flag && !irq && counter == 0 {
        return u32::MAX;
    }
    (4 * u32::from(compare))
        .saturating_sub(u32::from(counter))
        .div_ceil(6)
}

impl Emulator<'_> {
    fn quiet_slices(&self, cpi: u32) -> u16 {
        // Single-step the short intervals with the 8-bit timer enabled.
        if self.timer8_enabled {
            return 0;
        }
        // Both ADC completion and PCM update use strict '>' cycle tests.
        let mut until = self.pcm.cycles;
        if self.dev_register[DEV_ADCSR as usize] & 32 != 0 {
            until = until.min(self.analog_end_time);
        }
        // UART uses '>='. Allow pending MIDI to wait for its receive
        // deadline without forcing every intervening slice to single-step.
        let scr = self.dev_register[DEV_SCR as usize];
        let ssr = self.dev_register[DEV_SSR as usize];
        if self.uart_read_ptr != self.uart_write_ptr && scr & 16 != 0 && ssr & 64 == 0 {
            until = until.min(self.uart_rx_delay.saturating_sub(1));
        }
        if scr & 32 != 0 && ssr & 128 == 0 {
            until = until.min(self.uart_tx_delay.saturating_sub(1));
        }
        let cycles = until.saturating_sub(self.mcu.cycles).min(u16::MAX as u64) as u32;
        (cycles / cpi)
            .min(quiet_ticks(
                self.timer0_frc,
                self.timer0_ocra,
                self.timer0_ocfa,
                self.timer0_ociea,
            ))
            .min(quiet_ticks(
                self.timer1_frc,
                self.timer1_ocra,
                self.timer1_ocfa,
                self.timer1_ociea,
            ))
            .min(quiet_ticks(
                self.timer2_frc,
                self.timer2_ocra,
                self.timer2_ocfa,
                self.timer2_ociea,
            )) as u16
    }

    // Timer reads in this H8 model expose only the flags. Materialize the
    // counters before any device write can change their compare values.
    #[inline]
    pub(crate) fn finish_deferred_ticks(&mut self) {
        if let Some(n) = self.deferred_ticks.take() {
            let delta = n.wrapping_mul(6);
            if self.timer0_ocra != 0 {
                self.timer0_frc = self.timer0_frc.wrapping_add(delta);
            }
            if self.timer1_ocra != 0 {
                self.timer1_frc = self.timer1_frc.wrapping_add(delta);
            }
            if self.timer2_ocra != 0 {
                self.timer2_frc = self.timer2_frc.wrapping_add(delta);
            }
        }
    }

    pub(crate) fn run_to_event(&mut self, cpi: u32) {
        let quiet = self.quiet_slices(cpi);
        if self.mcu.sleep != 0
            && self.mcu.interrupt_pending == 0
            && self.mcu.trapa_pending == 0
            && self.mcu.ex_ignore == 0
        {
            // No instruction can run until the next event.
            self.mcu.cycles += u64::from(quiet) * u64::from(cpi);
            self.deferred_ticks = Some(quiet);
        } else {
            for n in 0..=quiet {
                self.deferred_ticks = Some(n);
                self.step_instruction();
                // Device writes flush earlier ticks. A reset discards them.
                if n == quiet || self.deferred_ticks.is_none() {
                    break;
                }
                self.mcu.cycles += u64::from(cpi);
            }
        }
        self.finish_deferred_ticks();
        // Always run the final tick in the original timer, UART, ADC order.
        self.tick_peripherals(cpi);
    }
}
