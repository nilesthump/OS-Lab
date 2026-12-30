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
