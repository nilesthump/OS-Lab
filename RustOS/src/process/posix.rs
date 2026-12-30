//! RV64 file calls with Linux argument order. The native ABI still uses -1
//! for errors. 56 also accepts the old pointer + length + mode form.
use super::*;
const CWD: usize = (-100isize) as usize;
const CLOEXEC: usize = 0x80000;
const LIMIT_FD: usize = 64;

fn stat_bytes(s: fs::Stat) -> [u8; 128] {
    let mut b = [0; 128];
    for (off, v) in [
        (0, 1),
        (8, s.ino),
        (48, s.size),
        (64, s.size.div_ceil(512)),
        (72, s.mtime),
        (88, s.mtime),
        (104, s.mtime),
    ] {
        b[off..off + 8].copy_from_slice(&v.to_le_bytes());
    }
    for (off, v) in [
        (16, s.mode),
        (20, s.nlink),
        (24, s.uid),
        (28, s.gid),
        (56, 4096),
    ] {
        b[off..off + 4].copy_from_slice(&(v as u32).to_le_bytes());
    }
    b
}

impl Task {
    fn cstr(&self, addr: usize) -> Result<String> {
        let mut path = Vec::new();
        while path.len() < 4096 {
            let start = addr.checked_add(path.len()).ok_or("bad address")?;
            let n = (4096 - start % 4096).min(4096 - path.len()).min(128);
            let buf = self.space().read(start, n)?;
            if let Some(end) = buf.iter().position(|&b| b == 0) {
                path.extend_from_slice(&buf[..end]);
                if path.is_empty() {
                    return Err("empty path".into());
                }
                return String::from_utf8(path).map_err(|_| "invalid UTF-8".into());
            }
            path.extend_from_slice(&buf);
        }
        Err("path too long".into())
    }
    fn file(&self, fd: usize) -> Result<spin::MutexGuard<'_, fs::OpenFile>> {
        match self.files.get(&fd) {
            Some(Handle::File(file)) => Ok(file.lock()),
            _ => Err("bad file descriptor".into()),
        }
    }
    fn at(&self, dir: usize, ptr: usize) -> Result<String> {
        let path = self.cstr(ptr)?;
        if path.starts_with('/') {
            return Ok(path);
        }
        let base = if dir == CWD || dir == CWD as u32 as usize {
            self.cwd.clone()
        } else {
            let file = self.file(dir)?;
            if file.stat()?.mode & 0o170000 != 0o040000 {
                return Err("not a directory".into());
            }
            file.path()?
        };
        Ok(full(&base, &path))
    }
    fn open_file(&mut self, path: &str, flags: usize, mode: usize) -> Result<usize> {
        if self.files.len() >= LIMIT_FD {
            return Err("too many descriptors".into());
        }
        let h = fs::open(path, flags, mode)?;
        let fd = self.descriptor(Handle::File(Arc::new(Mutex::new(h))));
        if flags & CLOEXEC != 0 {
            self.cloexec.insert(fd);
        }
        Ok(fd)
    }
    pub(super) fn filecall(&mut self, op: usize, [a, b, c, d, e, _]: [usize; 6]) -> Result<usize> {
        match op {
            17 => {
                let mut name = self.cwd.clone().into_bytes();
                name.push(0);
                if b < name.len() {
                    return Err("buffer too small".into());
                }
                self.space().write(a, &name)?;
                return Ok(name.len());
            }
            23 | 24 => {
                let h = self.files.get(&a).ok_or("bad fd")?.clone();
                if op == 23 {
                    if self.files.len() >= LIMIT_FD {
                        return Err("too many descriptors".into());
                    }
                    return Ok(self.descriptor(h));
                }
                if a == b || b >= LIMIT_FD || c & !CLOEXEC != 0 {
                    return Err("invalid dup3".into());
                }
                self.files.insert(b, h);
                if c == CLOEXEC {
                    self.cloexec.insert(b);
                } else {
                    self.cloexec.remove(&b);
                }
                return Ok(b);
            }
            25 => {
                if !self.files.contains_key(&a) {
                    return Err("bad fd".into());
                }
                match b {
                    1 => return Ok(self.cloexec.contains(&a) as usize),
                    2 if c == 1 => {
                        self.cloexec.insert(a);
                    }
                    2 if c == 0 => {
                        self.cloexec.remove(&a);
                    }
                    _ => return Err("unsupported fcntl".into()),
                }
            }
            34 => fs::mkdir(&self.at(a, b)?, c)?,
            35 if c == 0 || c == 512 => fs::unlink(&self.at(a, b)?, c != 0)?,
            36 => fs::symlink(&self.cstr(a)?, &self.at(b, c)?)?,
            37 if e == 0 => fs::link(&self.at(a, b)?, &self.at(c, d)?)?,
            38 => fs::rename(&self.at(a, b)?, &self.at(c, d)?)?,
            46 => self.file(a)?.truncate(b)?,
            48 => fs::access(&self.at(a, b)?, c)?,
            49 | 50 => {
                let path = if op == 49 {
                    self.at(CWD, a)?
                } else {
                    self.file(a)?.path()?
                };
                let dir = fs::open(&path, 0x10000, 0)?;
                fs::access(&path, 1)?;
                self.cwd = dir.path()?;
            }
            56 if (0x4000_0000..0x8000_0000).contains(&a) => {
                let path = full(&self.cwd, &self.text(a, b)?);
                let flags = match c {
                    0 => 0,
                    1 => 1 | 64 | 512,
                    2 => 1 | 64 | 1024,
                    _ => return Err("invalid open mode".into()),
                };
                return self.open_file(&path, flags, 0o666);
            }
            56 => return self.open_file(&self.at(a, b)?, c, d),
            57 => {
                self.files.remove(&a).ok_or("bad fd")?;
                self.cloexec.remove(&a);
            }
            61 | 67 => {
                if c > 65536 || !self.space().writable(b, c) {
                    return Err("bad buffer".into());
                }
                let data = if op == 61 {
                    self.file(a)?.getdents(c)?
                } else {
                    self.file(a)?.pread(c, d)?
                };
                self.space().write(b, &data)?;
                return Ok(data.len());
            }
            62 => return self.file(a)?.seek(b as isize, c),
            68 => return self.file(a)?.pwrite(&self.space().read(b, c)?, d),
            78 => {
                let path = fs::readlink(&self.at(a, b)?)?;
                let n = d.min(path.len());
                self.space().write(c, &path.as_bytes()[..n])?;
                return Ok(n);
            }
            79 if d == 0 || d == 256 => {
                let s = fs::stat(&self.at(a, b)?, d == 0)?;
                self.space().write(c, &stat_bytes(s))?;
            }
            80 => self.space().write(b, &stat_bytes(self.file(a)?.stat()?))?,
            81 => fs::sync()?,
            82 | 83 => {
                let _meta = self.file(a)?.stat()?;
                fs::sync()?;
            }
            _ => return Err("unsupported file call".into()),
        }
        Ok(0)
    }
}
