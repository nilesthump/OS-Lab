//! The VFS owns one namespace with inode numbers. Hard links share an inode.
//! A mutation copies metadata, shares unchanged data and publishes a new tree
//! only after the block layer has accepted the entire transaction.
mod commands;
mod disk;
mod handles;
use core::sync::atomic::{AtomicUsize, Ordering};
pub use handles::*;

use crate::{arch, identity};
use alloc::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    format,
    string::{String, ToString},
    sync::Arc,
    vec,
    vec::Vec,
};
use spin::Mutex;

pub use commands::{COMMANDS, HELP};

type Id = u32;
type Result<T> = core::result::Result<T, String>;
type Entries = BTreeMap<String, Id>;

const ROOT: Id = 1;
const DEV: Id = 2;
const PROC: Id = 3;
const ETC: Id = 4;
const BIN: Id = 9;
const VIRTUAL: Id = 1 << 31;
const MAX_NODES: usize = 4096;
const MAX_LINKS: usize = 8192;
const MAX_DEPTH: usize = 96;
const MAX_PATH: usize = 4096;
const MAX_NAME: usize = 255;
const DENIED: &str = "permission denied";
const READ_ONLY: &str = "read-only filesystem";
const NOT_DIR: &str = "not a directory";
const EXISTS: &str = "file exists";
const MISSING: &str = "no such file or directory";
const FULL: &str = "no space left on device";
const BUSY: &str = "directory is in use";
const INVALID: &str = "invalid path";

#[derive(Clone)]
enum Kind {
    File(Arc<Vec<u8>>),
    Dir(Id, Entries),
    Symlink(String),
    Virtual(fn() -> Vec<u8>),
    Null,
    Zero,
    Full,
}

#[derive(Clone)]
struct Node {
    kind: Kind,
    mode: u16,
    uid: u32,
    gid: u32,
    mtime: u64,
}

impl Node {
    fn new(kind: Kind, mode: u16, uid: u32, gid: u32) -> Self {
        Self {
            kind,
            mode,
            uid,
            gid,
            mtime: arch::epoch(),
        }
    }

    fn access(&self, needed: u16) -> Result<()> {
        let uid = identity::uid();
        let shift = if self.uid == uid {
            6
        } else if self.gid == identity::gid() {
            3
        } else {
            0
        };
        if uid == 0 || (self.mode >> shift) & needed == needed {
            Ok(())
        } else {
            Err(DENIED.into())
        }
    }

    fn dir(&self) -> Result<&Entries> {
        match &self.kind {
            Kind::Dir(_, entries) => Ok(entries),
            _ => Err(NOT_DIR.into()),
        }
    }

    fn dir_mut(&mut self) -> Result<&mut Entries> {
        match &mut self.kind {
            Kind::Dir(_, entries) => Ok(entries),
            _ => Err(NOT_DIR.into()),
        }
    }

    fn parent(&self) -> Result<Id> {
        match &self.kind {
            Kind::Dir(parent, _) => Ok(*parent),
            _ => Err(NOT_DIR.into()),
        }
    }

    fn len(&self) -> usize {
        match &self.kind {
            Kind::Dir(_, entries) => entries.len(),
            Kind::File(data) => data.len(),
            Kind::Symlink(target) => target.len(),
            Kind::Virtual(read) => read().len(),
            _ => 0,
        }
    }

    fn read(&self) -> Result<Vec<u8>> {
        self.access(4)?;
        match &self.kind {
            Kind::File(data) => Ok(data.as_ref().clone()),
            Kind::Null => Ok(Vec::new()),
            Kind::Zero | Kind::Full => Ok(vec![0; 4096]),
            Kind::Virtual(read) => Ok(read()),
            Kind::Symlink(_) => Err("unresolved link".into()),
            Kind::Dir(..) => Err("is a directory".into()),
        }
    }
}

enum Resolution {
    Found(Id),
    Absent(Id, String),
}

#[derive(Clone)]
struct Tree {
    nodes: BTreeMap<Id, Node>,
    next: Id,
    cwd: Id,
    prev: Id,
    mask: u16,
}

fn valid_name(name: &str) -> bool {
    !matches!(name, "" | "." | "..")
        && name.len() <= MAX_NAME
        && !name.contains('/')
        && !name.chars().any(char::is_control)
}

fn check_path(path: &str) -> Result<()> {
    if path.is_empty() || path.len() > MAX_PATH || path.chars().any(char::is_control) {
        Err(INVALID.into())
    } else {
        Ok(())
    }
}

fn basename(path: &str) -> &str {
    path.trim_end_matches('/').rsplit('/').next().unwrap_or("")
}

fn join(base: &str, child: &str) -> String {
    format!("{}/{}", base.trim_end_matches('/'), child)
}

impl Tree {
    fn fresh() -> Self {
        let mut tree = Self {
            nodes: BTreeMap::new(),
            next: ROOT + 1,
            cwd: ROOT,
            prev: ROOT,
            mask: 0o022,
        };
        tree.nodes.insert(
            ROOT,
            Node::new(Kind::Dir(ROOT, Entries::new()), 0o755, 0, 0),
        );
        // The reserved roots keep their inode numbers on every mount.
        for (id, parent, name, mode, uid) in [
            (DEV, ROOT, "dev", 0o755, 0),
            (PROC, ROOT, "proc", 0o555, 0),
            (ETC, ROOT, "etc", 0o755, 0),
            (5, ROOT, "home", 0o755, 0),
            (6, 5, "student", 0o750, 1000),
            (7, ROOT, "root", 0o700, 0),
            (8, ROOT, "tmp", 0o1777, 0),
            (BIN, ROOT, "bin", 0o755, 0),
            (10, ROOT, "usr", 0o755, 0),
            (11, 10, "bin", 0o755, 0),
            (12, ROOT, "var", 0o755, 0),
            (13, 12, "log", 0o755, 0),
            (14, ROOT, "mnt", 0o755, 0),
        ] {
            tree.nodes.insert(
                id,
                Node::new(Kind::Dir(parent, Entries::new()), mode, uid, uid),
            );
            tree.nodes
                .get_mut(&parent)
                .unwrap()
                .dir_mut()
                .unwrap()
                .insert(name.into(), id);
            tree.next = id + 1;
        }
        for (parent, name, data, uid) in [
            (
                ETC,
                "motd",
                "Welcome to RustOS. Type help to see commands.\n",
                0,
            ),
            (
                6,
                "README.txt",
                "Try pwd, ls -la and cat /etc/motd.\n",
                1000,
            ),
        ] {
            let id = tree.next;
            tree.next += 1;
            tree.nodes.insert(
                id,
                Node::new(
                    Kind::File(Arc::new(data.as_bytes().to_vec())),
                    0o644,
                    uid,
                    uid,
                ),
            );
            tree.nodes
                .get_mut(&parent)
                .unwrap()
                .dir_mut()
                .unwrap()
                .insert(name.into(), id);
        }
        tree
    }

    fn node(&self, id: Id) -> Result<&Node> {
        self.nodes.get(&id).ok_or_else(|| MISSING.into())
    }

    fn edit(&mut self, id: Id) -> Result<&mut Node> {
        if id >= VIRTUAL || matches!(id, DEV | PROC) {
            return Err(READ_ONLY.into());
        }
        self.nodes.get_mut(&id).ok_or_else(|| MISSING.into())
    }

    fn virtual_file(&mut self, parent: Id, name: &str, kind: Kind, mode: u16) -> Result<()> {
        if !valid_name(name) {
            return Err(INVALID.into());
        }
        let id = self
            .nodes
            .keys()
            .next_back()
            .copied()
            .unwrap_or(0)
            .max(VIRTUAL)
            + 1;
        let entries = self.nodes.get_mut(&parent).ok_or(MISSING)?.dir_mut()?;
        if entries.contains_key(name) {
            return Err(EXISTS.into());
        }
        entries.insert(name.into(), id);
        self.nodes.insert(id, Node::new(kind, mode, 0, 0));
        Ok(())
    }

    fn device_files(&mut self) {
        // Old images predate the shared library directory. A missing /lib
        // is a virtual mount, so even the first boot never migrates a disk.
        if !self.nodes[&ROOT].dir().unwrap().contains_key("lib") {
            self.virtual_file(ROOT, "lib", Kind::Dir(ROOT, Entries::new()), 0o555)
                .unwrap();
        }
        for (name, kind) in [
            ("null", Kind::Null),
            ("zero", Kind::Zero),
            ("full", Kind::Full),
        ] {
            self.virtual_file(DEV, name, kind, 0o666).unwrap();
        }
    }

    // Each component is checked before walking through it, including "..".
    // Relative symlinks are interpreted at their containing directory.
    fn lookup(&self, path: &str, follow: bool) -> Result<Id> {
        match self.resolve(path, follow)? {
            Resolution::Found(id) => Ok(id),
            Resolution::Absent(_, _) => Err(format!("{path}: {MISSING}")),
        }
    }

    // Retain the resolved parent of a missing final component. In particular,
    // O_CREAT through a dangling link must create the link's target.
    fn resolve(&self, path: &str, follow: bool) -> Result<Resolution> {
        check_path(path)?;
        let mut queue: VecDeque<String> = path
            .split('/')
            .filter(|s| !s.is_empty())
            .map(String::from)
            .collect();
        let mut here = if path.starts_with('/') {
            ROOT
        } else {
            self.cwd
        };
        let mut links = 0;
        let mut want_dir = path.ends_with('/');
        while let Some(name) = queue.pop_front() {
            let dir = self.node(here)?;
            let entries = dir.dir()?;
            dir.access(1)?;
            match name.as_str() {
                "." => continue,
                ".." => {
                    here = dir.parent()?;
                    continue;
                }
                _ => {}
            }
            let Some(&child) = entries.get(&name) else {
                if queue.is_empty() && !want_dir && valid_name(&name) {
                    return Ok(Resolution::Absent(here, name));
                }
                return Err(format!("{path}: {MISSING}"));
            };
            if follow || !queue.is_empty() || want_dir {
                if let Kind::Symlink(target) = &self.node(child)?.kind {
                    links += 1;
                    if links > 32 {
                        return Err("too many symbolic links".into());
                    }
                    if target.starts_with('/') {
                        here = ROOT;
                    }
                    want_dir |= queue.is_empty() && target.ends_with('/');
                    for component in target.rsplit('/').filter(|s| !s.is_empty()) {
                        queue.push_front(component.into());
                    }
                    continue;
                }
            }
            here = child;
        }
        if want_dir {
            self.node(here)?.dir()?;
        }
        Ok(Resolution::Found(here))
    }

    fn split<'a>(&self, path: &'a str) -> Result<(Id, &'a str)> {
        check_path(path)?;
        let (base, name) = match path.trim_end_matches('/').rsplit_once('/') {
            Some(("", name)) => (ROOT, name),
            Some((dir, name)) => (self.lookup(dir, true)?, name),
            None => (self.cwd, path.trim_end_matches('/')),
        };
        if !valid_name(name) {
            return Err(INVALID.into());
        }
        self.node(base)?.dir()?;
        self.node(base)?.access(1)?;
        Ok((base, name))
    }

    fn path(&self, mut id: Id) -> Result<String> {
        let mut names = Vec::new();
        while id != ROOT {
            let parent = self.node(id)?.parent()?;
            let name = self
                .node(parent)?
                .dir()?
                .iter()
                .find(|(_, child)| **child == id)
                .ok_or(MISSING)?
                .0;
            names.push(name.as_str());
            id = parent;
        }
        names.reverse();
        Ok(format!("/{}", names.join("/")))
    }

    fn canonical(&self, path: &str) -> Result<String> {
        let id = self.lookup(path, true)?;
        if self.node(id)?.dir().is_ok() {
            return self.path(id);
        }
        // A hard-linked inode can have more than one pathname. Preserve
        // the final name that was used to reach it.
        let mut target = String::from(path);
        for _ in 0..=32 {
            let (parent, name) = self.split(&target)?;
            let base = self.path(parent)?;
            let child = self.node(parent)?.dir()?[name];
            let Kind::Symlink(link) = &self.node(child)?.kind else {
                return Ok(join(&base, name));
            };
            target = if link.starts_with('/') {
                link.clone()
            } else {
                join(&base, link)
            };
        }
        Err("too many symbolic links".into())
    }

    fn descendant(&self, mut id: Id, ancestor: Id) -> bool {
        loop {
            if id == ancestor {
                return true;
            }
            if id == ROOT {
                return false;
            }
            let Ok(parent) = self.node(id).and_then(Node::parent) else {
                return false;
            };
            id = parent;
        }
    }

    fn attach(&mut self, parent: Id, name: &str, id: Id) -> Result<()> {
        if !valid_name(name) {
            return Err(INVALID.into());
        }
        let p = self.edit(parent)?;
        p.access(3)?;
        if p.dir()?.contains_key(name) {
            return Err(EXISTS.into());
        }
        p.dir_mut()?.insert(name.into(), id);
        p.mtime = arch::epoch();
        Ok(())
    }

    fn create(&mut self, parent: Id, name: &str, kind: Kind, mode: u16) -> Result<Id> {
        if self.next >= VIRTUAL
            || (self.nodes.len() >= MAX_NODES && self.nodes.range(..VIRTUAL).count() >= MAX_NODES)
        {
            return Err(FULL.into());
        }
        let id = self.next;
        self.attach(parent, name, id)?;
        self.nodes
            .insert(id, Node::new(kind, mode, identity::uid(), identity::gid()));
        self.next += 1;
        Ok(id)
    }

    fn file_id(&mut self, path: &str) -> Result<Id> {
        match self.resolve(path, true)? {
            Resolution::Found(id) => Ok(id),
            Resolution::Absent(parent, name) => self.create(
                parent,
                &name,
                Kind::File(Arc::new(Vec::new())),
                0o666 & !self.mask,
            ),
        }
    }

    fn write(&mut self, path: &str, data: &[u8], append: bool) -> Result<()> {
        let id = self.file_id(path)?;
        self.node(id)?.access(2)?;
        match &self.node(id)?.kind {
            Kind::Full => return Err(FULL.into()),
            Kind::Null | Kind::Zero => return Ok(()),
            _ => (),
        }
        let node = self.edit(id)?;
        let Kind::File(bytes) = &mut node.kind else {
            return Err("is a directory".into());
        };
        let old = if append { bytes.len() } else { 0 };
        if data.len() > disk::MAX_PAYLOAD.saturating_sub(old) {
            return Err(FULL.into());
        }
        let mut content = Vec::with_capacity(old + data.len());
        if append {
            content.extend_from_slice(bytes);
        }
        content.extend_from_slice(data);
        *bytes = Arc::new(content);
        node.mtime = arch::epoch();
        Ok(())
    }

    fn names(&self, id: Id) -> Result<Vec<String>> {
        let node = self.node(id)?;
        node.access(5)?;
        Ok(node.dir()?.keys().cloned().collect())
    }

    fn links(&self, id: Id) -> usize {
        if let Ok(entries) = self.nodes[&id].dir() {
            // Self and parent entries, plus the ".." entry of each child.
            return 2 + entries
                .values()
                .filter(|child| self.nodes[*child].dir().is_ok())
                .count();
        }
        self.nodes
            .values()
            .filter_map(|n| n.dir().ok())
            .map(|dir| dir.values().filter(|&&child| child == id).count())
            .sum()
    }

    fn detach(&mut self, parent: Id, name: &str) -> Result<Id> {
        let dir = self.node(parent)?;
        dir.access(3)?;
        let id = *dir.dir()?.get(name).ok_or(MISSING)?;
        if id >= VIRTUAL || id <= ETC || id == BIN {
            return Err(READ_ONLY.into());
        }
        let uid = identity::uid();
        if dir.mode & 0o1000 != 0 && uid != 0 && uid != dir.uid && uid != self.node(id)?.uid {
            return Err(DENIED.into());
        }
        let dir = self.edit(parent)?;
        dir.dir_mut()?.remove(name);
        dir.mtime = arch::epoch();
        Ok(id)
    }

    fn unlink(&mut self, parent: Id, name: &str) -> Result<()> {
        let id = self.detach(parent, name)?;
        if let Kind::Dir(_, entries) = &self.node(id)?.kind {
            if id == self.cwd {
                return Err(BUSY.into());
            }
            if !entries.is_empty() {
                return Err("directory not empty".into());
            }
            if self.prev == id {
                self.prev = ROOT;
            }
            self.nodes.remove(&id);
        } else if self.links(id) == 0 {
            self.nodes.remove(&id);
        }
        Ok(())
    }
}

struct Fs {
    tree: Tree,
    disk: disk::Disk,
    mount: usize,
    // Number of independent open descriptions, not the number of dup'ed fds.
    opens: BTreeMap<Id, usize>,
    // Inodes with no name but at least one open description stay in RAM.
    // They count against capacity and are never serialized.
    unlinked: BTreeMap<Id, Node>,
}

impl Fs {
    fn change<T>(&mut self, op: impl FnOnce(&mut Tree) -> Result<T>) -> Result<T> {
        let mut next = self.tree.clone();
        let result = op(&mut next)?;
        next.validate()?;
        let removed: Vec<_> = self
            .opens
            .keys()
            .copied()
            .filter(|id| self.tree.nodes.contains_key(id) && !next.nodes.contains_key(id))
            .collect();
        let reserved = self.held()
            + removed
                .iter()
                .map(|id| {
                    let n = &self.tree.nodes[id];
                    if n.dir().is_ok() {
                        0
                    } else {
                        n.len()
                    }
                })
                .sum::<usize>();
        self.disk.commit(&next, reserved)?;
        for id in removed {
            let mut node = self.tree.nodes.remove(&id).unwrap();
            // A recursive removal may have emptied and removed the directory
            // together. Its original children no longer exist in this mount.
            if let Kind::Dir(_, children) = &mut node.kind {
                children.clear();
            }
            self.unlinked.insert(id, node);
        }
        self.tree = next;
        Ok(result)
    }
}

static FS: Mutex<Option<Fs>> = Mutex::new(None);

fn with<T>(f: impl FnOnce(&mut Fs) -> Result<T>) -> Result<T> {
    f(FS.lock().as_mut().ok_or("filesystem unavailable")?)
}

pub fn init() -> String {
    let (mut tree, disk, message) = disk::mount();
    tree.device_files();
    static NEXT_MOUNT: AtomicUsize = AtomicUsize::new(1);
    *FS.lock() = Some(Fs {
        tree,
        disk,
        mount: NEXT_MOUNT.fetch_add(1, Ordering::Relaxed),
        opens: BTreeMap::new(),
        unlinked: BTreeMap::new(),
    });
    message
}

/// Register a read-only pseudo-file at boot. Callbacks must not re-enter the VFS.
pub fn set_virtual(path: &str, read: fn() -> Vec<u8>) {
    let _ = with(|fs| {
        let (parent, name) = fs.tree.split(path)?;
        let mode = if parent == BIN || path.starts_with("/lib/") {
            0o555
        } else {
            0o444
        };
        fs.tree
            .virtual_file(parent, name, Kind::Virtual(read), mode)
    });
}

pub fn sync() -> Result<()> {
    with(|fs| fs.disk.verify(&fs.tree))
}

pub fn cwd() -> String {
    with(|fs| fs.tree.path(fs.tree.cwd)).unwrap_or_else(|_| "/".into())
}

pub fn read(path: &str) -> Result<Vec<u8>> {
    with(|fs| fs.tree.node(fs.tree.lookup(path, true)?)?.read())
}

pub fn write(path: &str, data: &[u8], append: bool) -> Result<()> {
    with(|fs| fs.change(|tree| tree.write(path, data, append)))
}

pub fn list(path: &str) -> Result<Vec<String>> {
    with(|fs| fs.tree.names(fs.tree.lookup(path, true)?))
}

pub fn stat_len(path: &str) -> Result<usize> {
    with(|fs| Ok(fs.tree.node(fs.tree.lookup(path, true)?)?.len()))
}

pub fn is_dir(path: &str) -> bool {
    with(|fs| Ok(fs.tree.node(fs.tree.lookup(path, true)?)?.dir().is_ok())).unwrap_or(false)
}

pub fn executable(path: &str) -> bool {
    with(|fs| {
        let node = fs.tree.node(fs.tree.lookup(path, true)?)?;
        Ok(matches!(node.kind, Kind::File(_) | Kind::Virtual(_))
            && node.mode & 0o111 != 0
            && node.access(1).is_ok())
    })
    .unwrap_or(false)
}

pub fn command(args: &[&str], input: &str) -> Option<Result<String>> {
    let name = *args.first()?;
    if !COMMANDS.contains(&name) {
        return None;
    }
    Some(with(|fs| commands::run(fs, args, input)))
}

// Archive walks must not resolve even an intermediate symlink. A single inode
// check on the basename would miss links in earlier components of the path.
impl Tree {
    fn unlinked_path(&self, path: &str) -> Result<Id> {
        check_path(path)?;
        let mut here = if path.starts_with('/') {
            ROOT
        } else {
            self.cwd
        };
        for component in path.split('/').filter(|s| !s.is_empty()) {
            let dir = self.node(here)?;
            dir.access(1)?;
            let entries = dir.dir()?;
            here = match component {
                "." => here,
                ".." => dir.parent()?,
                name => *entries.get(name).ok_or(MISSING)?,
            };
            if matches!(self.node(here)?.kind, Kind::Symlink(_)) {
                return Err("archive path includes a symbolic link".into());
            }
        }
        if path.ends_with('/') {
            self.node(here)?.dir()?;
        }
        Ok(here)
    }
}

pub fn member_info(path: &str) -> Result<(bool, u16, u64)> {
    with(|fs| {
        let node = fs.tree.node(fs.tree.unlinked_path(path)?)?;
        let directory = match node.kind {
            Kind::File(_) => false,
            Kind::Virtual(_) if node.mode & 0o111 != 0 => false,
            Kind::Dir(..) => true,
            _ => return Err("only files and directories may be archived".into()),
        };
        node.access(if directory { 5 } else { 4 })?;
        Ok((directory, node.mode & 0o777, node.mtime))
    })
}

/// Extract in a single transaction. Resolve each member starting at the
/// destination inode and never allow "..", absolute paths or symlink hops.
pub fn unpack(root: &str, entries: &[(&str, Option<&[u8]>, u16)]) -> Result<()> {
    with(|fs| {
        let mut available = fs.disk.capacity() - fs.used();
        fs.change(|tree| {
            let base = tree.unlinked_path(root)?;
            tree.node(base)?.dir()?;
            let mut directory_modes = BTreeMap::new();
            for &(path, data, mode) in entries {
                let path = if data.is_none() {
                    path.strip_suffix('/').unwrap_or(path)
                } else {
                    path
                };
                check_path(path)?;
                let mut parent = base;
                let mut names = path.split('/').peekable();
                while let Some(name) = names.next() {
                    if !valid_name(name) {
                        return Err(INVALID.into());
                    }
                    let final_entry = names.peek().is_none();
                    let dir = tree.node(parent)?;
                    dir.access(1)?;
                    let existing = dir.dir()?.get(name).copied();
                    if let (true, Some(bytes)) = (final_entry, data) {
                        if existing.is_some() {
                            return Err(format!("{path}: {EXISTS}"));
                        }
                        available = available.checked_sub(bytes.len()).ok_or(FULL)?;
                        tree.create(
                            parent,
                            name,
                            Kind::File(Arc::new(bytes.to_vec())),
                            mode & 0o777 & !tree.mask,
                        )?;
                        break;
                    }
                    parent = if let Some(id) = existing {
                        tree.node(id)?.dir()?;
                        id
                    } else {
                        // Defer directory attributes until all children exist,
                        // so a later entry can populate a read-only directory.
                        let id =
                            tree.create(parent, name, Kind::Dir(parent, Entries::new()), 0o700)?;
                        directory_modes.insert(id, 0o777 & !tree.mask);
                        id
                    };
                    if final_entry {
                        if let Some(final_mode) = directory_modes.get_mut(&parent) {
                            *final_mode = mode & 0o777 & !tree.mask;
                        }
                    }
                }
            }
            for (id, mode) in directory_modes {
                tree.edit(id)?.mode = mode;
            }
            Ok(())
        })
    })
}
