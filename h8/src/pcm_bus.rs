use crate::H8;
use jv880_bus::{Command, PcmLink, CYCLES_PER_STEP, FRAMES_PER_STEP};

impl<'a> H8<'a> {
    /// Attach the register bus before resetting or running the controller.
    pub fn attach_pcm_link(&mut self, link: &'a mut dyn PcmLink) {
        self.pcm_link = Some(link);
    }

    pub fn pcm_command(&mut self, command: Command) -> u8 {
        let reply = self
            .pcm_link
            .as_deref_mut()
            .expect("attach a PCM bus before running H8")
            .exchange_at(command, self.mcu.cycles);
        let value = i32::from(reply.irq);
        if value != self.ga_int[5] {
            self.MCU_GA_SetGAInt(5, value);
        }
        reply.data
    }

    pub(crate) fn step_pcm(&mut self) {
        while self.pcm_cycles < self.mcu.cycles {
            self.pcm_command(Command::Step);
            self.pcm_cycles += CYCLES_PER_STEP;
            self.frames += FRAMES_PER_STEP;
        }
    }

    #[inline]
    pub(crate) fn pcm_bus_read(&mut self, address: u8) -> u8 {
        self.pcm_command(Command::Read(address))
    }

    #[inline]
    pub(crate) fn pcm_bus_write(&mut self, address: u8, data: u8) {
        self.pcm_command(Command::Write(address, data));
    }

    pub fn pcm_checksum(&mut self) -> u32 {
        u32::from_le_bytes(core::array::from_fn(|i| {
            self.pcm_command(Command::ChecksumByte(i as u8))
        }))
    }
}
