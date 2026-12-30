//! Host tests for the same no_std VFS code. No QEMU or external crates needed.
//! rustc --edition=2021 --test src/fs/host.rs -o /tmp/oslab-fs && /tmp/oslab-fs
#![allow(dead_code)]
extern crate alloc;
extern crate self as spin;

pub struct Mutex<T>(std::sync::Mutex<T>);
impl<T> Mutex<T> {
    pub const fn new(t: T) -> Self {
        Self(std::sync::Mutex::new(t))
    }
    pub fn lock(&self) -> std::sync::MutexGuard<'_, T> {
        self.0.lock().unwrap()
    }
}

mod swap {pub fn available()->bool{false} pub fn active()->bool{false}}
mod arch {
    pub fn epoch() -> u64 {
        100
    }
}
#[path = "../identity.rs"]
mod identity;
mod devices {
    use super::Mutex;
    pub static DISK: Mutex<Vec<[u8; 512]>> = Mutex::new(Vec::new());
    pub static FAILED: Mutex<Option<usize>> = Mutex::new(None);
    pub fn block_count() -> usize {
        DISK.lock().len()
    }
    pub fn read_block(lba: usize, buf: &mut [u8; 512]) -> Result<(), &'static str> {
        buf.copy_from_slice(&DISK.lock()[lba]);
        Ok(())
    }
    pub fn read_blocks(lba: usize, buf: &mut [u8]) -> Result<(), &'static str> {
        let disk = DISK.lock();
        for (i, chunk) in buf.chunks_mut(512).enumerate() {
            chunk.copy_from_slice(&disk[lba + i]);
        }
        Ok(())
    }
    pub fn write_block(lba: usize, buf: &[u8; 512]) -> Result<(), &'static str> {
        if Some(lba) == *FAILED.lock() {
            return Err("I/O error");
        }
        DISK.lock()[lba].copy_from_slice(buf);
        Ok(())
    }
    pub fn flush() -> Result<(), &'static str> {
        Ok(())
    }
}
#[path = "mod.rs"]
mod fs;
static GUARD: Mutex<()> = Mutex::new(());
fn reset() -> std::sync::MutexGuard<'static, ()> {
    let guard = GUARD.lock();
    *devices::FAILED.lock() = None;
    *devices::DISK.lock() = vec![[0; 512]; 128];
    identity::change(0);
    assert!(fs::init().contains("initialized"));
    guard
}

fn run(cmd: &str) -> Result<String, String> {
    fs::command(&cmd.split_whitespace().collect::<Vec<_>>(), "").unwrap()
}
fn ok(cmd: &str) -> String {
    run(cmd).unwrap_or_else(|e| panic!("{cmd}: {e}"))
}
fn bad(cmd: &str) {
    assert!(run(cmd).is_err(), "expected error for {cmd}");
}

#[test]
fn paths_inodes_and_links() {
    let _g = reset();
    ok("mkdir -p /tmp/d/sub");
    ok("cd /tmp/d");
    ok("write x hello");
    ok("ln x sub/second");
    ok("ln -s ../x sub/relative");
    ok("append sub/second ,world");
    assert_eq!(fs::read("sub/relative").unwrap(), b"hello,world");
    assert_eq!(ok("realpath sub/relative"), "/tmp/d/x\n");
    assert_eq!(ok("readlink sub/relative"), "../x\n");
    assert!(ok("stat x").contains("Links: 2"));
    assert_eq!(ok("du -s ."), "15\t.\n");
    ok("mv /tmp/d /tmp/renamed");
    assert_eq!(fs::cwd(), "/tmp/renamed");
    bad("rm -r /tmp/renamed");
    bad("mv /tmp/renamed sub/");
    bad("cp -r /tmp/renamed sub/");
    ok("rm x");
    assert!(fs::read("sub/relative").is_err());
    assert_eq!(fs::read("sub/second").unwrap(), b"hello,world");
    ok("ln -s cycle cycle");
    assert!(fs::read("cycle").is_err());
    ok("cd /");
    ok("rm -r /tmp/renamed");
    assert!(fs::list("/tmp").unwrap().is_empty());
}

#[test]
fn file_commands_and_reboot() {
    let _g = reset();
    ok("mkdir -p /tmp/d/sub");
    ok("cd /tmp/d");
    ok("touch a b .hidden");
    ok("write sub/file.txt hi");
    ok("append sub/file.txt !");
    ok("cp -r sub clone");
    ok("write clone/file.txt goodbye");
    assert_eq!(fs::read("sub/file.txt").unwrap(), b"hi!");
    assert_eq!(
        ok("find . -name *.txt -type f"),
        "./clone/file.txt\n./sub/file.txt\n"
    );
    assert_eq!(ok("ls"), "a\nb\nclone\nsub\n");
    assert!(ok("ls -la").contains(".hidden"));
    ok("truncate -s 5 a");
    assert_eq!(fs::read("a").unwrap(), vec![0; 5]);
    ok("install -m 750 sub/file.txt script");
    assert!(fs::executable("script"));
    assert!(!fs::executable("sub/file.txt"));
    ok("sync");
    assert!(fs::init().contains("mounted"));
    assert_eq!(fs::read("/tmp/d/sub/file.txt").unwrap(), b"hi!");
    assert_eq!(fs::read("/tmp/d/clone/file.txt").unwrap(), b"goodbye");
    assert!(fs::executable("/tmp/d/script"));
    bad("touch /tmp/created /missing/file");
    assert!(!fs::list("/tmp").unwrap().contains(&"created".to_string()));
    ok("rm -r /tmp/d");
    fs::init();
    assert!(fs::list("/tmp").unwrap().is_empty());
}

#[test]
fn permissions_and_sticky_bit() {
    let _g = reset();
    ok("write /root/secret root-only");
    ok("write /tmp/public root");
    ok("chmod 644 /tmp/public");
    ok("ln -s /root/secret /tmp/link");
    ok("mkdir /tmp/share");
    ok("chown student:student /tmp/share");
    identity::change(1000);
    bad("cd /root");
    assert!(fs::read("/tmp/link").is_err());
    bad("rm /tmp/public");
    bad("mv /tmp/public /tmp/new");
    bad("chmod 666 /tmp/public");
    bad("write /tmp/public hacked");
    ok("cd");
    assert_eq!(fs::cwd(), "/home/student");
    ok("umask 077");
    ok("touch bin");
    assert!(ok("stat bin").contains("0600"));
    ok("chmod u+x bin");
    assert!(fs::executable("bin"));
    ok("write /tmp/share/doc student");
    bad("chown root /tmp/share/doc");
    bad("chgrp root /tmp/share/doc");
    ok("chmod a-w /tmp/share/doc");
    bad("append /tmp/share/doc denied");
    identity::change(0);
    assert_eq!(fs::read("/tmp/public").unwrap(), b"root");
}

#[test]
fn failed_commit_full_disk_and_corruption_recovery() {
    let _g = reset();
    ok("write /tmp/f first");
    // Generation 2 is in slot 1. Fail the commit record at block 0.
    *devices::FAILED.lock() = Some(0);
    bad("write /tmp/f second");
    assert_eq!(fs::read("/tmp/f").unwrap(), b"first");
    *devices::FAILED.lock() = None;
    fs::init();
    assert_eq!(fs::read("/tmp/f").unwrap(), b"first");
    bad("truncate -s 32000 /tmp/f");
    assert_eq!(fs::read("/tmp/f").unwrap(), b"first");
    ok("write /tmp/f third");
    devices::DISK.lock()[1][5] ^= 1;
    assert!(fs::sync().is_err());
    assert!(fs::init().contains("recovered"));
    assert_eq!(fs::read("/tmp/f").unwrap(), b"first");
    devices::DISK.lock()[65][5] ^= 1;
    let damaged = devices::DISK.lock().clone();
    assert!(fs::init().contains("ramfs"));
    ok("write /tmp/volatile yes");
    assert_eq!(*devices::DISK.lock(), damaged);
}

#[test]
fn virtual_files_and_no_disk() {
    let _g = reset();
    devices::DISK.lock().clear();
    assert!(fs::init().contains("volatile"));
    fs::set_virtual("/proc/uptime", || b"now".to_vec());
    assert_eq!(fs::read("/proc/uptime").unwrap(), b"now");
    bad("write /proc/uptime overwrite");
    bad("mv /proc /mnt");
    bad("touch /proc/hidden");
    bad("touch /dev/fake");
    assert_eq!(fs::read("/dev/zero").unwrap(), vec![0; 4096]);
    fs::write("/dev/null", b"drop", false).unwrap();
    assert!(fs::read("/dev/null").unwrap().is_empty());
    assert!(fs::write("/dev/full", b"x", false).is_err());
    ok("touch /tmp/volatile");
    fs::init();
    assert!(fs::read("/tmp/volatile").is_err());
}

#[test]
fn unknown_nonempty_image_is_not_formatted() {
    let _g = reset();
    let mut data = vec![[0; 512]; 129];
    data[128][510] = 0xff;
    *devices::DISK.lock() = data.clone();
    assert!(fs::init().contains("ramfs"));
    ok("touch /tmp/untouched");
    assert_eq!(*devices::DISK.lock(), data);
}

#[test]
fn every_advertised_command_is_registered() {
    for name in fs::COMMANDS {
        assert!(
            fs::HELP.split_ascii_whitespace().any(|item| item == *name),
            "{name}"
        );
    }
    let _g = reset();
    for name in fs::COMMANDS {
        assert!(fs::command(&[name], "").is_some());
    }
    assert!(fs::command(&["not-a-command"], "").is_none());
}

#[test]
fn archive_extraction_is_atomic_and_confined() {
    let _g = reset();
    ok("mkdir /tmp/out");
    ok("ln -s /home/student /tmp/out/link");
    assert!(fs::member_info("/tmp/out/link").is_err());
    assert!(fs::member_info("/tmp/out/link/README.txt").is_err());
    assert!(fs::member_info("/dev/zero").is_err());
    for escape in [
        "../escape",
        "/tmp/escape",
        "link/escape",
        "a//b",
        "a/./b",
        "a/../../escape",
    ] {
        let batch: &[(&str, Option<&[u8]>, u16)] = &[
            ("earlier", Some(b"test"), 0o640),
            (escape, Some(b"bad"), 0o644),
        ];
        assert!(fs::unpack("/tmp/out", batch).is_err());
        assert_eq!(fs::list("/tmp/out").unwrap(), ["link"]);
    }
    let files: &[(&str, Option<&[u8]>, u16)] = &[
        ("dir/", None, 0o555),
        ("dir/nested/run", Some(b"run"), 0o755),
        ("empty", None, 0o700),
    ];
    fs::unpack("/tmp/out", files).unwrap();
    assert_eq!(fs::cwd(), "/");
    assert_eq!(fs::member_info("/tmp/out/dir").unwrap(), (true, 0o555, 100));
    assert!(fs::executable("/tmp/out/dir/nested/run"));
    assert!(fs::unpack("/tmp/out", files).is_err());
    fs::init();
    assert_eq!(fs::read("/tmp/out/dir/nested/run").unwrap(), b"run");
}

#[test]
fn virtual_elf_and_install() {
    let _g = reset();
    fs::set_virtual("/bin/hello", || b"\x7fELFtest".to_vec());
    assert_eq!(fs::stat_len("/bin/hello").unwrap(), 8);
    assert!(fs::executable("/bin/hello"));
    assert_eq!(ok("file /bin/hello"), "/bin/hello: ELF\n");
    bad("mv /bin /elf");
    bad("chmod 700 /bin/hello");
    ok("write /tmp/target untouched");
    ok("ln -s /tmp/target /tmp/link");
    ok("install /bin/hello /tmp/link");
    assert_eq!(fs::read("/tmp/target").unwrap(), b"untouched");
    fs::sync().unwrap();
    fs::init();
    assert_eq!(fs::read("/tmp/link").unwrap(), b"\x7fELFtest");
    assert!(fs::executable("/tmp/link"));
}

#[test]
fn recursive_listing_and_copy_have_no_aliasing() {
    let _g = reset();
    ok("mkdir -p /tmp/folder/sub");
    ok("cd /tmp/folder");
    ok("write a abcde");
    ok("write b abc");
    ok("write .hidden z");
    ok("ln b sub/child");
    assert_eq!(ok("ls -S"), "a\nb\nsub\n");
    assert_eq!(ok("ls -r"), "sub\nb\na\n");
    assert_eq!(ok("ls -R"), ".:\na\nb\nsub\n./sub:\nchild\n");
    assert_eq!(ok("du -s ."), "9\t.\n");
    ok("cp a b");
    ok("write a changed");
    assert_eq!(fs::read("sub/child").unwrap(), b"abcde");
    ok("ln -s b symlink");
    bad("cp b symlink");
    bad("cp b sub/child");
}

const CREATE_RW: usize = 0x42;
const APPEND: usize = 0x400;
const DIRECTORY: usize = 0x10000;

#[test]
fn handles_retain_identity_when_paths_are_replaced_or_deleted() {
    let _g = reset();
    let mut held = fs::open("/tmp/a", CREATE_RW, 0o666).unwrap();
    held.write(b"first").unwrap();
    fs::link("/tmp/a", "/tmp/b").unwrap();
    let mut second = fs::open("/tmp/b", 2, 0).unwrap();
    let meta = held.stat().unwrap();
    assert_eq!(
        (meta.mode, meta.uid, meta.gid, meta.nlink, meta.mtime),
        (0o100644, 0, 0, 2, 100)
    );
    assert_eq!(second.stat().unwrap().ino, meta.ino);
    fs::rename("/tmp/a", "/tmp/b").unwrap(); // two names of one inode
    assert_eq!(second.stat().unwrap().nlink, 2);
    fs::unlink("/tmp/a", false).unwrap();
    assert_eq!(held.stat().unwrap().nlink, 1);
    ok("write /tmp/a replacement");
    fs::rename("/tmp/a", "/tmp/b").unwrap();
    assert_eq!(held.stat().unwrap().nlink, 0);
    assert_ne!(meta.ino, fs::stat("/tmp/b", true).unwrap().ino);
    held.write(b"!").unwrap();
    assert_eq!(second.read(99).unwrap(), b"first!");
    assert_eq!(fs::read("/tmp/b").unwrap(), b"replacement");
    drop(held);
    second.truncate(25_000).unwrap();
    assert_eq!(second.seek(0, 1).unwrap(), 6);
    bad("truncate -s 10000 /tmp/b");
    assert!(second.truncate(32_000).is_err());
    assert_eq!(second.stat().unwrap().size, 25_000);
    fs::sync().unwrap();
    drop(second);
    ok("truncate -s 10000 /tmp/b");
    fs::init();
    assert!(fs::stat("/tmp/a", true).is_err());
    assert_eq!(fs::stat_len("/tmp/b").unwrap(), 10000);
}

#[test]
fn independent_positions_append_pread_pwrite_and_zero_fill() {
    let _g = reset();
    let mut a = fs::open("/tmp/file", CREATE_RW | APPEND, 0o666).unwrap();
    let mut b = fs::open("/tmp/file", 2 | APPEND, 0).unwrap();
    a.write(b"abc").unwrap();
    b.write(b"DEF").unwrap();
    assert_eq!(a.seek(-2, 1).unwrap(), 1);
    a.write(b"+").unwrap();
    assert_eq!(a.seek(0, 1).unwrap(), 7);
    assert_eq!(b.seek(0, 1).unwrap(), 6);
    a.pwrite(b"X", 1).unwrap();
    assert_eq!(b.pread(8, 0).unwrap(), b"aXcDEF+");
    assert_eq!(b.read(8).unwrap(), b"+");
    assert_eq!(a.seek(2, 2).unwrap(), 9);
    assert!(a.seek(-10, 1).is_err());
    assert!(a.seek(isize::MAX, 2).is_err());
    assert_eq!(a.seek(0, 1).unwrap(), 9);
    assert_eq!(a.read(8).unwrap(), b"");
    assert!(b.pwrite(b"xy", usize::MAX).is_err());
    assert!(b.pread(1, usize::MAX).is_err());
    b.pwrite(b"", 90).unwrap();
    assert_eq!(b.stat().unwrap().size, 7);
    let mut c = fs::open("/tmp/file", 2, 0).unwrap();
    c.seek(9, 0).unwrap();
    c.write(&[0xff]).unwrap();
    assert_eq!(b.pread(4, 6).unwrap(), b"+\0\0\xff");
    a.truncate(2).unwrap();
    assert_eq!(c.seek(0, 1).unwrap(), 10);
    assert_eq!(fs::read("/tmp/file").unwrap(), b"aX");
    drop(fs::open("/tmp/file", 0x201, 0).unwrap());
    assert_eq!(a.stat().unwrap().size, 0);
}

#[test]
fn flags_permissions_symlink_creation_and_sticky_directories() {
    let _g = reset();
    fs::symlink("new", "/tmp/alias").unwrap();
    assert_eq!(fs::readlink("/tmp/alias").unwrap(), "new");
    assert_eq!(fs::stat("/tmp/alias", false).unwrap().mode, 0o120777);
    for flags in [CREATE_RW | 0x80, CREATE_RW | 0x20000, 3, 0x200, 0x40000000] {
        assert!(fs::open("/tmp/alias", flags, 0o644).is_err());
    }
    assert!(fs::stat("/tmp/new", true).is_err());
    let mut fd = fs::open("/tmp/alias", CREATE_RW, 0o644).unwrap();
    fd.write(b"abc").unwrap();
    assert_eq!(
        fs::stat("/tmp/new", true).unwrap().ino,
        fd.stat().unwrap().ino
    );
    assert!(fs::open("/tmp/alias", 0x2c2, 0).is_err()); // EXCL cannot truncate
    assert!(fs::open("/tmp/new", DIRECTORY, 0).is_err());
    assert!(fs::open("/tmp", 2, 0).is_err());
    assert!(fs::access("/tmp/new", 1).is_err());
    identity::change(1000);
    fs::access("/tmp/alias", 4).unwrap();
    assert!(fs::access("/tmp/alias", 2).is_err());
    assert!(fs::open("/tmp/alias", 0x201, 0).is_err());
    assert!(fs::unlink("/tmp/new", false).is_err());
    assert!(fs::rename("/tmp/new", "/tmp/other").is_err());
    let mut ro = fs::open("/tmp/alias", 0, 0).unwrap();
    assert!(ro.truncate(0).is_err());
    assert!(ro.write(b"x").is_err());
    fd.write(b"!").unwrap(); // changing identity cannot revoke an open description
    assert_eq!(ro.read(10).unwrap(), b"abc!");
    let mut wo = fs::open("/tmp/own", 0x41, 0).unwrap();
    wo.write(b"own").unwrap();
    assert!(wo.read(10).is_err());
    assert!(fs::open("/tmp/own", 0, 0).is_err());
    assert_eq!(wo.stat().unwrap().uid, 1000);
    assert!(fs::rename("/tmp/own", "/tmp/new").is_err());
    assert!(fs::stat("/tmp/own", false).is_ok());
}

#[test]
fn directory_cookies_paths_and_atomic_rename() {
    let _g = reset();
    fs::mkdir("/tmp/sub", 0o751).unwrap();
    let mut dir = fs::open("/tmp/sub", DIRECTORY, 0).unwrap();
    fs::mkdir("/tmp/sub/child", 0o755).unwrap();
    ok("write /tmp/sub/f data");
    fs::symlink("f", "/tmp/sub/h").unwrap();
    assert!(fs::rename("/tmp/sub", "/tmp/sub/child/x").is_err());
    assert!(fs::rename("/tmp/sub/f", "/tmp/sub/child").is_err());
    assert!(fs::unlink("/tmp/sub/f", true).is_err());
    assert!(fs::unlink("/tmp/sub", false).is_err());
    assert!(fs::unlink("/tmp/sub", true).is_err());
    fs::rename("/tmp/sub", "/tmp/new").unwrap();
    assert_eq!(dir.path().unwrap(), "/tmp/new");
    assert_eq!(dir.stat().unwrap().mode, 0o40751);
    assert!(dir.getdents(23).is_err());
    let mut cookie = 0;
    for (name, kind) in [(".", 4), ("..", 4), ("child", 4), ("f", 8), ("h", 10)] {
        let bytes = dir.getdents(32).unwrap();
        cookie += 1;
        assert_eq!(i64::from_le_bytes(bytes[8..16].try_into().unwrap()), cookie);
        assert_eq!(
            u16::from_le_bytes(bytes[16..18].try_into().unwrap()) as usize,
            bytes.len()
        );
        assert_eq!(bytes[18], kind);
        assert_eq!(&bytes[19..19 + name.len()], name.as_bytes());
        assert_eq!(bytes[19 + name.len()], 0);
    }
    assert!(dir.getdents(4096).unwrap().is_empty());
    dir.seek(0, 0).unwrap();
    assert_eq!(dir.getdents(4096).unwrap().len(), 128);
    ok("rm -r /tmp/new");
    assert!(dir.path().is_err());
    assert_eq!(dir.stat().unwrap().nlink, 0);
    assert_eq!(dir.stat().unwrap().size, 0);
}

#[test]
fn fd_failure_does_not_advance_retarget_or_persist() {
    let _g = reset();
    let mut f = fs::open("/tmp/file", CREATE_RW, 0o644).unwrap();
    f.write(b"saved").unwrap();
    let old = devices::DISK.lock().clone();
    let generation = |i| u64::from_le_bytes(old[i as usize][8..16].try_into().unwrap());
    *devices::FAILED.lock() = Some(if generation(0) < generation(64) {
        0
    } else {
        64
    });
    assert!(f.write(b"bad").is_err());
    assert!(fs::unlink("/tmp/file", false).is_err());
    assert_eq!(f.seek(0, 1).unwrap(), 5);
    assert_eq!(f.stat().unwrap().nlink, 1);
    *devices::FAILED.lock() = None;
    fs::init();
    assert!(f.read(1).is_err()); // stale handles cannot access a remounted inode
    assert_eq!(fs::read("/tmp/file").unwrap(), b"saved");
    let mut current = fs::open("/tmp/file", 2, 0).unwrap();
    drop(f);
    fs::unlink("/tmp/file", false).unwrap();
    assert_eq!(current.read(10).unwrap(), b"saved");
    fs::init();
    assert!(fs::stat("/tmp/file", true).is_err());
}

#[test]
fn devices_and_library_are_virtual() {
    let _g = reset();
    fs::set_virtual("/lib/liblesson.so", || b"\x7fELFtest".to_vec());
    let mut lib = fs::open("/lib/liblesson.so", 0, 0).unwrap();
    assert_eq!(lib.read(4).unwrap(), b"\x7fELF");
    assert_eq!(lib.read(4).unwrap(), b"test");
    assert!(fs::open("/lib/liblesson.so", 1, 0).is_err());
    assert!(fs::open("/lib/fake", CREATE_RW, 0).is_err());
    assert!(fs::access("/lib", 2).is_err());
    fs::access("/dev/null", 2).unwrap();
    assert!(fs::open("/dev/full", 1, 0).unwrap().write(b"x").is_err());
    assert_eq!(
        fs::open("/dev/zero", 0, 0).unwrap().read(511).unwrap(),
        vec![0; 511]
    );
    assert_eq!(fs::open("/dev/null", 2, 0).unwrap().write(b"x").unwrap(), 1);
    fs::sync().unwrap();
    fs::init();
    assert!(fs::list("/lib").unwrap().is_empty());
}

#[test]
fn cli_modes_no_clobber_and_no_create() {
    let _g = reset();
    identity::change(1000);
    ok("umask 077");
    ok("mkdir -p -m 751 /tmp/data/dir");
    assert_eq!(fs::stat("/tmp/data", true).unwrap().mode, 0o40700);
    assert_eq!(fs::stat("/tmp/data/dir", true).unwrap().mode, 0o40751);
    ok("mkdir -m 700 -p /tmp/data/dir");
    assert_eq!(fs::stat("/tmp/data/dir", true).unwrap().mode, 0o40751);
    ok("cd /tmp/data");
    ok("mkdir -m755 src dst");
    ok("write src/new first");
    ok("write src/file second");
    ok("mkdir dst/src");
    ok("write dst/src/file saved");
    ok("cp -rn src dst");
    ok("mv -n src/file dst/src/file");
    assert_eq!(fs::read("src/file").unwrap(), b"second");
    assert_eq!(fs::read("dst/src/file").unwrap(), b"saved");
    assert_eq!(fs::read("dst/src/new").unwrap(), b"first");
    ok("touch -c missing missing/nested dst/src/file");
    ok("rm -f missing/nested");
    assert!(fs::stat("missing", false).is_err());
    bad("touch -c /root/invisible");
    bad("rm -f /root/invisible");
}
