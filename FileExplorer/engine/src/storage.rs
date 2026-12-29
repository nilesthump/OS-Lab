use super::{Catalog, Conflict, Id, Item, Kind, Result};
use std::collections::{BTreeMap, HashSet};
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

pub struct Volume {
    dir: PathBuf,
    _lock: File,
    pub(super) listings: BTreeMap<Id, Vec<super::archive::Info>>,
    pub(super) index: Catalog,
    // seq advances for clipboard events too. revision only counts disk commits.
    pub(super) seq: u64,
    pub(super) drag: Option<super::DragSession>,
    pub(super) clipboard: Option<super::Clipboard>,
}
pub(super) struct Transaction {
    pub index: Catalog,
    pub conflicts: Vec<Conflict>,
    pub pending: BTreeMap<Id, Vec<u8>>,
    dir: PathBuf,
}
fn disk_error(error: io::Error) -> String {
    format!("读写本地分区失败：{error}")
}
fn blob(dir: &Path, id: Id) -> PathBuf {
    dir.join("objects").join(format!("{id}.bin"))
}
fn read(dir: &Path, it: &Item) -> Result<Vec<u8>> {
    if it.kind == Kind::Shortcut {
        return Ok(it.target.unwrap().to_le_bytes().to_vec());
    }
    let Some(key) = it.blob else {
        return Ok(vec![]);
    };
    let data = fs::read(blob(dir, key)).map_err(disk_error)?;
    if data.len() as u64 != it.size {
        return Err(format!("文件内容不完整：{}", it.name));
    }
    Ok(data)
}
fn save(path: &Path, data: &[u8]) -> io::Result<()> {
    let mut file = File::create(path)?;
    file.write_all(data)?;
    file.sync_all()
}
fn sync_dir(path: &Path) -> io::Result<()> {
    #[cfg(unix)]
    File::open(path)?.sync_all()?;
    #[cfg(not(unix))]
    let _ = path;
    Ok(())
}

impl Volume {
    pub(super) fn load(dir: &Path) -> Result<(Self, bool)> {
        let objects = dir.join("objects");
        fs::create_dir_all(&objects).map_err(disk_error)?;
        let lock = File::options()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(dir.join("volume.lock"))
            .map_err(disk_error)?;
        lock.try_lock()
            .map_err(|_| "分区已被其他进程占用，请在原窗口中操作或关闭后重试")?;
        let (index, fresh) = match fs::read(dir.join("catalog.json")) {
            Ok(data) => (
                serde_json::from_slice::<Catalog>(&data)
                    .map_err(|e| format!("分区索引无法读取，已保留原文件：{e}"))?,
                false,
            ),
            Err(e) if e.kind() == io::ErrorKind::NotFound => (Catalog::new(), true),
            Err(e) => return Err(disk_error(e)),
        };
        index.validate()?;
        for item in index.items.values() {
            if let Some(key) = item.blob {
                let meta = fs::metadata(blob(dir, key)).map_err(disk_error)?;
                if !meta.is_file() || meta.len() != item.size {
                    return Err(format!("文件缺失或长度异常：{}", item.name));
                }
            }
        }
        // Do not silently reset an existing volume if its index was lost.
        if fresh && fs::read_dir(&objects).map_err(disk_error)?.next().is_some() {
            return Err("分区索引缺失，已保留原始数据，请检查本地分区目录".into());
        }
        let fs = Self {
            dir: dir.to_owned(),
            _lock: lock,
            listings: BTreeMap::new(),
            seq: index.revision,
            drag: None,
            clipboard: None,
            index,
        };
        if !fresh {
            fs.clean_orphans()
        }
        Ok((fs, fresh))
    }

    fn clean_orphans(&self) {
        let live: HashSet<Id> = self.index.items.values().filter_map(|it| it.blob).collect();
        if let Ok(files) = fs::read_dir(self.dir.join("objects")) {
            for entry in files.flatten() {
                if let Some(id) = entry
                    .file_name()
                    .to_str()
                    .and_then(|s| s.strip_suffix(".bin"))
                    .and_then(|s| s.parse::<Id>().ok())
                {
                    if !live.contains(&id) {
                        let _ = fs::remove_file(blob(&self.dir, id));
                    }
                }
            }
        }
    }
    pub(super) fn transaction(&self) -> Transaction {
        Transaction {
            index: self.index.clone(),
            pending: BTreeMap::new(),
            conflicts: vec![],
            dir: self.dir.clone(),
        }
    }
    pub(super) fn bytes(&self, it: &Item) -> Result<Vec<u8>> {
        read(&self.dir, it)
    }

    pub(super) fn commit(&mut self, mut tx: Transaction) -> Result<()> {
        tx.index.validate()?;
        tx.index.revision += 1;
        let data = serde_json::to_vec(&tx.index).map_err(|e| e.to_string())?;
        let tmp = self.dir.join("catalog.tmp");
        // Immutable blobs are durable before a single rename publishes the
        // entire transaction. A failed rename leaves the old tree untouched.
        let write = || -> io::Result<()> {
            for (&id, bytes) in &tx.pending {
                save(&blob(&self.dir, id), bytes)?
            }
            if !tx.pending.is_empty() {
                sync_dir(&self.dir.join("objects"))?
            }
            save(&tmp, &data)?;
            fs::rename(&tmp, self.dir.join("catalog.json"))
        };
        if let Err(e) = write() {
            let _ = fs::remove_file(tmp);
            for id in tx.pending.keys() {
                let _ = fs::remove_file(blob(&self.dir, *id));
            }
            return Err(disk_error(e));
        }
        self.seq += 1;
        let previous = std::mem::replace(&mut self.index, tx.index);
        self.listings
            .retain(|id, _| self.index.items.values().any(|it| it.blob == Some(*id)));
        // If flushing the directory fails, retain the old blobs until next open.
        if sync_dir(&self.dir).is_ok() {
            let live: HashSet<_> = self.index.items.values().filter_map(|it| it.blob).collect();
            for id in previous.items.values().filter_map(|it| it.blob) {
                if !live.contains(&id) {
                    let _ = fs::remove_file(blob(&self.dir, id));
                }
            }
        }
        Ok(())
    }
}
impl Transaction {
    pub fn bytes(&self, it: &Item) -> Result<Vec<u8>> {
        if let Some(data) = it.blob.and_then(|key| self.pending.get(&key)) {
            return Ok(data.clone());
        }
        read(&self.dir, it)
    }
    pub fn store(&mut self, id: Id, data: Vec<u8>) {
        let size = data.len() as u64;
        let key = (!data.is_empty()).then(|| self.index.allocate());
        if let Some(k) = key {
            self.pending.insert(k, data);
        }
        let it = self.index.items.get_mut(&id).unwrap();
        it.size = size;
        it.blob = key;
        it.modified = super::model::now();
        it.version = self.index.revision + 1;
    }
}
