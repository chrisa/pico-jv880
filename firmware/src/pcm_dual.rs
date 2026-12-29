use core::{
    hint::spin_loop,
    mem::MaybeUninit,
    ptr,
    sync::atomic::{AtomicPtr, Ordering},
};
use embassy_rp::{
    multicore::{spawn_core1, Stack},
    peripherals::CORE1,
    Peri,
};
use jv880_core::PcmVoiceBatch;

#[link_section = ".core1_stack"]
static mut STACK: MaybeUninit<Stack<4096>> = MaybeUninit::uninit();
static WORK: AtomicPtr<()> = AtomicPtr::new(ptr::null_mut());

pub fn start(core1: Peri<'static, CORE1>) {
    // SRAM9 is NOLOAD and outside .bss. Initialise it before handing
    // the stack to Embassy, which sets core 1's MSPLIM at its base.
    // SAFETY: Called once, before core 1 can access the stack.
    let stack = unsafe { (*ptr::addr_of_mut!(STACK)).write(Stack::new()) };
    spawn_core1(core1, stack, worker);
}

pub fn render(first: PcmVoiceBatch<'_>, second: PcmVoiceBatch<'_>) {
    let mut job = Some(second);
    WORK.store(ptr::addr_of_mut!(job).cast(), Ordering::Release);
    first.render();
    #[cfg(feature = "pcm-profile")]
    jv880_core::pcm_trace_stage(0, 4);
    while !WORK.load(Ordering::Acquire).is_null() {
        spin_loop();
    }
}

#[cfg_attr(feature = "pcm-picoem", no_mangle)]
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
        #[cfg(feature = "pcm-profile")]
        jv880_core::pcm_trace_stage(1, 0);
    }
}
