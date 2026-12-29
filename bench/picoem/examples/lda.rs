// A second register transfer would clobber PC (LDA) or addr+4 (STL).
use rp2350_emu::{Config, Emulator};

fn main() {
    for rt in [0, 14] {
        let mut sim = Emulator::new(Config::default());
        let pc = 0x2000_0000;
        let addr = 0x2004_f930;
        sim.poke(pc, 0x0faf_e8d8 | (rt << 28));
        sim.poke(pc + 4, 0x0faf_e8c8 | (rt << 28));
        sim.poke(addr, 0x1234_5678);
        sim.poke(addr + 4, 0x2000_0100);
        sim.core_mut(0).set_reg(8, addr);
        sim.core_mut(0).set_reg(15, pc);
        sim.step_quantum = 1;
        sim.step().unwrap();
        assert_eq!(sim.core(0).reg(rt as usize), 0x1234_5678);
        assert_eq!(sim.core(0).reg(15), pc + 4);
        sim.core_mut(0).set_reg(rt as usize, 42);
        for _ in 0..8 {
            sim.step().unwrap();
            if sim.core(0).reg(15) != pc + 4 {
                break;
            }
        }
        assert_eq!(sim.core(0).reg(15), pc + 8);
        assert_eq!(sim.peek(addr), 42);
        assert_eq!(sim.peek(addr + 4), 0x2000_0100);
    }
}
