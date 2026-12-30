//! Two self-contained snapshots. For each commit the inactive slot receives
//! data first, then one 512-byte commit record. No write touches the active slot.
//! Integers are little endian. Nothing here depends on Rust memory layout.
use super::*;
use crate::devices::{block_count, flush, read_block, read_blocks, write_block};

const MAGIC: &[u8; 8] = b"RUSTFS01";
const SECTOR: usize = 512;
const MAX_SECTORS: usize = 32768;
const BATCH: usize = 64 * SECTOR;
pub(super) const MAX_PAYLOAD: usize = (MAX_SECTORS / 2 - 1) * SECTOR;
const BROKEN: &str = "invalid filesystem image";

type Sector = [u8; SECTOR];

pub(super) struct Disk {
    pub(super) sectors: usize,
    pub(super) used: usize,
    active: usize,
    generation: u64,
}

fn crc32(buf: &[u8]) -> u32 {
    let mut crc = !0u32;
    for &b in buf {
        crc ^= u32::from(b);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xedb8_8320 & 0u32.wrapping_sub(crc & 1));
        }
    }
    !crc
}

fn num(out: &mut Vec<u8>, n: u32) {
    out.extend_from_slice(&n.to_le_bytes());
}

fn bytes(out: &mut Vec<u8>, raw: &[u8]) {
    num(out, raw.len() as u32);
    out.extend_from_slice(raw);
}

struct Cursor<'a>(&'a [u8]);
impl<'a> Cursor<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        let (data, rest) = self.0.split_at_checked(n).ok_or(BROKEN)?;
        self.0 = rest;
        Ok(data)
    }
    fn num(&mut self) -> Result<u32> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn bytes(&mut self) -> Result<&'a [u8]> {
        let n = self.num()? as usize;
        self.take(n)
    }
    fn text(&mut self, max: usize) -> Result<String> {
        let raw = self.bytes()?;
        if raw.len() > max {
            return Err(BROKEN.into());
        }
        Ok(core::str::from_utf8(raw).map_err(|_| BROKEN)?.into())
    }
}

impl Tree {
    /// Reject cycles, multiple parents, dangling links and unreachable nodes
    /// before exposing data loaded from an untrusted device.
    pub(super) fn validate(&self) -> Result<()> {
        if self.next <= ROOT
            || self.next > VIRTUAL
            || self.nodes.range(..VIRTUAL).count() > MAX_NODES
        {
            return Err(BROKEN.into());
        }
        let root = self.node(ROOT)?;
        if root.parent()? != ROOT {
            return Err(BROKEN.into());
        }
        for (name, id) in [("dev", DEV), ("proc", PROC), ("etc", ETC), ("bin", BIN)] {
            if root.dir()?.get(name) != Some(&id) || self.node(id)?.parent()? != ROOT {
                return Err(BROKEN.into());
            }
        }
        let mut todo = vec![(ROOT, 0usize, 0usize)];
        let mut seen = BTreeSet::new();
        seen.insert(ROOT);
        let mut links = 0;
        while let Some((id, depth, len)) = todo.pop() {
            for (name, &child) in self.node(id)?.dir()? {
                // Kernel-provided files must not exhaust a previously valid
                // image's node/link quota when the built-in app set grows.
                links += usize::from(child < VIRTUAL);
                if links > MAX_LINKS {
                    return Err(FULL.into());
                }
                if !valid_name(name) || child == 0 || (child < VIRTUAL && child >= self.next) {
                    return Err(BROKEN.into());
                }
                if len + 1 + name.len() > MAX_PATH || depth >= MAX_DEPTH {
                    return Err("path too long".into());
                }
                let node = self.node(child)?;
                let first = seen.insert(child);
                if !first && !matches!(node.kind, Kind::File(_)) {
                    return Err(BROKEN.into());
                }
                if matches!(id, DEV | PROC) && child < VIRTUAL {
                    return Err(BROKEN.into());
                }
                if let Kind::Dir(parent, _) = node.kind {
                    if parent != id {
                        return Err(BROKEN.into());
                    }
                    todo.push((child, depth + 1, len + 1 + name.len()));
                }
            }
        }
        if seen.len() != self.nodes.len() {
            return Err(BROKEN.into());
        }
        Ok(())
    }

    fn encode(&self, cap: usize) -> Result<Vec<u8>> {
        // Exact allocation avoids repeated growth and large transient buffers
        // when loading an almost full partition on a small guest heap.
        let mut size = 8;
        for node in self.nodes.range(..VIRTUAL).map(|(_, n)| n) {
            size += 25
                + match &node.kind {
                    Kind::Dir(_, entries) => {
                        8 + entries
                            .iter()
                            .filter(|(_, &id)| id < VIRTUAL)
                            .map(|(name, _)| 8 + name.len())
                            .sum::<usize>()
                    }
                    Kind::File(data) => 4 + data.len(),
                    Kind::Symlink(name) => 4 + name.len(),
                    _ => return Err(BROKEN.into()),
                };
            if size > cap {
                return Err(FULL.into());
            }
        }
        let mut out = Vec::with_capacity(size);
        num(&mut out, self.next);
        num(&mut out, self.nodes.range(..VIRTUAL).count() as u32);
        for (&id, node) in self.nodes.range(..VIRTUAL) {
            num(&mut out, id);
            num(&mut out, node.mode as u32);
            num(&mut out, node.uid);
            num(&mut out, node.gid);
            out.extend_from_slice(&node.mtime.to_le_bytes());
            match &node.kind {
                Kind::File(content) => {
                    out.push(0);
                    bytes(&mut out, content);
                }
                Kind::Dir(parent, entries) => {
                    out.push(1);
                    num(&mut out, *parent);
                    num(
                        &mut out,
                        entries.values().filter(|&&id| id < VIRTUAL).count() as u32,
                    );
                    for (name, &target) in entries {
                        if target < VIRTUAL {
                            bytes(&mut out, name.as_bytes());
                            num(&mut out, target);
                        }
                    }
                }
                Kind::Symlink(path) => {
                    out.push(2);
                    bytes(&mut out, path.as_bytes());
                }
                _ => return Err(BROKEN.into()),
            }
        }
        debug_assert_eq!(out.len(), size);
        Ok(out)
    }

    fn decode(raw: &[u8]) -> Result<Self> {
        let mut buf = Cursor(raw);
        let next = buf.num()?;
        let count = buf.num()? as usize;
        if count > MAX_NODES - 3 {
            return Err(BROKEN.into());
        }
        let mut nodes = BTreeMap::new();
        let mut links = 0usize;
        for _ in 0..count {
            let id = buf.num()?;
            let mode = buf.num()?;
            if id == 0 || id >= VIRTUAL || mode > 0o1777 {
                return Err(BROKEN.into());
            }
            let uid = buf.num()?;
            let gid = buf.num()?;
            let mtime = u64::from_le_bytes(buf.take(8)?.try_into().unwrap());
            let kind = match buf.take(1)?[0] {
                0 => Kind::File(Arc::new(buf.bytes()?.to_vec())),
                1 => {
                    let parent = buf.num()?;
                    let n = buf.num()? as usize;
                    links += n;
                    if links > MAX_LINKS {
                        return Err(BROKEN.into());
                    }
                    let mut entries = Entries::new();
                    for _ in 0..n {
                        if entries.insert(buf.text(MAX_NAME)?, buf.num()?).is_some() {
                            return Err(BROKEN.into());
                        }
                    }
                    Kind::Dir(parent, entries)
                }
                2 => {
                    let target = buf.text(MAX_PATH)?;
                    check_path(&target)?;
                    Kind::Symlink(target)
                }
                _ => return Err(BROKEN.into()),
            };
            if nodes
                .insert(
                    id,
                    Node {
                        kind,
                        mode: mode as u16,
                        uid,
                        gid,
                        mtime,
                    },
                )
                .is_some()
            {
                return Err(BROKEN.into());
            }
        }
        if !buf.0.is_empty() {
            return Err(BROKEN.into());
        }
        let tree = Self {
            nodes,
            next,
            cwd: ROOT,
            prev: ROOT,
            mask: 0o022,
        };
        tree.validate()?;
        Ok(tree)
    }
}

impl Disk {
    pub(super) fn capacity(&self) -> usize {
        if self.sectors == 0 {
            MAX_PAYLOAD
        } else {
            (self.sectors / 2 - 1) * SECTOR
        }
    }

    fn slot(&self, index: usize) -> usize {
        index * (self.sectors / 2)
    }

    fn load(&self, index: usize, header: &Sector) -> Result<(Tree, usize, u64)> {
        let gen = u64::from_le_bytes(header[8..16].try_into().unwrap());
        let len = u32::from_le_bytes(header[16..20].try_into().unwrap()) as usize;
        if &header[..8] != MAGIC
            || gen == 0
            || len == 0
            || len > self.capacity()
            || header[24..28] != crc32(&header[..24]).to_le_bytes()
        {
            return Err(BROKEN.into());
        }
        let mut bytes = vec![0; len.div_ceil(SECTOR) * SECTOR];
        for (i, chunk) in bytes.chunks_mut(BATCH).enumerate() {
            read_blocks(self.slot(index) + 1 + i * (BATCH / SECTOR), chunk)?;
        }
        bytes.truncate(len);
        if header[20..24] != crc32(&bytes).to_le_bytes() {
            return Err(BROKEN.into());
        }
        Ok((Tree::decode(&bytes)?, len, gen))
    }

    pub(super) fn commit(&mut self, tree: &Tree, reserved: usize) -> Result<()> {
        let payload = tree.encode(self.capacity().checked_sub(reserved).ok_or(FULL)?)?;
        if self.sectors > 0 {
            let target = 1 - self.active;
            let start = self.slot(target);
            let next = self.generation.checked_add(1).ok_or(FULL)?;
            let mut buf = [0; SECTOR];
            for (offset, chunk) in payload.chunks(SECTOR).enumerate() {
                buf.fill(0);
                buf[..chunk.len()].copy_from_slice(chunk);
                write_block(start + 1 + offset, &buf)?;
            }
            buf.fill(0);
            buf[..8].copy_from_slice(MAGIC);
            buf[8..16].copy_from_slice(&next.to_le_bytes());
            buf[16..20].copy_from_slice(&(payload.len() as u32).to_le_bytes());
            buf[20..24].copy_from_slice(&crc32(&payload).to_le_bytes());
            let check = crc32(&buf[..24]);
            flush()?;
            buf[24..28].copy_from_slice(&check.to_le_bytes());
            write_block(start, &buf)?;
            flush()?;
            self.generation = next;
            self.active = target;
        }
        self.used = payload.len();
        Ok(())
    }

    pub(super) fn verify(&self, tree: &Tree) -> Result<()> {
        if self.sectors == 0 {
            return tree.validate();
        }
        let mut header = [0; SECTOR];
        flush()?;
        read_block(self.slot(self.active), &mut header)?;
        let (saved, _, gen) = self.load(self.active, &header)?;
        if gen != self.generation
            || saved.encode(self.capacity())? != tree.encode(self.capacity())?
        {
            return Err("disk verification failed".into());
        }
        Ok(())
    }

    fn start(&mut self) -> Result<(Tree, String)> {
        let mut headers = [[0; SECTOR]; 2];
        for (i, header) in headers.iter_mut().enumerate() {
            read_block(self.slot(i), header)?;
        }
        if headers == [[0; SECTOR]; 2] {
            // A disk with no partition table need not be blank. Never replace
            // unfamiliar data, including images with two zeroed headers.
            let mut scratch = vec![0; BATCH];
            for start in (0..self.sectors).step_by(BATCH / SECTOR) {
                let len = ((self.sectors - start) * SECTOR).min(BATCH);
                read_blocks(start, &mut scratch[..len])?;
                if scratch[..len].iter().any(|&b| b != 0) {
                    return Err("unrecognized nonempty device".into());
                }
            }
            let fresh = Tree::fresh();
            self.commit(&fresh, 0)?;
            return Ok((fresh, "initialized rustfs on /dev/vda".into()));
        }
        let generation = |i: usize| u64::from_le_bytes(headers[i][8..16].try_into().unwrap());
        let newer = usize::from(generation(1) > generation(0));
        for index in [newer, 1 - newer] {
            if let Ok((tree, used, gen)) = self.load(index, &headers[index]) {
                self.active = index;
                self.used = used;
                self.generation = gen;
                let verb = if index == newer {
                    "mounted"
                } else {
                    "recovered"
                };
                return Ok((
                    tree,
                    format!("{verb} rustfs on /dev/vda (generation {gen})"),
                ));
            }
        }
        Err(BROKEN.into())
    }
}

pub(super) fn mount() -> (Tree, Disk, String) {
    let sectors = block_count();
    let mut disk = Disk {
        sectors,
        used: 0,
        active: 1,
        generation: 0,
    };
    let reason = if sectors > MAX_SECTORS {
        "disk exceeds the 16 MiB rustfs limit".into()
    } else if sectors < 16 {
        if sectors == 0 {
            "no block device".into()
        } else {
            "device too small".into()
        }
    } else {
        match disk.start() {
            Ok((tree, message)) => return (tree, disk, message),
            Err(reason) => reason,
        }
    };
    disk.sectors = 0;
    let tree = Tree::fresh();
    disk.used = tree.encode(MAX_PAYLOAD).unwrap().len();
    (tree, disk, format!("{reason}, using volatile ramfs"))
}
