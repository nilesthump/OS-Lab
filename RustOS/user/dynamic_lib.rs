//! PIC object linked into liblesson.so without a C library.
#![no_std]

// The function pointer needs a base-relative relocation inside the library.
// Read it through a volatile load so the example exercises the relocated slot.
extern "C" fn multiply(left: u64, right: u64) -> u64 {
    left.wrapping_mul(right)
}
static OP: extern "C" fn(u64, u64) -> u64 = multiply;

#[no_mangle]
pub extern "C" fn lesson_mul(left: u64, right: u64) -> u64 {
    // SAFETY: OP is initialized by the loader before any library call.
    let f = unsafe { core::ptr::read_volatile(&raw const OP) };
    f(left, right)
}

/// Imported data exercises the symbol-address relocation in the application.
#[no_mangle]
pub static LESSON_ABI: u64 = 1;
