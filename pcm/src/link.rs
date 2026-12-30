use crate::Pcm;
use jv880_bus::{Command, PcmLink, Reply, CYCLES_PER_STEP};

/// Apply the wire operation to the PCM owner. The render callback keeps the
/// transport independent of single-core, split-core and host scheduling.
pub fn serve(
    em: &mut Pcm<'_>,
    slots: &mut usize,
    command: Command,
    render_step: impl FnOnce(&mut Pcm<'_>, u64, usize),
) -> Reply {
    let data = match command {
        Command::Reset => {
            em.PCM_Reset();
            em.frames = 0;
            em.checksum = 0;
            *slots = 28;
            0
        }
        Command::Step => {
            render_step(em, em.state.cycles + CYCLES_PER_STEP, *slots);
            0
        }
        Command::ClearChecksum => {
            em.checksum = 0;
            0
        }
        Command::ClearTiming => 0,
        Command::Read(reg) => em.PCM_Read(reg.into()),
        Command::Write(reg, data) => {
            em.PCM_Write(reg.into(), data);
            0
        }
        Command::ChecksumByte(index) => em.checksum.to_le_bytes()[index as usize],
        Command::TimingByte(_) => 0,
        Command::VoiceSlots(count) => {
            *slots = count as usize;
            0
        }
    };
    Reply {
        data,
        irq: em.irq(),
    }
}

/// In-memory bus adapter for running H8 and PCM together on a host.
/// Uses the full register-driven renderer, without board scheduling or I/O.
pub struct LocalPcm<'a> {
    pub pcm: Pcm<'a>,
    slots: usize,
}

impl<'a> LocalPcm<'a> {
    pub const fn new(waves: &'a [u8]) -> Self {
        Self {
            pcm: Pcm::new(waves),
            slots: 28,
        }
    }
}

impl PcmLink for LocalPcm<'_> {
    fn exchange(&mut self, command: Command) -> Reply {
        serve(
            &mut self.pcm,
            &mut self.slots,
            command,
            |pcm, target, slots| {
                pcm.pcm_update_with_workers(target, slots, |a, b| {
                    a.render();
                    b.render();
                });
            },
        )
    }
}
