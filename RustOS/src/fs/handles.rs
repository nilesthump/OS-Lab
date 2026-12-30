//! An OpenFile is one open file description. dup/fork share it via Arc in
//! the process table. Opening a pathname again gives an independent cursor.
use super::*;

const ACCMODE: usize = 3;
const WRONLY: usize = 1;
const CREAT: usize = 0x40;
const EXCL: usize = 0x80;
const TRUNC: usize = 0x200;
const APPEND: usize = 0x400;
const DIRECTORY: usize = 0x10000;
const NOFOLLOW: usize = 0x20000;
// NOCTTY, NONBLOCK, DSYNC, LARGEFILE, CLOEXEC and SYNC are valid too.
// Local regular FS operations are synchronous, and exec handles CLOEXEC.
const ACCEPTED: usize = ACCMODE
    | CREAT
    | EXCL
    | TRUNC
    | APPEND
    | DIRECTORY
    | NOFOLLOW
    | 0x100
    | 0x800
    | 0x1000
    | 0x8000
    | 0x80000
    | 0x100000;
const BADFD: &str = "bad file descriptor";
const ISDIR: &str = "is a directory";
const BAD_SEEK: &str = "invalid seek";

#[derive(Debug)]
pub struct OpenFile {
    id: Id,
    mount: usize,
    offset: usize,
    flags: usize,
}

#[derive(Debug)]
pub struct Stat {
    pub ino: usize,
    pub mode: usize,
    pub nlink: usize,
    pub uid: usize,
    pub gid: usize,
    pub size: usize,
    pub mtime: usize,
}

impl Node {
    fn file_mode(&self) -> usize {
        let tag = match self.kind {
            Kind::Dir(..) => 0o040000,
            Kind::Symlink(_) => 0o120000,
            Kind::Null | Kind::Zero | Kind::Full => 0o020000,
            Kind::File(_) | Kind::Virtual(_) => 0o100000,
        };
        tag | self.mode as usize
    }
}

impl Fs {
    pub(super) fn held(&self) -> usize {
        self.unlinked.values().map(Node::len).sum()
    }

    pub(super) fn used(&self) -> usize {
        self.disk.used + self.held()
    }

    fn live(&self, id: Id) -> Result<&Node> {
        self.tree
            .nodes
            .get(&id)
            .or_else(|| self.unlinked.get(&id))
            .ok_or_else(|| BADFD.into())
    }

    fn metadata(&self, id: Id) -> Result<Stat> {
        let n = self.live(id)?;
        Ok(Stat {
            ino: id as usize,
            mode: n.file_mode(),
            nlink: if self.unlinked.contains_key(&id) {
                0
            } else {
                self.tree.links(id)
            },
            uid: n.uid as usize,
            gid: n.gid as usize,
            size: n.len(),
            mtime: n.mtime as usize,
        })
    }

    // Files that have lost their last name still count against free space.
    // Do the bounds checks first so a failed resize never alters their data.
    fn resize(&mut self, id: Id, length: usize, block: Option<(usize, &[u8])>) -> Result<()> {
        let old = self.live(id)?;
        if !matches!(old.kind, Kind::File(_)) {
            return Err("not a regular file".into());
        }
        if length > self.disk.capacity() - (self.used() - old.len()) {
            return Err(FULL.into());
        }
        let apply = |n: &mut Node| {
            let Kind::File(data) = &mut n.kind else {
                unreachable!()
            };
            // Allocate exactly the result size. Cloning the old Vec first
            // could keep a full partition's capacity after a tiny truncate.
            let mut bytes = Vec::with_capacity(length);
            bytes.extend_from_slice(&data[..data.len().min(length)]);
            bytes.resize(length, 0);
            if let Some((start, src)) = block {
                bytes[start..start + src.len()].copy_from_slice(src);
            }
            *data = Arc::new(bytes);
            n.mtime = arch::epoch();
            Ok(())
        };
        if let Some(n) = self.unlinked.get_mut(&id) {
            apply(n)
        } else {
            self.change(|tree| apply(tree.edit(id)?))
        }
    }
}

pub fn open(path: &str, flags: usize, mode: usize) -> Result<OpenFile> {
    let access = flags & ACCMODE;
    if access == ACCMODE
        || flags & !ACCEPTED != 0
        || (flags & TRUNC != 0 && access == 0)
        || flags & (CREAT | DIRECTORY) == CREAT | DIRECTORY
    {
        return Err("invalid open flags".into());
    }
    let exclusive = flags & (CREAT | EXCL) == CREAT | EXCL;
    with(|fs| {
        let id = match fs.tree.resolve(path, !exclusive && flags & NOFOLLOW == 0)? {
            Resolution::Found(_) if exclusive => return Err(EXISTS.into()),
            Resolution::Found(id) => {
                let n = fs.tree.node(id)?;
                if matches!(n.kind, Kind::Symlink(_)) {
                    return Err("too many symbolic links".into());
                }
                if flags & DIRECTORY != 0 {
                    n.dir()?;
                }
                if matches!(n.kind, Kind::Dir(..)) && (access != 0 || flags & CREAT != 0) {
                    return Err(ISDIR.into());
                }
                if access != 0 && matches!(n.kind, Kind::Virtual(_)) {
                    return Err(READ_ONLY.into());
                }
                n.access([4, 2, 6][access])?;
                if flags & TRUNC != 0 && matches!(n.kind, Kind::File(_)) {
                    fs.resize(id, 0, None)?;
                }
                id
            }
            Resolution::Absent(parent, name) if flags & CREAT != 0 => fs.change(|t| {
                t.create(
                    parent,
                    &name,
                    Kind::File(Arc::new(Vec::new())),
                    mode as u16 & 0o777 & !t.mask,
                )
            })?,
            Resolution::Absent(..) => return Err(MISSING.into()),
        };
        *fs.opens.entry(id).or_default() += 1;
        Ok(OpenFile {
            id,
            mount: fs.mount,
            offset: 0,
            flags,
        })
    })
}

impl Drop for OpenFile {
    fn drop(&mut self) {
        let _ = self.on_fs(|fs| {
            let count = fs.opens.get_mut(&self.id).ok_or(BADFD)?;
            *count -= 1;
            if *count == 0 {
                fs.opens.remove(&self.id);
                fs.unlinked.remove(&self.id);
            }
            Ok(())
        });
    }
}

impl OpenFile {
    fn on_fs<T>(&self, f: impl FnOnce(&mut Fs) -> Result<T>) -> Result<T> {
        with(|fs| {
            if fs.mount == self.mount {
                f(fs)
            } else {
                Err(BADFD.into())
            }
        })
    }

    pub fn stat(&self) -> Result<Stat> {
        self.on_fs(|fs| fs.metadata(self.id))
    }

    pub fn path(&self) -> Result<String> {
        self.on_fs(|fs| {
            fs.tree.node(self.id)?.dir()?;
            fs.tree.path(self.id)
        })
    }

    pub fn seek(&mut self, offset: isize, whence: usize) -> Result<usize> {
        self.offset = self.on_fs(|fs| {
            let n = fs.live(self.id)?;
            if matches!(n.kind, Kind::Null | Kind::Zero | Kind::Full) {
                return Err("illegal seek".into());
            }
            let base = match whence {
                0 => 0,
                1 => self.offset,
                2 => n.len(),
                _ => return Err(BAD_SEEK.into()),
            };
            base.checked_add_signed(offset)
                .filter(|&n| n <= isize::MAX as usize)
                .ok_or_else(|| BAD_SEEK.into())
        })?;
        Ok(self.offset)
    }

    pub fn read(&mut self, n: usize) -> Result<Vec<u8>> {
        let bytes = self.pread(n, self.offset)?;
        self.offset += bytes.len();
        Ok(bytes)
    }

    pub fn pread(&self, n: usize, offset: usize) -> Result<Vec<u8>> {
        if self.flags & ACCMODE == WRONLY {
            return Err(BADFD.into());
        }
        if offset > isize::MAX as usize {
            return Err(BAD_SEEK.into());
        }
        let read_bytes = |buf: &[u8]| {
            let start = offset.min(buf.len());
            Ok(buf[start..start + n.min(buf.len() - start)].to_vec())
        };
        self.on_fs(|fs| match &fs.live(self.id)?.kind {
            Kind::File(data) => read_bytes(data),
            Kind::Virtual(f) => read_bytes(&f()),
            Kind::Dir(..) => Err(ISDIR.into()),
            Kind::Null => Ok(Vec::new()),
            Kind::Zero | Kind::Full => Ok(vec![0; n.min(disk::MAX_PAYLOAD)]),
            Kind::Symlink(_) => Err(BADFD.into()),
        })
    }

    pub fn truncate(&self, len: usize) -> Result<()> {
        if self.flags & ACCMODE == 0 {
            return Err(BADFD.into());
        }
        self.on_fs(|fs| fs.resize(self.id, len, None))
    }

    pub fn write(&mut self, data: &[u8]) -> Result<usize> {
        self.offset = self.write_at(data, self.offset, self.flags & APPEND != 0)?;
        Ok(data.len())
    }

    pub fn pwrite(&self, data: &[u8], offset: usize) -> Result<usize> {
        if offset > isize::MAX as usize {
            return Err(BAD_SEEK.into());
        }
        self.write_at(data, offset, false)?;
        Ok(data.len())
    }

    fn write_at(&self, data: &[u8], offset: usize, append: bool) -> Result<usize> {
        if self.flags & ACCMODE == 0 {
            return Err(BADFD.into());
        }
        self.on_fs(|fs| {
            let file = fs.live(self.id)?;
            if data.is_empty() {
                return Ok(offset);
            }
            match file.kind {
                Kind::File(_) => {
                    // EOF selection and data publication share a single lock.
                    let old = file.len();
                    let start = if append { old } else { offset };
                    let end = start.checked_add(data.len()).ok_or(FULL)?;
                    fs.resize(self.id, old.max(end), Some((start, data)))?;
                    Ok(end)
                }
                Kind::Null | Kind::Zero => Ok(offset),
                Kind::Full => Err(FULL.into()),
                _ => Err(BADFD.into()),
            }
        })
    }

    /// RV64 linux_dirent64 records. A cookie is the next sorted entry index.
    pub fn getdents(&mut self, max: usize) -> Result<Vec<u8>> {
        let (result, cursor) = self.on_fs(|fs| {
            let node = fs.live(self.id)?;
            let children = node.dir()?;
            let mut out = Vec::new();
            let mut cursor = self.offset;
            if fs.unlinked.contains_key(&self.id) {
                return Ok((out, cursor));
            }
            let entries = [(".", self.id), ("..", node.parent()?)]
                .into_iter()
                .chain(children.iter().map(|(name, &id)| (name.as_str(), id)));
            for (name, id) in entries.skip(self.offset) {
                let len = (20 + name.len()).next_multiple_of(8);
                if len > max - out.len() {
                    if out.is_empty() {
                        return Err("invalid directory buffer size".into());
                    }
                    break;
                }
                cursor += 1;
                let next = out.len() + len;
                out.extend_from_slice(&(id as u64).to_le_bytes());
                out.extend_from_slice(&(cursor as i64).to_le_bytes());
                out.extend_from_slice(&(len as u16).to_le_bytes());
                out.push((fs.tree.node(id)?.file_mode() >> 12) as u8);
                out.extend_from_slice(name.as_bytes());
                out.resize(next, 0);
            }
            Ok((out, cursor))
        })?;
        self.offset = cursor;
        Ok(result)
    }
}

pub fn stat(path: &str, follow: bool) -> Result<Stat> {
    with(|fs| fs.metadata(fs.tree.lookup(path, follow)?))
}

pub fn access(path: &str, mode: usize) -> Result<()> {
    if mode > 7 {
        return Err("invalid access mode".into());
    }
    with(|fs| {
        let id = fs.tree.lookup(path, true)?;
        let n = fs.tree.node(id)?;
        if mode & 1 != 0 && n.dir().is_err() && n.mode & 0o111 == 0 {
            return Err(DENIED.into());
        }
        if mode & 2 != 0
            && (matches!(id, DEV | PROC)
                || (id >= VIRTUAL && !matches!(n.kind, Kind::Null | Kind::Zero | Kind::Full)))
        {
            return Err(READ_ONLY.into());
        }
        n.access(mode as u16)
    })
}

pub fn readlink(path: &str) -> Result<String> {
    with(
        |fs| match &fs.tree.node(fs.tree.lookup(path, false)?)?.kind {
            Kind::Symlink(target) => Ok(target.clone()),
            _ => Err("not a symbolic link".into()),
        },
    )
}

pub fn mkdir(path: &str, mode: usize) -> Result<()> {
    with(|fs| {
        fs.change(|tree| {
            let (parent, name) = tree.split(path)?;
            tree.create(
                parent,
                name,
                Kind::Dir(parent, Entries::new()),
                mode as u16 & 0o1777 & !tree.mask,
            )?;
            Ok(())
        })
    })
}

pub fn symlink(target: &str, path: &str) -> Result<()> {
    check_path(target)?;
    with(|fs| {
        fs.change(|tree| {
            let (parent, name) = tree.split(path)?;
            if path.ends_with('/') {
                return Err(NOT_DIR.into());
            }
            tree.create(parent, name, Kind::Symlink(target.into()), 0o777)?;
            Ok(())
        })
    })
}

pub fn link(source: &str, path: &str) -> Result<()> {
    with(|fs| {
        fs.change(|tree| {
            let id = tree.lookup(source, false)?;
            let (parent, name) = tree.split(path)?;
            if path.ends_with('/') {
                return Err(NOT_DIR.into());
            }
            tree.hard_link(id, parent, name)
        })
    })
}

pub fn unlink(path: &str, dir: bool) -> Result<()> {
    with(|fs| {
        fs.change(|tree| {
            let (parent, name) = tree.split(path)?;
            let id = *tree.node(parent)?.dir()?.get(name).ok_or(MISSING)?;
            if tree.node(id)?.dir().is_ok() {
                if !dir {
                    return Err(ISDIR.into());
                }
            } else if dir || path.ends_with('/') {
                return Err(NOT_DIR.into());
            }
            tree.unlink(parent, name)
        })
    })
}

pub fn rename(source: &str, dest: &str) -> Result<()> {
    with(|fs| fs.change(|tree| tree.rename_entry(source, dest)))
}

impl Tree {
    pub(super) fn hard_link(&mut self, id: Id, parent: Id, name: &str) -> Result<()> {
        let node = self.node(id)?;
        if !matches!(node.kind, Kind::File(_)) {
            return Err("not a regular file".into());
        }
        if identity::uid() != node.uid {
            node.access(6)?;
        }
        self.attach(parent, name, id)
    }

    pub(super) fn rename_entry(&mut self, source: &str, dest: &str) -> Result<()> {
        let (from, old) = self.split(source)?;
        let (to, new) = self.split(dest)?;
        let id = *self.node(from)?.dir()?.get(old).ok_or(MISSING)?;
        let is_dir = self.node(id)?.dir().is_ok();
        if !is_dir && (source.ends_with('/') || dest.ends_with('/')) {
            return Err(NOT_DIR.into());
        }
        if is_dir && self.descendant(to, id) {
            return Err(INVALID.into());
        }
        if let Some(&replaced) = self.node(to)?.dir()?.get(new) {
            if replaced == id {
                return Ok(());
            }
            if self.node(replaced)?.dir().is_ok() != is_dir {
                return Err(if is_dir { NOT_DIR } else { ISDIR }.into());
            }
            self.unlink(to, new)?;
        }
        self.detach(from, old)?;
        self.attach(to, new, id)?;
        if let Kind::Dir(parent, _) = &mut self.edit(id)?.kind {
            *parent = to;
        }
        Ok(())
    }
}
