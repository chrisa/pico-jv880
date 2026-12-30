//! Cumulative wall-time measurements on the H8 core.
//! Only core 1 updates these counters. Atomics permit non-halting SWD reads.
use core::sync::atomic::{AtomicU32, Ordering::Relaxed};

pub const RUN: usize = 0;
pub const QUEUE: usize = 1;
pub const READ: usize = 2;
pub const CONTROL: usize = 3;
pub const PACE: usize = 4;
pub const REPORT: usize = 5;
#[no_mangle]
pub static H8_METRICS: [AtomicU32; 6] = [const { AtomicU32::new(0) }; 6];

#[inline]
pub fn add(index: usize, us: u32) {
    H8_METRICS[index].fetch_add(us, Relaxed);
}
pub fn reset() {
    for counter in &H8_METRICS {
        counter.store(0, Relaxed);
    }
}
pub fn snapshot() -> [u32; 6] {
    core::array::from_fn(|i| H8_METRICS[i].load(Relaxed))
}
