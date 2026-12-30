//! Standalone, freestanding user ELF. There are no kernel symbols at link time.
#![no_std]
#![no_main]
mod experiments;
use core::{
    arch::asm,
    fmt::{self, Write},
};
fn call(id: usize, a: usize, b: usize, c: usize) -> isize {
    let ret;
    unsafe {
        asm!("ecall",in("a7")id,inlateout("a0")a=>ret,in("a1")b,in("a2")c,options(nostack));
    }
    ret
}
fn exit(status: usize) -> ! {
    call(93, status, 0, 0);
    loop {
        core::hint::spin_loop()
    }
}
fn write(fd: usize, bytes: &[u8]) -> isize {
    call(64, fd, bytes.as_ptr() as usize, bytes.len())
}
fn read(fd: usize, bytes: &mut [u8]) -> isize {
    call(63, fd, bytes.as_mut_ptr() as usize, bytes.len())
}
fn open(path: &str, flags: usize) -> isize {
    call(56, path.as_ptr() as usize, path.len(), flags)
}
// Use the same checked user-memory boundary as file I/O. Limit a single
// request/response exchange to one page of the user stack.
fn exchange(url: &str) {
    let (scheme, address) = url.split_once("://").unwrap();
    let Some((host, port)) = address.rsplit_once(':') else {
        exit(2)
    };
    let Ok(port) = port.parse::<u16>() else {
        exit(2)
    };
    let mut buf = [0u8; 4096];
    let n = read(0, &mut buf);
    if n <= 0 || n as usize == buf.len() {
        exit(2)
    }
    let reply: isize;
    unsafe {
        asm!("ecall",in("a7")400usize,inlateout("a0")host.as_ptr() as usize=>reply,
             in("a1")host.len(),in("a2")port as usize|((scheme=="udp") as usize)<<16,
             in("a3")buf.as_mut_ptr(),in("a4")n,in("a5")buf.len(),options(nostack));
    }
    if reply < 0 || write(1, &buf[..reply as usize]) < 0 {
        exit(1)
    }
}
struct Console;
impl Write for Console {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        if write(1, s.as_bytes()) < 0 {
            Err(fmt::Error)
        } else {
            Ok(())
        }
    }
}
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    let _ = writeln!(Console, "user assertion failed");
    exit(1)
}

fn fork_pipe() {
    let mut fds = [0usize; 2];
    assert_eq!(call(59, fds.as_mut_ptr() as usize, 0, 0), 0);
    let child = call(220, 0, 0, 0);
    assert!(child >= 0);
    if child == 0 {
        call(57, fds[0], 0, 0);
        assert_eq!(write(fds[1], b"from child"), 10);
        exit(17);
    }
    call(57, fds[1], 0, 0);
    let mut status = 0usize;
    assert_eq!(
        call(260, child as usize, &mut status as *mut _ as usize, 0),
        child
    );
    assert_eq!(status, 17);
    let mut buf = [0; 10];
    assert_eq!(read(fds[0], &mut buf), 10);
    assert_eq!(&buf, b"from child");
    writeln!(Console, "PASS fork pipe wait child={child} status={status}").unwrap();
}
use core::sync::atomic::{AtomicU32, Ordering};
static DOOR: AtomicU32 = AtomicU32::new(0);
extern "C" fn worker(_: usize) -> ! {
    while DOOR.load(Ordering::Acquire) == 0 {
        call(98, DOOR.as_ptr() as usize, 0, 0);
    }
    DOOR.store(2, Ordering::Release);
    exit(0)
}
fn thread_test() {
    let addr = call(222, 16384, 0, 0);
    assert!(addr > 0);
    let tid = call(401, worker as *const () as usize, addr as usize + 16384, 0);
    assert!(tid > 0);
    call(101, 10, 0, 0);
    DOOR.store(1, Ordering::Release);
    call(98, DOOR.as_ptr() as usize, 1, 1);
    assert_eq!(call(260, tid as usize, 0, 0), tid);
    assert_eq!(DOOR.load(Ordering::Acquire), 2);
    assert_eq!(call(215, addr as usize, 16384, 0), 0);
    writeln!(Console, "PASS clone shared memory futex").unwrap();
}
fn vmtest() {
    let base = call(214, 0, 0, 0) as usize;
    assert_eq!(call(214, base + 8192, 0, 0) as usize, base + 8192);
    unsafe {
        let ptr = (base + 4096) as *mut u8;
        assert_eq!(ptr.read_volatile(), 0);
        ptr.write_volatile(22);
        assert_eq!(ptr.read_volatile(), 22);
    }
    assert_eq!(call(214, base, 0, 0) as usize, base);
    let p = call(222, 8192, 0, 0);
    assert!(p > 0);
    unsafe {
        let ptr = (p + 4091) as *mut u8;
        for i in 0..10 {
            ptr.add(i).write_volatile(i as u8);
        }
        assert_eq!(ptr.add(9).read_volatile(), 9);
    }
    assert_eq!(call(215, p as usize, 8192, 0), 0);
    assert!(call(64, 1, p as usize, 1) < 0);
    assert!(call(64, 1, 0x80200000, 4) < 0);
    writeln!(Console, "PASS mmap munmap pointer-check").unwrap();
}
fn filetest(path: &str) {
    let fd = open(path, 1);
    assert!(fd >= 3);
    assert_eq!(write(fd as usize, b"userspace\n"), 10);
    assert_eq!(call(57, fd as usize, 0, 0), 0);
    let fd = open(path, 0);
    assert!(fd >= 3);
    let mut buf = [0; 32];
    assert_eq!(read(fd as usize, &mut buf), 10);
    assert_eq!(&buf[..10], b"userspace\n");
    writeln!(Console, "PASS open write close read {path}").unwrap();
}
#[no_mangle]
pub unsafe extern "C" fn _start(cmd: *const u8, len: usize) -> ! {
    let line = core::str::from_utf8(core::slice::from_raw_parts(cmd, len)).unwrap();
    let (name, args) = line.split_once(' ').unwrap_or((line, ""));
    let pid = call(172, 0, 0, 0);
    match name.rsplit('/').next().unwrap() {
        "hello" => writeln!(
            Console,
            "hello from U-mode pid={pid} ppid={} uid={} {args}",
            call(173, 0, 0, 0),
            call(174, 0, 0, 0)
        )
        .unwrap(),
        "busy" => loop {
            asm!("nop", options(nomem, nostack));
        },
        "burn" => {
            // No syscalls inside the loop. Only a hardware timer can preempt it.
            let n = args.parse::<usize>().unwrap_or(10_000_000);
            for i in 0..n {
                core::hint::black_box(i);
            }
            writeln!(Console, "burn pid={pid} iterations={n}").unwrap();
        }
        "sleep" => {
            let secs = args.parse::<usize>().unwrap_or(1);
            call(101, secs.saturating_mul(1000), 0, 0);
        }
        "forktest" => {
            fork_pipe();
            experiments::pipe_blocking();
            thread_test();
        }
        "vmtest" => vmtest(),
        "cowtest" => experiments::cow(),
        "postest" => experiments::posix(),
        "swaptest" => experiments::swap(),
        "smptest" => experiments::smp(),
        "filetest" => filetest(if args.is_empty() {
            "/tmp/rustos-fd-test"
        } else {
            args
        }),
        "fault" => {
            asm!("ld zero, 0({})",in(reg)0x80200000usize);
            exit(2);
        }
        "execdemo" => {
            let cmd = b"hello exec-ok";
            call(221, cmd.as_ptr() as usize, cmd.len(), 0);
            exit(2);
        }
        "ucat" if args.starts_with("tcp://") || args.starts_with("udp://") => exchange(args),
        "ucat" => {
            let fd = if args.is_empty() { 0 } else { open(args, 0) };
            if fd < 0 {
                exit(1);
            }
            let mut buf = [0u8; 512];
            loop {
                let n = read(fd as usize, &mut buf);
                if n < 0 {
                    exit(1)
                }
                if n == 0 {
                    break;
                }
                if write(1, &buf[..n as usize]) < 0 {
                    exit(1)
                }
            }
        }
        _ => {
            writeln!(Console, "user ELF pid={pid} {line}").unwrap();
        }
    }
    exit(0)
}
