use alloc::alloc::{alloc_zeroed, dealloc, handle_alloc_error, Layout};
use core::ptr::NonNull;
use spin::Mutex;
use virtio_drivers::{
    device::{blk::VirtIOBlk, console::VirtIOConsole, input::VirtIOInput},
    transport::{
        mmio::{MmioTransport, VirtIOHeader},
        DeviceType, Transport,
    },
    BufferDirection, Hal, PhysAddr,
};

pub struct Dma;
// SAFETY: the linker, heap and supervisor mappings are identity-mapped in
// contiguous guest RAM. The virtio queues only use kernel-owned buffers.
unsafe impl Hal for Dma {
    fn dma_alloc(pages: usize, _: BufferDirection) -> (PhysAddr, NonNull<u8>) {
        let layout = Layout::from_size_align(pages * 4096, 4096).unwrap();
        let raw = unsafe { alloc_zeroed(layout) };
        (
            raw as usize,
            NonNull::new(raw).unwrap_or_else(|| handle_alloc_error(layout)),
        )
    }
    unsafe fn dma_dealloc(_: PhysAddr, v: NonNull<u8>, pages: usize) -> i32 {
        dealloc(
            v.as_ptr(),
            Layout::from_size_align(pages * 4096, 4096).unwrap(),
        );
        0
    }
    unsafe fn mmio_phys_to_virt(addr: PhysAddr, _: usize) -> NonNull<u8> {
        NonNull::new(addr as *mut u8).unwrap()
    }
    unsafe fn share(b: NonNull<[u8]>, _: BufferDirection) -> PhysAddr {
        b.as_ptr() as *mut u8 as usize
    }
    unsafe fn unshare(_: PhysAddr, _: NonNull<[u8]>, _: BufferDirection) {}
}

pub type Disk = VirtIOBlk<Dma, MmioTransport>;
static SERIAL: Mutex<Option<VirtIOConsole<Dma, MmioTransport>>> = Mutex::new(None);
static KEYBOARD: Mutex<Option<VirtIOInput<Dma, MmioTransport>>> = Mutex::new(None);
static BLOCK: Mutex<Option<Disk>> = Mutex::new(None);
pub fn probe(buses: &[usize]) -> Option<MmioTransport> {
    let mut net = None;
    for &address in buses {
        let ptr = NonNull::new(address as *mut VirtIOHeader).unwrap();
        // QEMU virt reserves exactly these eight non-overlapping MMIO slots.
        if let Ok(bus) = unsafe { MmioTransport::new(ptr) } {
            match bus.device_type() {
                DeviceType::Block => {
                    if let Ok(mut dev) = Disk::new(bus) {
                        let mut serial = [0; 20];
                        if let Ok(n) = dev.device_id(&mut serial) {
                            if &serial[..n] == b"rustos-swap" {
                                crate::swap::attach(dev);
                                continue;
                            }
                            if n > 0 && &serial[..n] != b"rustos-root" {
                                continue;
                            }
                        }
                        if BLOCK.lock().is_none() {
                            *BLOCK.lock() = Some(dev);
                        }
                    }
                }
                DeviceType::Input => *KEYBOARD.lock() = VirtIOInput::new(bus).ok(),
                DeviceType::Console => *SERIAL.lock() = VirtIOConsole::new(bus).ok(),
                DeviceType::Network => net = Some(bus),
                _ => {}
            }
        }
    }
    net
}
pub fn block_count() -> usize {
    BLOCK.lock().as_ref().map_or(0, |b| b.capacity() as usize)
}
pub fn read_block(lba: usize, buf: &mut [u8; 512]) -> Result<(), &'static str> {
    BLOCK
        .lock()
        .as_mut()
        .ok_or("no disk")?
        .read_blocks(lba, buf)
        .map_err(|_| "read error")
}
pub fn write_block(lba: usize, buf: &[u8; 512]) -> Result<(), &'static str> {
    BLOCK
        .lock()
        .as_mut()
        .ok_or("no disk")?
        .write_blocks(lba, buf)
        .map_err(|_| "write error")
}
pub fn flush() -> Result<(), &'static str> {
    if let Some(b) = BLOCK.lock().as_mut() {
        b.flush().map_err(|_| "flush error")?
    }
    Ok(())
}
pub fn read_blocks(lba: usize, buf: &mut [u8]) -> Result<(), &'static str> {
    BLOCK
        .lock()
        .as_mut()
        .ok_or("no disk")?
        .read_blocks(lba, buf)
        .map_err(|_| "read error")
}

pub fn has_console() -> bool {
    SERIAL.lock().is_some()
}
pub fn has_input() -> bool {
    KEYBOARD.lock().is_some()
}
pub fn mirror(c: u8) {
    if let Some(mut guard) = SERIAL.try_lock() {
        if let Some(console) = guard.as_mut() {
            let _ = console.send(c);
        }
    }
}
// Translate the Linux input keycodes sent by a VirtIO keyboard to the
// serial shell's existing character stream. Ignore non-key events.
pub fn key() -> Option<u8> {
    use core::sync::atomic::{AtomicBool, Ordering::Relaxed};
    static SHIFT: AtomicBool = AtomicBool::new(false);
    let mut kbd = KEYBOARD.lock();
    let dev = kbd.as_mut()?;
    while let Some(ev) = dev.pop_pending_event() {
        if ev.event_type != 1 {
            continue;
        }
        if ev.code == 42 || ev.code == 54 {
            SHIFT.store(ev.value != 0, Relaxed);
            continue;
        }
        if ev.value == 0 {
            continue;
        }
        let shift = SHIFT.load(Relaxed);
        let c = match ev.code {
            2..=13 => {
                (if shift {
                    b"!@#$%^&*()_+"
                } else {
                    b"1234567890-="
                })[(ev.code - 2) as usize]
            }
            14 => 127,
            15 => 9,
            28 => 13,
            57 => 32,
            16..=25 => b"qwertyuiop"[(ev.code - 16) as usize],
            30..=38 => b"asdfghjkl"[(ev.code - 30) as usize],
            44..=50 => b"zxcvbnm"[(ev.code - 44) as usize],
            51..=53 => (if shift { b"<>?" } else { b",./" })[(ev.code - 51) as usize],
            _ => continue,
        };
        return Some(if shift { c.to_ascii_uppercase() } else { c });
    }
    None
}
