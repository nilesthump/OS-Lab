//! A private short-lived VirtIO block device, identified by both serial
//! and a header. Slot 0 is reserved. No RustFS block is used for paging.
use crate::devices::Disk;
use crate::memory::PAGE;
use alloc::{format, string::String};
use core::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use spin::Mutex;
const WORDS: usize = 64;
const MAGIC: &[u8] = b"RUSTOS-SWAP-1\n";
struct Area {
    disk: Disk,
    used: [u64; WORDS],
    enabled: bool,
    reads: u64,
    writes: u64,
}
static AREA: Mutex<Option<Area>> = Mutex::new(None);
static CAP: AtomicUsize = AtomicUsize::new(0);
pub struct Slot(usize);
pub fn attach(mut disk: Disk) {
    let mut header = [0; 512];
    if disk.readonly()
        || disk.capacity() != 32768
        || disk.read_blocks(0, &mut header).is_err()
        || !header.starts_with(MAGIC)
    {
        return;
    }
    let mut a = Area {
        disk,
        used: [0; WORDS],
        enabled: true,
        reads: 0,
        writes: 0,
    };
    a.used[0] = 1;
    *AREA.lock() = Some(a);
    CAP.store(WORDS * 64 - 1, Relaxed);
}
pub fn active() -> bool {
    CAP.load(Relaxed) > 0
}
pub fn available() -> bool {
    AREA.lock().is_some()
}
impl Area {
    fn count(&self) -> usize {
        self.used
            .iter()
            .map(|n| n.count_ones() as usize)
            .sum::<usize>()
            - 1
    }
}
impl Slot {
    pub fn save(bytes: &[u8]) -> Result<Self, &'static str> {
        let mut guard = AREA.lock();
        let a = guard
            .as_mut()
            .filter(|s| s.enabled)
            .ok_or("no active swap")?;
        let i = a
            .used
            .iter()
            .position(|&w| w != u64::MAX)
            .ok_or("swap full")?;
        let bit = a.used[i].trailing_ones() as usize;
        let slot = i * 64 + bit;
        a.disk
            .write_blocks(slot * 8, bytes)
            .map_err(|_| "swap write error")?;
        a.used[i] |= 1 << bit;
        a.writes += 1;
        Ok(Self(slot))
    }
    pub fn read(&self, bytes: &mut [u8]) -> Result<(), &'static str> {
        let mut guard = AREA.lock();
        let a = guard.as_mut().ok_or("swap detached")?;
        a.disk
            .read_blocks(self.0 * 8, bytes)
            .map_err(|_| "swap read error")?;
        a.reads += 1;
        Ok(())
    }
}
impl Drop for Slot {
    fn drop(&mut self) {
        if let Some(a) = AREA.lock().as_mut() {
            a.used[self.0 / 64] &= !(1 << (self.0 % 64));
        }
    }
}
pub fn status() -> String {
    match AREA.lock().as_ref() {
        None => "SwapTotal: 0 KiB\nSwapUsed: 0 KiB\n".into(),
        Some(a) => format!(
            "SwapTotal: {} KiB\nSwapUsed: {} KiB\n/dev/vdb {}   swap_out {}   swap_in {}\n",
            CAP.load(Relaxed) * (PAGE / 1024),
            a.count() * (PAGE / 1024),
            if a.enabled { "active" } else { "inactive" },
            a.writes,
            a.reads
        ),
    }
}
pub fn enable(on: bool) -> Result<String, String> {
    if crate::identity::uid() != 0 {
        return Err("permission denied".into());
    }
    {
        let mut guard = AREA.lock();
        let a = guard.as_mut().ok_or("no swap device")?;
        if !on && a.count() != 0 {
            return Err("swap pages in use".into());
        }
        a.enabled = on;
        CAP.store(if on { WORDS * 64 - 1 } else { 0 }, Relaxed);
    }
    Ok(status())
}
