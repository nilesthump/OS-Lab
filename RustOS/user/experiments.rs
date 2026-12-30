//! Integration exercises compiled into the unprivileged ELF.
use super::*;

fn call5(id: usize, a: usize, b: usize, c: usize, d: usize, e: usize) -> isize {
    let result;
    unsafe {
        asm!("ecall",in("a7")id,inlateout("a0")a=>result,in("a1")b,in("a2")c,in("a3")d,in("a4")e,options(nostack))
    }
    result
}
pub fn posix() {
    let cwd = (-100isize) as usize;
    let root = b"/tmp/rustos-posix-lab\0".as_ptr() as usize;
    let a = b"one\0".as_ptr() as usize;
    let b = b"two\0".as_ptr() as usize;
    let link = b"link\0".as_ptr() as usize;
    assert_eq!(call(34, cwd, root, 0o700), 0);
    let dir = call5(56, cwd, root, 65536, 0, 0);
    assert!(dir >= 3);
    let dir = dir as usize;
    let fd = call5(56, dir, a, 2 | 64 | 128, 0o600, 0);
    assert!(fd >= 3);
    let fd = fd as usize;
    assert!(call5(56, dir, a, 2 | 64 | 128, 0o600, 0) < 0);
    assert_eq!(write(fd, b"hello"), 5);
    let other = call(23, fd, 0, 0);
    assert!(other >= 3);
    let other = other as usize;
    assert_eq!(call(62, other, 1, 0), 1);
    let mut bytes = [0; 512];
    let ptr = bytes.as_mut_ptr() as usize;
    assert_eq!(read(fd, &mut bytes[..2]), 2);
    assert_eq!(&bytes[..2], b"el");
    assert_eq!(call5(68, fd, b"H".as_ptr() as usize, 1, 0, 0), 1);
    assert_eq!(call5(67, other, ptr, 5, 0, 0), 5);
    assert_eq!(&bytes[..5], b"Hello");
    assert_eq!(call(62, fd, 0, 1), 3);
    assert_eq!(call(80, other, ptr, 0), 0);
    assert_eq!(u64::from_le_bytes(bytes[48..56].try_into().unwrap()), 5);
    writeln!(Console, "PASS openat dup seek pread pwrite fstat").unwrap();
    assert_eq!(call5(37, dir, a, dir, b, 0), 0);
    assert_eq!(call(35, dir, a, 0), 0);
    assert_eq!(call5(38, dir, b, dir, a, 0), 0);
    assert_eq!(call(35, dir, a, 0), 0);
    assert_eq!(call(46, fd, 3, 0), 0);
    assert_eq!(call5(67, other, ptr, 5, 0, 0), 3);
    assert_eq!(&bytes[..3], b"Hel");
    assert_eq!(call(57, fd, 0, 0), 0);
    assert_eq!(call(57, other, 0, 0), 0);
    writeln!(Console, "PASS link rename unlink truncate").unwrap();
    assert_eq!(call(36, a, dir, link), 0);
    assert_eq!(call5(78, dir, link, ptr, 512, 0), 3);
    assert_eq!(&bytes[..3], b"one");
    let n = call(61, dir, ptr, 512);
    assert!(n > 0 && bytes[..n as usize].windows(5).any(|s| s == b"link\0"));
    assert_eq!(call(35, dir, link, 0), 0);
    assert_eq!(call(57, dir, 0, 0), 0);
    assert_eq!(call(35, cwd, root, 512), 0);
    writeln!(Console, "PASS mkdirat getdents64 symlink readlinkat").unwrap();
}
pub fn cow() {
    let base = call(222, 4096 * 32, 0, 0);
    assert!(base > 0);
    let p = base as *mut u8;
    unsafe { p.write_volatile(7) }
    let pid = call(220, 0, 0, 0);
    assert!(pid >= 0);
    if pid == 0 {
        unsafe {
            assert_eq!(p.read_volatile(), 7);
            p.write_volatile(99);
            assert_eq!(p.read_volatile(), 99);
        }
        exit(23)
    }
    let mut status = 0usize;
    assert_eq!(
        call(260, pid as usize, &mut status as *mut _ as usize, 0),
        pid
    );
    assert_eq!(status, 23);
    unsafe { assert_eq!(p.read_volatile(), 7) }
    assert_eq!(call(215, base as usize, 4096 * 32, 0), 0);
    writeln!(Console, "PASS COW parent=7 child=99 shared until write").unwrap();
}
pub fn swap() {
    if call(403, 0, 0, 0) < 0 {
        writeln!(Console, "swap disabled").unwrap();
        exit(1)
    }
    const N: usize = 320;
    let addr = call(222, 4096 * N, 0, 0);
    assert!(addr > 0);
    for i in 0..N {
        let page = (addr as usize + i * 4096) as *mut u64;
        unsafe {
            page.write_volatile((i + 1) as u64);
            page.add(511).write_volatile(!(i as u64));
        }
    }
    for i in 0..N {
        let page = (addr as usize + i * 4096) as *const u64;
        unsafe {
            assert_eq!(page.read_volatile(), (i + 1) as u64);
            assert_eq!(page.add(511).read_volatile(), !(i as u64));
        }
    }
    assert_eq!(call(215, addr as usize, 4096 * N, 0), 0);
    writeln!(Console, "PASS swap 320 pages verified and released").unwrap();
}
static READY: AtomicU32 = AtomicU32::new(0);
static HARTS: AtomicU32 = AtomicU32::new(0);
extern "C" fn parallel(_: usize) -> ! {
    let hart = call(402, 0, 0, 0);
    HARTS.fetch_or(1 << hart, Ordering::SeqCst);
    READY.fetch_add(1, Ordering::SeqCst);
    while READY.load(Ordering::SeqCst) < 2 {
        core::hint::spin_loop()
    }
    exit(0)
}
pub fn smp() {
    let addr = call(222, 16384, 0, 0);
    assert!(addr > 0);
    let tid = call(
        401,
        parallel as *const () as usize,
        addr as usize + 16384,
        0,
    );
    assert!(tid > 0);
    let hart = call(402, 0, 0, 0);
    HARTS.fetch_or(1 << hart, Ordering::SeqCst);
    READY.fetch_add(1, Ordering::SeqCst);
    while READY.load(Ordering::SeqCst) < 2 {
        core::hint::spin_loop()
    }
    assert_eq!(call(260, tid as usize, 0, 0), tid);
    let n = HARTS.load(Ordering::SeqCst).count_ones();
    writeln!(Console, "PASS barrier threads=2 distinct_harts={n}").unwrap();
}

pub fn pipe_blocking() {
    let mut fds = [0usize; 2];
    assert_eq!(call(59, fds.as_mut_ptr() as usize, 0, 0), 0);
    let pid = call(220, 0, 0, 0);
    assert!(pid >= 0);
    if pid == 0 {
        call(57, fds[0], 0, 0);
        call(101, 20, 0, 0);
        for i in 0..18u8 {
            assert_eq!(write(fds[1], &[i; 4096]), 4096);
        }
        exit(0);
    }
    call(57, fds[1], 0, 0);
    let mut data = [0; 4096];
    for i in 0..18u8 {
        assert_eq!(read(fds[0], &mut data), 4096);
        assert!(data.iter().all(|&v| v == i));
        if i == 0 {
            call(101, 100, 0, 0);
        }
    }
    assert_eq!(read(fds[0], &mut data), 0);
    assert_eq!(call(260, pid as usize, 0, 0), pid);
    writeln!(Console, "PASS blocking pipe 73728 bytes EOF").unwrap();
}
