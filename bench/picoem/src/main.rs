#[path = "../chord.rs"]
mod chord;
#[path = "../restore.rs"]
mod restore;
mod timeline;
use rp2350_emu::{Config, Emulator};
use std::{env, fs, path::PathBuf};

const PERIOD: u64 = 400_000_000 / 32_000;
const TARGET: u64 = 5;

fn main() {
    let waves = fs::read("out/picoem-waves.bin").unwrap();
    let roms = env::var_os("JV_ROM_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| "roms".into());
    let pcm = chord::chord(&roms, &waves);
    let symbols = fs::read_to_string("out/picoem.sym").unwrap();
    let sym = |name: &str| {
        let line = symbols
            .lines()
            .find(|s| s.split_whitespace().last() == Some(name))
            .unwrap();
        u32::from_str_radix(line.split_whitespace().next().unwrap(), 16).unwrap()
    };
    let report = sym("REPORT");
    let trace_address = std::env::var_os("JV_PCM_TRACE").map(|_| sym("PCM_TRACE"));
    let steps: u32 = env::args()
        .nth(1)
        .map(|s| s.parse().unwrap())
        .unwrap_or(4096);
    assert!((1..1_000_000).contains(&steps));
    let image = fs::read("out/picoem.bin").unwrap();
    // Direct entry skips reset and Embassy's core 1 startup. Use the
    // linked stack bounds and verify the SP that the boot loader sees.
    let tops = [sym("_stack_start"), sym("_core1_stack_start")];
    let bottoms = [sym("_stack_end"), sym("_core1_stack_end")];
    assert_eq!(u32::from_le_bytes(image[..4].try_into().unwrap()), tops[0]);
    assert_eq!(bottoms, [0x2008_0000, 0x2008_1000]);
    assert_eq!(tops, [0x2008_1000, 0x2008_2000]);
    // The benchmark uses no heap. Reserve one free word after static RAM
    // for the trace wait loop, clear of both downward-growing stacks.
    let idle = sym("__euninit");
    assert!(idle >= 0x2000_0000 + image.len() as u32 && idle + 4 <= bottoms[0]);
    let quantum = env::args()
        .nth(2)
        .map(|s| s.parse().unwrap())
        .unwrap_or(rp2350_emu::DEFAULT_STEP_QUANTUM);
    assert!((1..=256).contains(&quantum));
    println!("{steps} steps, quantum {quantum}, budget {PERIOD} cycles, {TARGET} queued frames");
    let profile = env::var_os("JV_PCM_PC").is_some();
    if profile {
        assert_eq!(quantum, 1, "PC counts require a one-cycle quantum");
        assert!(trace_address.is_none(), "profile the uninstrumented guest");
    }
    let tones = chord::notes() as u32 * 4;
    let caps: &[u32] = if tones == 16 { &[14, 16] } else { &[tones] };
    for &slots in caps {
        // SRAM halfword index -> (instruction visits, modeled cycles) per core.
        let mut counts = profile.then(|| vec![[(0u64, 0u64); 2]; 520 * 512]);
        let mut reference = jv880_core::Emulator::new(&[], &[], &waves);
        reference.pcm = pcm;
        restore::live_registers(&mut reference);
        assert!(reference.pcm == pcm);
        // When every active row is selected we can independently check the live
        // route cache against the path that reads coefficients from RAM2.
        let mut direct = jv880_core::Emulator::new(&[], &[], &waves);
        direct.pcm = pcm;
        let mut checksum = 0u64;
        let mut sim = Emulator::new(Config {
            sys_clk_hz: 400_000_000,
        });
        sim.step_quantum = quantum;
        sim.load_image(0x20000000, &image);
        sim.load_flash(&waves);
        let mut low = tops;
        for (id, entry) in ["benchmark", "worker"].iter().enumerate() {
            let core = sim.core_mut(id);
            core.wake();
            core.set_reg(0, slots);
            core.set_reg(13, tops[id]);
            core.set_reg(15, sym(entry));
            core.enable_coprocessor(10);
            core.enable_coprocessor(11);
        }
        let mut last = 0;
        let mut times = vec![];
        let mut trace = None;
        for i in 0..steps + 16 {
            if i == 16 {
                trace = trace_address.map(|address| timeline::Timeline::new(address, &sim));
            }
            reference.pcm_update_live(reference.pcm.cycles + 1, slots as usize, |a, b| {
                a.render();
                b.render()
            });
            if slots == tones {
                direct.PCM_Update(direct.pcm.cycles + 1);
                assert_eq!(
                    reference.output, direct.output,
                    "direct register lookup at step {i}"
                );
                assert!(reference.pcm == direct.pcm, "chip state at step {i}");
            }
            while sim.peek(report + 12) == 2 * i {
                if let Some(counts) = counts.as_mut().filter(|_| i >= 16) {
                    // At quantum 1 at most one instruction issues per core.
                    let before = [0, 1].map(|id| (sim.core(id).reg(15), sim.core(id).cycles()));
                    sim.step().unwrap();
                    for (id, (pc, start)) in before.into_iter().enumerate() {
                        let cycles = sim.core(id).cycles() - start;
                        if cycles != 0 {
                            let bin = &mut counts[((pc - 0x20000000) / 2) as usize][id];
                            bin.0 += 1;
                            bin.1 += cycles;
                        }
                    }
                } else {
                    sim.step().unwrap();
                }
                for id in 0..2 {
                    let sp = sim.core(id).reg(13);
                    assert!(
                        (bottoms[id]..=tops[id]).contains(&sp),
                        "core {id} SP {sp:#x}"
                    );
                    low[id] = low[id].min(sp);
                }
                if let Some(trace) = trace.as_mut() {
                    trace.sample(&sim);
                }
                if sim.cycles() - last > 500_000 || (0..2).any(|id| sim.core(id).reg(15) >> 28 != 2)
                {
                    panic!(
                        "step {i} cycle {} PCs {:x} {:x}",
                        sim.cycles(),
                        sim.core(0).reg(15),
                        sim.core(1).reg(15)
                    )
                }
            }
            assert_eq!(sim.peek(report + 12), 2 * i + 2);
            assert_eq!(sim.peek(report + 8), reference.live_voice_mask());
            assert_eq!(sim.peek(report + 8).count_ones(), slots);
            assert_eq!(
                [sim.peek(report), sim.peek(report + 4)],
                reference.output,
                "step {i}"
            );
            if i >= 16 {
                times.push(sim.cycles() - last);
                for word in reference.output {
                    checksum = checksum.wrapping_mul(16777619) ^ u64::from(word);
                }
            }
            if let Some(trace) = trace.as_mut() {
                let next = trace.origin() + u64::from(i - 16 + 1) * PERIOD;
                if sim.cycles() < next {
                    sim.poke(trace_address.unwrap(), 7);
                    // Keep its cycle counter advancing while the other core runs.
                    // A halted picoem core catches up on wake, which would hide work.
                    let resume = sim.core(0).reg(15);
                    sim.poke(idle, 0xe7fe_e7fe); // b .
                    sim.core_mut(0).set_reg(15, idle);
                    trace.sample(&sim);
                    while sim.cycles() < next {
                        sim.step().unwrap();
                        trace.sample(&sim);
                    }
                    sim.core_mut(0).set_reg(15, resume);
                    sim.poke(trace_address.unwrap(), 1);
                    trace.sample(&sim);
                }
            }
            last = sim.cycles();
        }
        println!(
            "{slots} slots, sampled benchmark stack use in bytes: core 0 {}, core 1 {}",
            tops[0] - low[0],
            tops[1] - low[1]
        );
        if let Some(counts) = counts {
            use std::io::Write;
            let file = fs::File::create(format!("out/pcm-pc-{slots}.csv")).unwrap();
            let mut csv = std::io::BufWriter::new(file);
            writeln!(csv, "pc,visits0,cycles0,visits1,cycles1").unwrap();
            for (index, [(a, b), (c, d)]) in counts.into_iter().enumerate() {
                if a + c != 0 {
                    writeln!(csv, "{:08x},{a},{b},{c},{d}", 0x20000000 + 2 * index).unwrap();
                }
            }
            csv.flush().unwrap();
        }
        if let Some(trace) = trace {
            trace.finish(sim.cycles(), slots, quantum);
        }
        // Each job starts when one word is pulled from the target level,
        // or immediately if still catching up. Stop modelling at first underrun.
        let mut debt = 0;
        let first = times.iter().position(|&elapsed| {
            debt = (debt + elapsed).saturating_sub(PERIOD);
            debt >= (TARGET - 1) * PERIOD
        });
        let underrun = first.map_or("none".into(), |i| (i + 1).to_string());
        println!(
            "{slots} slots, output {checksum:016x}: mean {:.1} cycles, min {}, max {}, first projected underrun {underrun}",
            times.iter().sum::<u64>() as f64 / steps as f64,
            times.iter().min().unwrap(),
            times.iter().max().unwrap()
        );
    }
}
