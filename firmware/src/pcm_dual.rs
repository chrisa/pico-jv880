use core::{
    hint::spin_loop,
    ptr,
    sync::atomic::{AtomicPtr, Ordering},
};
use embassy_rp::{
    multicore::{spawn_core1, Stack},
    peripherals::CORE1,
    Peri,
};
use jv880_core::PcmVoiceBatch;

static mut STACK: Stack<4096> = Stack::new();
static WORK: AtomicPtr<()> = AtomicPtr::new(ptr::null_mut());

pub fn start(core1: Peri<'static, CORE1>) {
    // SAFETY: Called once at startup. Embassy gives the stack to core 1.
    let stack = unsafe { &mut *ptr::addr_of_mut!(STACK) };
    spawn_core1(core1, stack, worker);
}

pub fn render(first: PcmVoiceBatch<'_>, second: PcmVoiceBatch<'_>) {
    let mut job = Some(second);
    WORK.store(ptr::addr_of_mut!(job).cast(), Ordering::Release);
    first.render();
    while !WORK.load(Ordering::Acquire).is_null() {
        spin_loop();
    }
}

fn worker() -> ! {
    loop {
        let job = WORK.load(Ordering::Acquire);
        if job.is_null() {
            spin_loop();
            continue;
        }
        // SAFETY: Core 0 publishes an initialized job whose borrows stay
        // live until completion. Only this core dereferences the pointer.
        // The other batch owns disjoint voice rows and output slots.
        let job = unsafe { &mut *job.cast::<Option<PcmVoiceBatch<'_>>>() };
        job.take().unwrap().render();
        WORK.store(ptr::null_mut(), Ordering::Release);
    }
}
