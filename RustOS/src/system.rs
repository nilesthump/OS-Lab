use crate::{arch, devices, fs, identity, memory, process, HEAP};
use alloc::{format, string::String, vec::Vec};
use core::sync::atomic::Ordering::Relaxed;
pub const VERSION: &str = concat!(
    "RustOS ",
    env!("CARGO_PKG_VERSION"),
    " riscv64 QEMU-virt Sv39"
);
pub const PASSWD: &str =
    "root:x:0:0:root:/root:/bin/sh\nstudent:x:1000:1000:student:/home/student:/bin/sh\n";
pub const GROUP: &str = "root:x:0:root\nstudent:x:1000:student\n";
pub fn boot_log() -> String {
    format!("{}\nSBI timer {} Hz, UART 16550, RTC, {} CPU(s), 128 MiB\nSv39: kernel text RX, rodata R, data RW, stack guard\nvirtio-blk: {} sectors\n",VERSION,arch::ticks_ms()*1000,crate::smp::count(),devices::block_count())
}
pub fn mem() -> String {
    let (used, total) = memory::usage();
    let (heap, free) = {
        let heap = HEAP.lock();
        (heap.used(), heap.free())
    };
    format!("MemTotal: 131072 KiB\nMemAvailable: {} KiB\nHeapUsed: {} KiB\nHeapFree: {} KiB\nPageSize: 4096 B\nFramesUsed: {used}\nFramesFree: {}\n",free/1024+(total-used)*4,heap/1024,free/1024,total-used)+&crate::swap::status()
}
pub fn stats() -> String {
    format!(
        "switches {}\ntimer_preemptions {}\ndemand_faults {}\n",
        process::SWITCHES.load(Relaxed),
        process::TICKS.load(Relaxed),
        process::FAULTS.load(Relaxed)
    ) + &format!(
        "fork_shared {}\ncow_faults {}\ncow_copies {}\n",
        memory::SHARED.load(Relaxed),
        memory::COW.load(Relaxed),
        memory::COPIES.load(Relaxed)
    )
}
pub fn devices_text() -> String {
    let mut s = String::from("char   ttyS0      16550 UART\nclock  rtc0       Goldfish RTC\n");
    if devices::block_count() > 0 {
        s.push_str("block  vda        VirtIO\n");
    }
    if crate::swap::available() {
        s.push_str("block  vdb        VirtIO swap\n");
    }
    if devices::has_console() {
        s.push_str("char   hvc0       VirtIO console\n");
    }
    if devices::has_input() {
        s.push_str("input  keyboard0  VirtIO keyboard\n");
    }
    if crate::NIC.load(Relaxed) {
        s.push_str("net    eth0       VirtIO\n");
    }
    s
}
pub fn init() {
    fs::set_virtual("/proc/version", || format!("{VERSION}\n").into_bytes());
    fs::set_virtual("/proc/cpuinfo", || crate::smp::info().into_bytes());
    fs::set_virtual("/proc/meminfo", || mem().into_bytes());
    fs::set_virtual("/proc/uptime", || {
        format!("{}.{:03}\n", arch::millis() / 1000, arch::millis() % 1000).into_bytes()
    });
    fs::set_virtual("/proc/stat", || stats().into_bytes());
    fs::set_virtual("/proc/devices", || devices_text().into_bytes());
    fs::set_virtual("/etc/resolv.conf", || {
        crate::net::command(&["dns"], "")
            .and_then(Result::ok)
            .unwrap_or_default()
            .into_bytes()
    });
    fs::set_virtual("/etc/hostname", || b"rustos\n".to_vec());
    fs::set_virtual("/etc/passwd", || PASSWD.as_bytes().to_vec());
    fs::set_virtual("/etc/group", || GROUP.as_bytes().to_vec());
    fs::set_virtual("/proc/swaps", || crate::swap::status().into_bytes());
    fs::set_virtual("/bin/dynhello", || {
        include_bytes!(concat!(env!("OUT_DIR"), "/dynhello")).to_vec()
    });
    fs::set_virtual("/lib/liblesson.so", || {
        include_bytes!(concat!(env!("OUT_DIR"), "/liblesson.so")).to_vec()
    });
    for app in process::APPS {
        if *app == "dynhello" {
            continue;
        }
        fs::set_virtual(&format!("/bin/{app}"), || process::ELF.to_vec());
    }
}
pub fn date(secs: u64) -> String {
    let mut days = secs / 86400;
    let mut year = 1970;
    let leap = |y: u64| y % 4 == 0 && (y % 100 != 0 || y % 400 == 0);
    loop {
        let n = 365 + u64::from(leap(year));
        if days < n {
            break;
        }
        year += 1;
        days -= n;
    }
    let mut month = 1;
    for len in [
        31,
        28 + u64::from(leap(year)),
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ] {
        if days < len {
            break;
        }
        month += 1;
        days -= len;
    }
    format!(
        "{year}-{month:02}-{:02} {:02}:{:02}:{:02} UTC\n",
        days + 1,
        secs / 3600 % 24,
        secs / 60 % 60,
        secs % 60
    )
}
pub fn home() -> &'static str {
    if identity::uid() == 0 {
        "/root"
    } else {
        "/home/student"
    }
}
pub fn find(file: &str) -> Option<String> {
    if process::APPS.contains(&file) {
        return Some(format!("/bin/{file}"));
    }
    if file.contains('/') {
        return fs::executable(file).then(|| file.into());
    }
    ["/bin", "/usr/bin"]
        .iter()
        .map(|d| format!("{d}/{file}"))
        .find(|p| fs::executable(p))
}
pub fn all() -> Vec<&'static str> {
    let mut all = Vec::new();
    for group in [
        crate::shell::BUILTINS,
        fs::COMMANDS,
        crate::net::COMMANDS,
        crate::tools::COMMANDS,
        process::APPS,
    ] {
        all.extend_from_slice(group);
    }
    all.sort_unstable();
    all.dedup();
    all
}
