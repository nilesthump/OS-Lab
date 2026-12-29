use super::archive::{self, Entry};
use super::model::{now, Catalog, Item, Kind};
use super::storage::{Transaction, Volume};
use super::{Conflict, Id, Operation, Result, State, CAPACITY};
use std::collections::{BTreeMap, HashMap, HashSet};

const FULL: &str = "分区剩余空间不足，请释放空间后重试";
const READ_ONLY: &str = "压缩包内只允许复制，请先复制或解压到普通文件夹";
const SLOT: Id = 65_536;

// ZIP32 has fewer than 65536 entries. Negative IDs are stable read-only
// handles scoped to their archive, never real entries in the catalogue.
impl Volume {
    pub(super) fn view(&mut self) -> Result<State> {
        let mut state = self.index.view(self.seq, self.clipboard.clone());
        for zip in self
            .index
            .items
            .values()
            .filter(|it| it.kind == Kind::Archive)
        {
            let key = zip.blob.ok_or("无效的压缩包")?;
            if !self.listings.contains_key(&key) {
                let bytes = self.bytes(zip)?;
                self.listings.insert(key, archive::list(&bytes)?);
            }
            let entries = &self.listings[&key];
            let mut dirs = HashMap::new();
            let start = state.items.len();
            for (i, info) in entries.iter().enumerate() {
                let id = -(zip.id * SLOT + i as Id + 1);
                let (prefix, name) = info.path.rsplit_once('/').unwrap_or(("", &info.path));
                let parent = if prefix.is_empty() {
                    zip.id
                } else {
                    *dirs.get(prefix).ok_or("目录结构无效")?
                };
                let kind = if info.folder {
                    dirs.insert(info.path.as_str(), id);
                    Kind::Folder
                } else {
                    Kind::for_file(name)
                };
                let mut entry = Item::new(id, parent, kind, name.to_owned());
                entry.modified = zip.modified;
                entry.size = info.size;
                state.items.push(entry);
            }
            for pos in (start..state.items.len()).rev() {
                let it = &state.items[pos];
                if it.parent < 0 {
                    let parent = start + ((-it.parent) % SLOT) as usize - 1;
                    state.items[parent].size += it.size;
                }
            }
        }
        Ok(state)
    }
}

impl Catalog {
    pub(super) fn live_source(&self, id: Id) -> bool {
        let owner = if id < 0 {
            id.saturating_neg() / SLOT
        } else {
            id
        };
        self.active(owner).is_ok()
    }

    pub(super) fn roots(&self, ids: Vec<Id>) -> Result<Vec<Id>> {
        if ids.is_empty() {
            return Err("请先选择项目".into());
        }
        let all: HashSet<_> = ids.iter().copied().collect();
        let mut result = vec![];
        let mut seen = HashSet::new();
        for id in ids {
            if id < 0 {
                return Err(READ_ONLY.into());
            }
            self.active(id)?;
            if seen.insert(id) && !self.ancestors(id).skip(1).any(|it| all.contains(&it.id)) {
                result.push(id)
            }
        }
        Ok(result)
    }
    fn descendants(&self, id: Id) -> Vec<Id> {
        let mut nodes = vec![id];
        let mut i = 0;
        while i < nodes.len() {
            let parent = nodes[i];
            i += 1;
            if self.items[&parent].kind == Kind::Folder {
                nodes.extend(self.children(parent).map(|it| it.id));
            }
        }
        nodes
    }
}

fn unique(name: &str, kind: Kind, names: &mut HashSet<String>) -> String {
    if names.insert(name.to_lowercase()) {
        return name.into();
    }
    let (stem, ext) = kind.split(name);
    let (base, start) = stem
        .strip_suffix(')')
        .and_then(|s| s.rsplit_once(" ("))
        .and_then(|(base, n)| n.parse::<u32>().ok().map(|n| (base, u64::from(n) + 1)))
        .unwrap_or((stem, 1));
    for n in start.. {
        let tail = format!(" ({n}){ext}");
        let prefix: String = base
            .chars()
            .take(255usize.saturating_sub(tail.chars().count()))
            .collect();
        let candidate = format!("{prefix}{tail}").trim_start().to_owned();
        if names.insert(candidate.to_lowercase()) {
            return candidate;
        }
    }
    unreachable!()
}

impl Transaction {
    fn free(&self) -> Result<u64> {
        CAPACITY
            .checked_sub(self.index.used())
            .ok_or_else(|| FULL.into())
    }

    fn name(&mut self, parent: Id, kind: Kind, raw: &str, except: Id) -> Result<String> {
        self.index.folder(parent)?;
        let from = kind.normalize(raw)?;
        let mut names = self
            .index
            .children(parent)
            .filter(|v| v.id != except)
            .map(|v| v.name.to_lowercase())
            .collect();
        let to = unique(&from, kind, &mut names);
        if from != to {
            self.conflicts.push(Conflict {
                from,
                to: to.clone(),
            })
        }
        Ok(to)
    }
    pub fn create(&mut self, parent: Id, kind: Kind, raw: &str) -> Result<Id> {
        let name = self.name(parent, kind, raw, 0)?;
        let id = self.index.allocate();
        self.index
            .items
            .insert(id, Item::new(id, parent, kind, name));
        self.index.touch(parent);
        Ok(id)
    }

    fn relocate(&mut self, id: Id, parent: Id, raw: &str) -> Result<()> {
        let item = self.index.item(id)?;
        let old = item.parent;
        let name = self.name(parent, item.kind, raw, id)?;
        let it = self.index.items.get_mut(&id).unwrap();
        it.parent = parent;
        it.name = name;
        it.deleted = None;
        it.original = None;
        it.modified = now();
        self.index.touch(old);
        self.index.touch(parent);
        Ok(())
    }
    fn transfer(&mut self, ids: Vec<Id>, parent: Id, moving: bool) -> Result<Vec<Id>> {
        self.index.folder(parent)?;
        let ids = self.index.roots(ids)?;
        if self.index.ancestors(parent).any(|it| ids.contains(&it.id)) {
            return Err("不能把文件夹放入自身或其子文件夹".into());
        }
        let mut out = vec![];
        for id in ids {
            let orig = self.index.item(id)?.clone();
            if moving {
                if orig.parent != parent {
                    self.relocate(id, parent, &orig.name)?
                }
                out.push(id);
            } else {
                let mut new_ids = HashMap::new();
                for source in self.index.descendants(id) {
                    let mut copy = self.index.item(source)?.clone();
                    copy.id = self.index.allocate();
                    if source == id {
                        copy.parent = parent;
                        copy.name = self.name(parent, copy.kind, &copy.name, 0)?;
                        out.push(copy.id);
                    } else {
                        copy.parent = new_ids[&copy.parent]
                    }
                    new_ids.insert(source, copy.id);
                    self.index.items.insert(copy.id, copy);
                }
            }
        }
        self.index.touch(parent);
        Ok(out)
    }

    pub fn compress(&mut self, ids: Vec<Id>, parent: Id, name: &str) -> Result<Id> {
        let mut entries = vec![];
        let mut names = HashSet::new();
        for id in self.index.roots(ids)? {
            let root = self.index.item(id)?;
            let path = unique(&root.name, root.kind, &mut names);
            if path != root.name {
                self.conflicts.push(Conflict {
                    from: root.name.clone(),
                    to: path.clone(),
                })
            }
            let mut paths = HashMap::new();
            for key in self.index.descendants(id) {
                let it = self.index.item(key)?;
                let full = if key == id {
                    path.clone()
                } else {
                    format!("{}/{}", paths[&it.parent], it.name)
                };
                let data = if it.kind == Kind::Folder {
                    paths.insert(it.id, full.clone());
                    None
                } else {
                    Some(self.bytes(it)?)
                };
                entries.push(Entry { path: full, data });
            }
        }
        let bytes = archive::pack(&entries, self.free()?)?;
        let id = self.create(parent, Kind::Archive, name)?;
        self.store(id, bytes);
        Ok(id)
    }

    // For a partial copy only selected subtrees are added to the destination.
    // Paths come from our own ZIP writer. Never join them to a host path.
    fn unpack(&mut self, zip_id: Id, selection: Option<&[usize]>, parent: Id) -> Result<Vec<Id>> {
        let zip = self.index.active(zip_id)?;
        if zip.kind != Kind::Archive {
            return Err("请选择 ZIP 压缩包".into());
        }
        let bytes = self.bytes(zip)?;
        let limit = if selection.is_some() {
            CAPACITY
        } else {
            self.free()?
        };
        let entries = archive::unpack(&bytes, limit)?;
        let mut selected = HashSet::new();
        if let Some(indices) = selection {
            for &i in indices {
                let path = &entries.get(i).ok_or(READ_ONLY)?.path;
                selected.insert(path.clone());
            }
        }
        let mut folders = HashMap::new();
        let mut out = vec![];
        for entry in entries {
            let (prefix, name) = entry.path.rsplit_once('/').unwrap_or(("", &entry.path));
            let inner = folders.get(prefix).copied();
            if inner.is_none()
                && !selected.contains(&entry.path)
                && (selection.is_some() || !prefix.is_empty())
            {
                continue;
            }
            let kind = if entry.data.is_none() {
                Kind::Folder
            } else {
                Kind::for_file(name)
            };
            let id = self.create(inner.unwrap_or(parent), kind, name)?;
            if inner.is_none() {
                out.push(id)
            }
            if let Some(data) = entry.data {
                match kind {
                    Kind::Shortcut => {
                        let target =
                            Id::from_le_bytes(data.try_into().map_err(|_| "快捷方式无效")?);
                        let it = self.index.items.get_mut(&id).unwrap();
                        it.target = Some(target);
                        it.size = 8;
                    }
                    Kind::File => {
                        std::str::from_utf8(&data).map_err(|_| "压缩包内存在非文本文件")?;
                        self.store(id, data);
                    }
                    Kind::Archive => {
                        archive::list(&data)?;
                        self.store(id, data);
                    }
                    Kind::Folder => unreachable!(),
                }
            } else {
                folders.insert(entry.path, id);
            }
        }
        self.free()?;
        Ok(out)
    }

    fn copy(&mut self, ids: Vec<Id>, parent: Id) -> Result<Vec<Id>> {
        self.index.folder(parent)?;
        if ids.is_empty() {
            return Err("请先选择项目".into());
        }
        let mut regular = vec![];
        let mut archived: BTreeMap<Id, Vec<usize>> = BTreeMap::new();
        for id in ids {
            if id >= 0 {
                regular.push(id);
                continue;
            }
            let key = id.checked_neg().ok_or(READ_ONLY)?;
            let pos = (key % SLOT).checked_sub(1).ok_or(READ_ONLY)?;
            archived.entry(key / SLOT).or_default().push(pos as usize);
        }
        let mut out = if regular.is_empty() {
            vec![]
        } else {
            self.transfer(regular, parent, false)?
        };
        for (zip, indices) in archived {
            out.extend(self.unpack(zip, Some(&indices), parent)?)
        }
        Ok(out)
    }

    pub fn apply(&mut self, op: Operation) -> Result<Vec<Id>> {
        use Operation::*;
        match op {
            Create { parent, kind, name } => {
                if kind == Kind::Shortcut {
                    return Err("请先选择快捷方式目标".into());
                }
                let id = self.create(parent, kind, &name)?;
                if kind == Kind::Archive {
                    self.store(id, archive::pack(&[], self.free()?)?)
                }
                Ok(vec![id])
            }
            SaveAs {
                parent,
                name,
                content,
            } => {
                let id = self.create(parent, Kind::File, &name)?;
                self.apply(Write { id, content })
            }
            Write { id, content } => {
                let file = self.index.active(id)?;
                if file.kind != Kind::File {
                    return Err("只有文本文件可以编辑".into());
                }
                if content.len() as u64 > self.free()? + file.size {
                    return Err(FULL.into());
                }
                self.store(id, content.into_bytes());
                Ok(vec![id])
            }
            Rename { id, name } => {
                let parent = self.index.active(id)?.parent;
                self.relocate(id, parent, &name)?;
                Ok(vec![id])
            }
            Copy { ids, parent } => self.copy(ids, parent),
            Move { ids, parent } => self.transfer(ids, parent, true),
            Shortcut { ids, parent } => {
                let mut out = vec![];
                for src in self.index.roots(ids)? {
                    let it = self.index.item(src)?;
                    let target = it.target.unwrap_or(src);
                    let base = self
                        .index
                        .active(target)?
                        .name
                        .chars()
                        .take(235)
                        .collect::<String>();
                    let id =
                        self.create(parent, Kind::Shortcut, &format!("{base} - 快捷方式.lnk"))?;
                    let shortcut = self.index.items.get_mut(&id).unwrap();
                    shortcut.target = Some(target);
                    shortcut.size = 8;
                    out.push(id);
                }
                Ok(out)
            }
            Compress { ids, path, name } => {
                let parent = self.index.resolve(&path)?;
                Ok(vec![self.compress(ids, parent, &name)?])
            }
            Extract { ids, path } => {
                let parent = self.index.resolve(&path)?;
                let mut out = vec![];
                for id in self.index.roots(ids)? {
                    out.extend(self.unpack(id, None, parent)?)
                }
                Ok(out)
            }
            Delete { ids } => {
                let ids = self.index.roots(ids)?;
                for &id in &ids {
                    let parent = self.index.items[&id].parent;
                    let path = self.index.path(parent);
                    let it = self.index.items.get_mut(&id).unwrap();
                    it.deleted = Some(now());
                    it.original = Some(path);
                    self.index.touch(parent);
                }
                Ok(ids)
            }
            Restore { mut ids } => {
                for &id in &ids {
                    if self.index.item(id)?.deleted.is_none() {
                        return Err("只能恢复回收站中的项目".into());
                    }
                }
                ids.sort_by_key(|&id| (self.index.ancestors(id).count(), id));
                ids.dedup();
                for &id in &ids {
                    let it = self.index.item(id)?;
                    let parent = if self.index.folder(it.parent).is_ok() {
                        it.parent
                    } else {
                        0
                    };
                    self.relocate(id, parent, &it.name.clone())?;
                }
                Ok(ids)
            }
            Empty => {
                let remove: Vec<_> = self
                    .index
                    .items
                    .keys()
                    .copied()
                    .filter(|&id| self.index.ancestors(id).any(|v| v.deleted.is_some()))
                    .collect();
                for id in remove {
                    self.index.items.remove(&id);
                }
                Ok(vec![])
            }
            _ => unreachable!(),
        }
    }
}
