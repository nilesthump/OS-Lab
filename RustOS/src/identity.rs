use alloc::string::String;
use core::sync::atomic::{AtomicU32, Ordering};
static UID: AtomicU32 = AtomicU32::new(0);
pub fn uid() -> u32 {
    UID.load(Ordering::Relaxed)
}
pub fn gid() -> u32 {
    uid()
}
pub fn name(id: u32) -> String {
    match id {
        0 => "root",
        1000 => "student",
        _ => "nobody",
    }
    .into()
}
pub fn lookup(s: &str) -> Option<u32> {
    match s {
        "root" | "0" => Some(0),
        "student" | "1000" => Some(1000),
        _ => None,
    }
}
pub fn change(id: u32) -> u32 {
    UID.swap(id, Ordering::Relaxed)
}
