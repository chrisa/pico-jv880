use rp2350_emu::Emulator;
use std::fs;

const NAMES: [&str; 8] = [
    "Idle",
    "Preparation",
    "Effects",
    "Voices",
    "Join wait",
    "Mix",
    "Report",
    "Pacing wait",
];
pub struct Timeline {
    address: u32,
    origin: u64,
    states: [(u32, u64); 2],
    events: Vec<(usize, u32, u64, u64)>,
}
impl Timeline {
    pub fn new(address: u32, sim: &Emulator) -> Self {
        let origin = sim.cycles();
        Self {
            address,
            origin,
            states: [(sim.peek(address), origin), (sim.peek(address + 4), origin)],
            events: vec![],
        }
    }
    pub fn origin(&self) -> u64 {
        self.origin
    }
    pub fn sample(&mut self, sim: &Emulator) {
        for core in 0..2 {
            let stage = sim.peek(self.address + 4 * core as u32);
            assert!(stage < 8);
            if stage != self.states[core].0 {
                let (old, start) = self.states[core];
                self.events.push((core, old, start, sim.cycles()));
                self.states[core] = (stage, sim.cycles());
            }
        }
    }
    pub fn finish(mut self, end: u64, slots: u32, quantum: u32) {
        for core in 0..2 {
            let (stage, start) = self.states[core];
            self.events.push((core, stage, start, end));
        }
        let mut json = format!("{{\"slots\":{slots},\"quantum\":{quantum},\"displayTimeUnit\":\"us\",\"traceEvents\":[");
        for core in 0..2 {
            json += &format!("{{\"name\":\"thread_name\",\"ph\":\"M\",\"pid\":1,\"tid\":{core},\"args\":{{\"name\":\"Core {core}\"}}}},");
        }
        for (core, stage, start, end) in self.events {
            if end <= start {
                continue;
            }
            json += &format!("{{\"name\":\"{}\",\"cat\":\"pcm\",\"ph\":\"X\",\"pid\":1,\"tid\":{core},\"ts\":{:.4},\"dur\":{:.4}}},", NAMES[stage as usize], (start-self.origin) as f64/400.0, (end-start) as f64/400.0);
        }
        if json.ends_with(',') {
            json.pop();
        }
        json += "]}";
        fs::write(format!("out/pcm-timeline-{slots}.json"), json).unwrap();
    }
}
