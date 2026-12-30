use alloc::alloc::{alloc_zeroed, dealloc, handle_alloc_error, Layout};
use core::ptr::NonNull;
use spin::Mutex;
use virtio_drivers::{
    device::blk::VirtIOBlk,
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

static BLOCK: Mutex<Option<VirtIOBlk<Dma, MmioTransport>>> = Mutex::new(None);
pub fn probe() -> Option<MmioTransport> {
    let mut net = None;
    for i in 1..=8 {
        let ptr = NonNull::new((0x10000000 + i * 0x1000) as *mut VirtIOHeader).unwrap();
        // QEMU virt reserves exactly these eight non-overlapping MMIO slots.
        if let Ok(bus) = unsafe { MmioTransport::new(ptr) } {
            match bus.device_type() {
                DeviceType::Block => *BLOCK.lock() = VirtIOBlk::new(bus).ok(),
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
