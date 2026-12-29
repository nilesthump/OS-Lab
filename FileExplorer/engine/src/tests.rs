use super::*;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

struct Scratch(PathBuf);
impl Scratch {
    fn new() -> Self {
        static SERIAL: AtomicUsize = AtomicUsize::new(0);
        loop {
            let path = std::env::temp_dir().join(format!(
                "os-lab-disk-{}-{}",
                std::process::id(),
                SERIAL.fetch_add(1, Ordering::Relaxed)
            ));
            match fs::create_dir(&path) {
                Ok(()) => return Self(path),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => panic!("{e}"),
            }
        }
    }
    fn open(&self) -> Volume {
        Volume::open(&self.0).unwrap()
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn run(v: &mut Volume, operation: Operation) -> Result<Answer> {
    v.execute(Request {
        version: None,
        revision: None,
        auto: true,
        operation,
    })
}

#[test]
fn full_volume_counts_copies_and_trash_and_rejects_one_more_byte() {
    let scratch = Scratch::new();
    let mut fs = Volume::load(&scratch.0).unwrap().0;
    let mut tx = fs.transaction();
    let file = tx.create(0, Kind::File, "第一份.txt").unwrap();
    tx.store(file, vec![b'x'; 1024 * 1024]);
    for i in 1..256 {
        let folder = tx.create(0, Kind::Folder, &format!("目录{i}")).unwrap();
        tx.apply(Operation::Copy {
            parent: folder,
            ids: vec![file],
        })
        .unwrap();
    }
    fs.commit(tx).unwrap();
    assert_eq!(fs.view().unwrap().used, 256 * 1024 * 1024);
    let revision = fs.index.revision;
    let too_large = Operation::Write {
        id: file,
        content: "x".repeat(1024 * 1024 + 1),
    };
    assert!(run(&mut fs, too_large).is_err());
    assert!(run(
        &mut fs,
        Operation::Copy {
            ids: vec![file],
            parent: 0
        }
    )
    .is_err());
    assert_eq!(fs.index.revision, revision);
    run(&mut fs, Operation::Delete { ids: vec![file] }).unwrap();
    assert_eq!(fs.index.used(), CAPACITY);
    run(&mut fs, Operation::Empty).unwrap();
    drop(fs);
    let disk = scratch.open();
    assert_eq!(disk.index.used(), CAPACITY - 1024 * 1024);
    let copy = disk
        .index
        .items
        .values()
        .find(|it| it.kind == Kind::File)
        .unwrap();
    assert_eq!(disk.bytes(copy).unwrap(), vec![b'x'; 1024 * 1024]);
}

#[test]
fn stale_command_and_failed_catalogue_commit_leave_the_saved_original() {
    let dir = Scratch::new();
    let mut fs = dir.open();
    assert!(Volume::open(&dir.0).is_err());
    let it = fs
        .index
        .items
        .values()
        .find(|it| it.kind == Kind::File)
        .unwrap()
        .clone();
    let before = fs.bytes(&it).unwrap();
    let op = || Operation::Write {
        id: it.id,
        content: "修改后".into(),
    };
    assert!(fs
        .execute(Request {
            version: None,
            revision: Some(0),
            auto: true,
            operation: op()
        })
        .is_err());
    let tmp = dir.0.join("catalog.tmp");
    fs::create_dir(&tmp).unwrap();
    assert!(run(&mut fs, op()).is_err());
    assert_eq!(fs.bytes(&it).unwrap(), before);
    drop(fs);
    fs::remove_dir(tmp).unwrap();
    let reopened = dir.open();
    assert_eq!(
        reopened.bytes(reopened.index.item(it.id).unwrap()).unwrap(),
        before
    );
}

#[test]
fn empty_disk_stays_empty_and_broken_index_is_never_reset() {
    let dir = Scratch::new();
    let mut disk = dir.open();
    let ids = disk.index.children(0).map(|it| it.id).collect();
    run(&mut disk, Operation::Delete { ids }).unwrap();
    run(&mut disk, Operation::Empty).unwrap();
    drop(disk);
    assert!(dir.open().index.items.is_empty());
    let catalog = dir.0.join("catalog.json");
    fs::write(&catalog, b"{").unwrap();
    assert!(Volume::open(&dir.0).is_err());
    assert_eq!(fs::read(catalog).unwrap(), b"{");
}

#[test]
fn reject_cycles_invalid_names_and_archive_destinations() {
    let dir = Scratch::new();
    let mut disk = dir.open();
    let mut tx = disk.transaction();
    let folder = tx.create(0, Kind::Folder, "待整理").unwrap();
    let inner = tx.create(folder, Kind::Folder, "图书").unwrap();
    let zip = tx.compress(vec![folder], 0, "备份").unwrap();
    disk.commit(tx).unwrap();
    for parent in [inner, folder, zip] {
        for op in [
            Operation::Move {
                parent,
                ids: vec![folder],
            },
            Operation::Copy {
                parent,
                ids: vec![folder],
            },
        ] {
            assert!(run(&mut disk, op).is_err());
        }
    }
    for name in [
        "../越界.txt",
        "..",
        "二进制.exe",
        "x/y.md",
        "a\\b.md",
        "x.zip",
    ] {
        assert!(run(
            &mut disk,
            Operation::Create {
                parent: 0,
                kind: Kind::File,
                name: name.into()
            }
        )
        .is_err());
    }
    assert!(run(
        &mut disk,
        Operation::Extract {
            path: "/备份.zip".into(),
            ids: vec![zip]
        }
    )
    .is_err());
    assert_eq!(disk.index.resolve("/待整理/图书").unwrap(), inner);
}

#[test]
fn reserved_extensions_and_dotfiles_keep_their_suffix_on_conflict() {
    let dir = Scratch::new();
    let mut v = dir.open();
    for (kind, raw, numbered) in [
        (Kind::File, ".env", "(1).env"),
        (Kind::Folder, "目录.v1", "目录.v1 (1)"),
        (Kind::Archive, "资料.ZIP", "资料 (1).ZIP"),
    ] {
        let make = || Operation::Create {
            parent: 0,
            kind,
            name: raw.to_owned(),
        };
        run(&mut v, make()).unwrap();
        let before = v.index.revision;
        let response = v
            .execute(Request {
                version: None,
                revision: Some(before),
                auto: false,
                operation: make(),
            })
            .unwrap();
        let Answer::Update {
            state: None,
            conflicts,
            ..
        } = response
        else {
            panic!("missing confirmation")
        };
        assert_eq!(conflicts[0].to, numbered);
        assert_eq!(v.index.revision, before);
        run(&mut v, make()).unwrap();
        assert!(v
            .index
            .children(0)
            .any(|it| it.name == numbered && it.kind == kind));
    }
}
