#![no_std]
//! Synchronous H8-to-PCM register bus. The step command is the clock boundary:
//! all register accesses before it are applied before the next PCM sample pair.

pub const CYCLES_PER_STEP: u64 = 625;
pub const FRAMES_PER_STEP: u64 = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    Reset,
    Step,
    ClearChecksum,
    ClearTiming,
    Read(u8),
    Write(u8, u8),
    ChecksumByte(u8),
    TimingByte(u8),
    VoiceSlots(u8),
}

impl Command {
    pub fn encode(self) -> u16 {
        match self {
            Self::Reset => 0,
            Self::Step => 1,
            Self::ClearChecksum => 2,
            Self::ClearTiming => 3,
            Self::Read(reg) => 0x4000 | u16::from(reg),
            Self::Write(reg, data) => 0x8000 | (u16::from(reg) << 8) | u16::from(data),
            Self::ChecksumByte(byte) => 0xc000 | u16::from(byte),
            Self::TimingByte(byte) => 0xd000 | u16::from(byte),
            Self::VoiceSlots(slots) => 0xe000 | u16::from(slots),
        }
    }

    pub fn decode(word: u16) -> Option<Self> {
        Some(match word {
            0 => Self::Reset,
            1 => Self::Step,
            2 => Self::ClearChecksum,
            3 => Self::ClearTiming,
            0x4000..=0x403f => Self::Read(word as u8),
            0x8000..=0xbfff => Self::Write(((word >> 8) & 63) as u8, word as u8),
            0xc000..=0xc003 => Self::ChecksumByte(word as u8),
            0xd000..=0xd02b => Self::TimingByte(word as u8),
            0xe001..=0xe01c => Self::VoiceSlots(word as u8),
            _ => return None,
        })
    }
}

#[derive(Clone, Copy)]
pub struct Reply {
    pub data: u8,
    pub irq: bool,
}

pub trait PcmLink {
    fn exchange(&mut self, command: Command) -> Reply;

    fn exchange_at(&mut self, command: Command, _cycle: u64) -> Reply {
        self.exchange(command)
    }
}

pub const PACKET_WORDS: usize = 16;
pub const PACKET_ACCESSES: usize = (PACKET_WORDS - 2) / 2;
const PAD: u16 = 0xffff;

/// A base cycle followed by command/relative-cycle pairs in bus order.
#[derive(Clone, Copy)]
pub struct TimedPacket {
    pub words: [u16; PACKET_WORDS],
    len: usize,
}

impl TimedPacket {
    pub const EMPTY: Self = Self {
        words: [PAD; PACKET_WORDS],
        len: 0,
    };

    pub fn decode(words: [u16; PACKET_WORDS]) -> Option<Self> {
        let packet = Self {
            words,
            len: PACKET_ACCESSES,
        };
        let mut len = 0;
        while len < PACKET_ACCESSES && packet.words[2 + len * 2] != PAD {
            packet.event(len)?;
            len += 1;
        }
        if len == 0 {
            return None;
        }
        let packet = Self { len, ..packet };
        if len > 1
            && (0..len).any(|index| !matches!(packet.event(index), Some((Command::Write(..), _))))
        {
            return None;
        }
        Some(packet)
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn base_cycle(&self) -> u32 {
        u32::from(self.words[0]) | (u32::from(self.words[1]) << 16)
    }

    pub fn push(&mut self, command: Command, cycle: u32) -> bool {
        if self.len == PACKET_ACCESSES {
            return false;
        }
        if self.is_empty() {
            self.words[0] = cycle as u16;
            self.words[1] = (cycle >> 16) as u16;
        }
        let Ok(delta) = u16::try_from(cycle.wrapping_sub(self.base_cycle())) else {
            return false;
        };
        let index = 2 + self.len * 2;
        self.words[index] = command.encode();
        self.words[index + 1] = delta;
        self.len += 1;
        true
    }

    pub fn event(&self, index: usize) -> Option<(Command, u32)> {
        if index >= self.len {
            return None;
        }
        let index = 2 + index * 2;
        let command = Command::decode(self.words[index])?;
        Some((
            command,
            self.base_cycle()
                .wrapping_add(u32::from(self.words[index + 1])),
        ))
    }
}

/// These reads capture a register in the PCM chip's independent read latch.
pub fn captures_read_latch(address: u8) -> bool {
    match address {
        4..=15 | 36..=47 => address & 3 == 1,
        16..=31 | 48..=55 => address & 1 == 0,
        _ => false,
    }
}

pub fn read_latch_byte(latch: u32, address: u8) -> Option<u8> {
    Some(match address {
        0x39 => ((latch >> 16) & 15) as u8,
        0x3a => (latch >> 8) as u8,
        0x3b => latch as u8,
        _ => return None,
    })
}
