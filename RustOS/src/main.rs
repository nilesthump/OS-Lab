#![no_std]
#![no_main]
extern crate alloc;
use core::panic::PanicInfo;
use linked_list_allocator::LockedHeap;

macro_rules! print { ($($arg:tt)*) => {crate::arch::print(format_args!($($arg)*))} }
macro_rules! println { () => { print!("\n") }; ($($arg:tt)*) => { print!("{}\n",format_args!($($arg)*))} }
mod arch;
mod console;
mod fs;
mod identity;
mod manual;
mod net;
mod platform;
mod process;
mod shell;
mod smp;
mod swap;
mod system;
mod tools;
static NIC: core::sync::atomic::AtomicBool = core::sync::atomic::AtomicBool::new(false);
mod devices;
mod dynamic;
mod memory;
#[global_allocator]
static HEAP: LockedHeap = LockedHeap::empty();
const HEAP_SIZE: usize = 60 * 1024 * 1024;
#[panic_handler]
fn panic(info: &PanicInfo<'_>) -> ! {
    println!("\nKERNEL PANIC: {info}");
    arch::shutdown(false)
}

#[no_mangle]
extern "C" fn kmain(boot: usize, dtb: usize) -> ! {
    unsafe {
        HEAP.lock().init(0x8100_0000 as *mut u8, HEAP_SIZE);
    }
    let board = platform::Board::detect(dtb, boot);
    arch::set_timebase(board.timebase);
    memory::init();
    smp::init(boot, &board.cpus);
    println!(
        "\nRustOS / OS-Lab     RV64  ·  {} hart(s)  ·  128 MiB",
        smp::count()
    );
    let nic = devices::probe(&board.buses);
    println!(
        "virtio-blk: {} sectors   virtio-net: {}   RTC: {}",
        devices::block_count(),
        nic.is_some(),
        arch::epoch()
    );
    NIC.store(nic.is_some(), core::sync::atomic::Ordering::Relaxed);
    net::init(nic);
    println!("{}", fs::init());
    system::init();
    shell::run()
}
