//! Per-row rolling storage for the immutable waveform ROM.
const LINE: usize = 16;

#[derive(Clone, Copy)]
#[repr(align(4))]
struct Block {
    base: usize,
    bytes: [u8; LINE],
}

impl Block {
    const EMPTY: Self = Self {
        base: usize::MAX,
        bytes: [0; LINE],
    };

    #[inline(always)]
    fn line(&mut self, waves: &[u8], offset: usize) -> &[u8; LINE] {
        let base = offset & !(LINE - 1);
        if self.base != base {
            self.refill(waves, base);
        }
        &self.bytes
    }

    #[inline(never)]
    fn refill(&mut self, waves: &[u8], base: usize) {
        self.bytes.copy_from_slice(&waves[base..base + LINE]);
        self.base = base;
    }
}

#[derive(Clone, Copy)]
pub(crate) struct WaveWindow {
    scale: Block,
    samples: [Block; 2],
}

impl WaveWindow {
    pub const EMPTY: Self = Self {
        scale: Block::EMPTY,
        samples: [Block::EMPTY; 2],
    };

    #[inline(always)]
    pub fn read(&mut self, waves: &[u8], address: u32, scale: bool) -> u8 {
        if (address >> 21) & 7 >= 2 || waves.len() < LINE {
            return crate::read_wave(waves, address);
        }
        // ROM sizes are powers of two. Keep scale traffic out of the sample
        // ring. Alternating blocks work in either direction, and full tags
        // handle bank changes and jumps that alias the same ring position.
        let offset = address as usize & (waves.len() - 1);
        let block = if scale {
            &mut self.scale
        } else {
            &mut self.samples[(offset / LINE) & 1]
        };
        block.line(waves, offset)[offset & (LINE - 1)]
    }

    /// Four forward deltas. Leave 20-bit bank wrap to the address walker.
    #[inline(always)]
    pub fn deltas(&mut self, waves: &[u8], address: u32) -> Option<u32> {
        let start = address as usize & (LINE - 1);
        if address >= 1 << 22 || address & 0xfffff > 0xffffc || waves.len() < LINE {
            return None;
        }
        let offset = address as usize & (waves.len() - 1);
        let line = self.samples[(offset / LINE) & 1].line(waves, offset);
        if start > LINE - 4 {
            // Adjacent ROM lines aren't contiguous in the tagged ring.
            let lo = u32::from_le_bytes(line[LINE - 4..].try_into().unwrap());
            let next = (offset + LINE) & (waves.len() - 1);
            let line = self.samples[(next / LINE) & 1].line(waves, next);
            let hi = u32::from_le_bytes(line[..4].try_into().unwrap());
            let shift = (start - (LINE - 4)) * 8;
            return Some((lo >> shift) | (hi << (32 - shift)));
        }
        Some(u32::from_le_bytes(
            line[start..start + 4].try_into().unwrap(),
        ))
    }
}
