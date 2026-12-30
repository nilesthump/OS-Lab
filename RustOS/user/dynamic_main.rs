//! RV64 PIE. No RustOS symbols or precomputed library addresses at link time.
#![no_std]
use core::arch::asm;

extern "C" {
    fn lesson_mul(left: u64, right: u64) -> u64;
    static LESSON_ABI: u64;
}

fn put(s: &[u8]) {
    // SAFETY: the kernel copies a bounded slice during this synchronous ecall.
    unsafe {
        asm!("ecall", in("a7") 64usize, inlateout("a0") 1usize => _, in("a1") s.as_ptr(), in("a2") s.len(), options(nostack));
    }
}
fn end(code: usize) -> ! {
    // SAFETY: RustOS syscall 93 exits the current process.
    unsafe {
        asm!("ecall",in("a7") 93usize, in("a0")code, options(noreturn));
    }
}
fn decimal(mut n: u64) {
    let mut buf = [0u8; 20];
    let mut start = buf.len();
    for slot in buf.iter_mut().rev() {
        *slot = b'0' + (n % 10) as u8;
        start -= 1;
        n /= 10;
        if n == 0 {
            break;
        }
    }
    if let Some(s) = buf.get(start..) {
        put(s);
    }
}
fn parse(s: &[u8]) -> Option<u64> {
    let mut value = 0;
    if s.is_empty() || s.len() > 9 {
        return None;
    }
    for &b in s {
        if !b.is_ascii_digit() {
            return None;
        }
        value = value * 10 + (b - b'0') as u64;
    }
    Some(value)
}

#[no_mangle]
pub unsafe extern "C" fn _start(ptr: *const u8, len: usize) -> ! {
    // SAFETY: RustOS supplies a pointer and length on the new process stack.
    let raw = unsafe { core::slice::from_raw_parts(ptr, len) };
    let mut words = raw
        .split(|b| b.is_ascii_whitespace())
        .filter(|s| !s.is_empty());
    let _ = words.next();
    let (a, b) = match (words.next(), words.next(), words.next()) {
        (None, None, None) => (Some(6), Some(7)),
        (Some(x), Some(y), None) => (parse(x), parse(y)),
        _ => (None, None),
    };
    let (Some(a), Some(b)) = (a, b) else {
        put(b"usage: dynhello [N M]  (up to nine digits each)\n");
        end(2);
    };
    // SAFETY: the loader checks and resolves both imports before entering user mode.
    if unsafe { core::ptr::read_volatile(&raw const LESSON_ABI) } != 1 {
        put(b"liblesson: incompatible ABI\n");
        end(3);
    }
    let result = unsafe { lesson_mul(a, b) };
    put(b"dynhello: ");
    decimal(a);
    put(b" * ");
    decimal(b);
    put(b" = ");
    decimal(result);
    put(b"\n");
    end(0)
}
