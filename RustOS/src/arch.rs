//! QEMU virt: 16550 UART, Goldfish RTC, 10 MHz timebase and SBI v0.2.
use core::{
    arch::{asm, global_asm},
    fmt::{self, Write},
    ptr::{read_volatile, write_volatile},
};
global_asm!(include_str!("entry.S"));

const UART: *mut u8 = 0x1000_0000 as *mut u8;
pub fn get() -> Option<u8> {
    unsafe { (read_volatile(UART.add(5)) & 1 != 0).then(|| read_volatile(UART)) }
        .or_else(crate::devices::key)
}
pub fn put(c: u8) {
    crate::devices::mirror(c);
    unsafe {
        while read_volatile(UART.add(5)) & 32 == 0 {
            idle_hint();
        }
        write_volatile(UART, c);
    }
}
pub struct Console;
impl Write for Console {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        for c in s.bytes() {
            if c == 10 {
                put(13)
            }
            put(c);
        }
        Ok(())
    }
}
pub fn print(args: fmt::Arguments<'_>) {
    let _ = Console.write_fmt(args);
}
pub fn idle_hint() {
    core::hint::spin_loop()
}
pub fn time() -> u64 {
    let n;
    unsafe { asm!("rdtime {}",out(reg)n,options(nostack,nomem)) };
    n
}
use core::sync::atomic::{AtomicU64, Ordering};
static TICKS_PER_MS: AtomicU64 = AtomicU64::new(10000);
pub fn set_timebase(hz: u32) {
    if hz >= 1000 {
        TICKS_PER_MS.store(u64::from(hz) / 1000, Ordering::Release);
    }
}
pub fn ticks_ms() -> u64 {
    TICKS_PER_MS.load(Ordering::Acquire)
}
pub fn micros(ticks: u64) -> u64 {
    ticks.saturating_mul(1000) / ticks_ms()
}
pub fn millis() -> u64 {
    time() / ticks_ms()
}
pub fn epoch() -> u64 {
    let rtc = 0x101000 as *const u32;
    unsafe {
        let lo = read_volatile(rtc);
        ((u64::from(read_volatile(rtc.add(1))) << 32) + u64::from(lo)) / 1_000_000_000
    }
}
fn sbi(ext: usize, a: usize, b: usize) {
    unsafe {
        asm!("ecall",in("a7")ext,in("a6")0,inlateout("a0")a=>_,inlateout("a1")b=>_,options(nostack));
    }
}
pub fn shutdown(reboot: bool) -> ! {
    sbi(0x53525354, usize::from(reboot), 0);
    unsafe {
        write_volatile(0x100000 as *mut u32, if reboot { 0x7777 } else { 0x5555 });
    }
    loop {
        idle_hint();
    }
}
pub fn timer(ms: u64) {
    sbi(0x54494d45, (time() + ms * ticks_ms()) as usize, 0);
    unsafe {
        asm!("csrs sie, {}",in(reg)32usize);
    }
}
// SIE remains clear. A pending locally enabled STIP wakes WFI without
// re-entering the kernel. On return to U mode SRET re-enables interrupts.
pub fn park() {
    timer(1);
    unsafe {
        asm!("wfi");
    }
}
#[no_mangle]
extern "C" fn fatal(cause: usize, pc: usize, val: usize) -> ! {
    print(format_args!(
        "\nKERNEL TRAP scause={cause:#x} sepc={pc:#x} stval={val:#x}\n"
    ));
    shutdown(false)
}
