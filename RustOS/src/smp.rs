//! The boot CPU owns scheduler state. Workers touch only their mailbox and
//! the current user address space. Trap handling waits for every CPU to
//! return to supervisor mappings before changing a PTE or recycling frames.
use crate::{
    arch, memory,
    process::{enter, Frame, Trap},
};
use alloc::{format, string::String};
use core::{
    arch::asm,
    cell::UnsafeCell,
    fmt::Write,
    sync::atomic::{
        AtomicUsize,
        Ordering::{Acquire, Relaxed, Release},
    },
};
pub const MAX: usize = 4;
const OFF: usize = 0;
const IDLE: usize = 1;
const RUN: usize = 2;
const DONE: usize = 3;
static BOOT: AtomicUsize = AtomicUsize::new(0);
static MASK: AtomicUsize = AtomicUsize::new(0);
struct Job {
    frame: Frame,
    satp: usize,
    ms: u64,
}
pub struct Completion {
    pub frame: Frame,
    pub trap: Trap,
    pub ticks: u64,
}
#[repr(align(64))]
struct Mailbox {
    state: AtomicUsize,
    job: UnsafeCell<Option<Job>>,
    result: UnsafeCell<Option<Completion>>,
    runs: AtomicUsize,
}
// SAFETY: the owner accesses these cells only in IDLE/DONE, the assigned
// worker only in RUN. Every handoff pairs a release with an acquire.
unsafe impl Sync for Mailbox {}
static BOXES: [Mailbox; MAX] = [const {
    Mailbox {
        state: AtomicUsize::new(OFF),
        job: UnsafeCell::new(None),
        result: UnsafeCell::new(None),
        runs: AtomicUsize::new(0),
    }
}; MAX];
pub fn init(boot: usize, cpus: &[usize]) {
    assert!(boot < MAX);
    BOOT.store(boot, Relaxed);
    let mut mask = 1 << boot;
    for &id in cpus {
        if id == boot || id >= MAX {
            continue;
        }
        extern "C" {
            fn secondary_entry();
        }
        let err: isize;
        // Each stack is 256 KiB in the gap between the heap and page pool.
        let sp = 0x84c0_0000usize + (id + 1) * 0x40000;
        unsafe {
            asm!("ecall",in("a7") 0x48534dusize,in("a6") 0usize,
            inlateout("a0") id=>err,inlateout("a1") secondary_entry as *const () as usize=>_,in("a2") sp,options(nostack));
        }
        if err != 0 {
            continue;
        }
        let deadline = arch::millis() + 1000;
        while BOXES[id].state.load(Acquire) == OFF && arch::millis() < deadline {
            arch::idle_hint()
        }
        if BOXES[id].state.load(Acquire) == IDLE {
            mask |= 1 << id;
        }
    }
    MASK.store(mask, Release);
}
pub fn primary() -> usize {
    BOOT.load(Relaxed)
}
pub fn online() -> impl Iterator<Item = usize> {
    let mask = MASK.load(Acquire);
    (0..MAX).filter(move |&n| mask & (1 << n) != 0)
}
pub fn count() -> usize {
    online().count()
}
pub fn info() -> String {
    let mut text = format!("Online CPUs: {}   boot hart: {}\n", count(), primary());
    for id in online() {
        let _ = writeln!(
            text,
            "hart {id}   rv64gc   Sv39   user slices {}",
            BOXES[id].runs.load(Relaxed)
        );
    }
    text
}
fn execute(id: usize, mut job: Job) -> Completion {
    arch::timer(job.ms);
    let start = arch::time();
    let trap = unsafe { enter(&mut job.frame, job.satp) };
    BOXES[id].runs.fetch_add(1, Relaxed);
    Completion {
        frame: job.frame,
        trap,
        ticks: arch::time() - start,
    }
}
#[no_mangle]
extern "C" fn secondary_main(id: usize) -> ! {
    memory::activate();
    let slot = &BOXES[id];
    slot.state.store(IDLE, Release);
    loop {
        while slot.state.load(Acquire) != RUN {
            // Bound idle power without relying on cross-hart interrupts.
            arch::park();
        }
        unsafe {
            let job = (*slot.job.get()).take().unwrap();
            *slot.result.get() = Some(execute(id, job));
        }
        slot.state.store(DONE, Release);
    }
}
pub fn dispatch(id: usize, frame: Frame, satp: usize, ms: u64) {
    let slot = &BOXES[id];
    let job = Job { frame, satp, ms };
    if id == primary() {
        unsafe { *slot.result.get() = Some(execute(id, job)) };
        slot.state.store(DONE, Release);
    } else {
        assert_eq!(slot.state.load(Acquire), IDLE);
        unsafe { *slot.job.get() = Some(job) };
        slot.state.store(RUN, Release);
    }
}
pub fn collect(id: usize) -> Completion {
    let slot = &BOXES[id];
    while slot.state.load(Acquire) != DONE {
        arch::idle_hint()
    }
    let res = unsafe { (*slot.result.get()).take().unwrap() };
    slot.state.store(IDLE, Release);
    res
}
