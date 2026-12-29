use super::{Id, Result, State, CAPACITY};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::time::{SystemTime, UNIX_EPOCH};

const TEXT_TYPES:&str="txt md markdown csv tsv json html htm css js mjs ts jsx tsx xml yaml yml toml ini log conf rs c h cpp hpp cs java py go sh sql tex vue swift kt rb php lua s rt asc org rst properties cfg diff dart r scala bash bat ps1 svg jsonl lock env";

#[derive(Serialize, Deserialize, PartialEq, Eq, Clone, Copy, Debug)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Kind {
    File,
    Folder,
    Archive,
    Shortcut,
}

impl Kind {
    pub fn for_file(name: &str) -> Self {
        match name
            .rsplit('.')
            .next()
            .unwrap_or_default()
            .to_ascii_lowercase()
            .as_str()
        {
            "zip" => Self::Archive,
            "lnk" => Self::Shortcut,
            _ => Self::File,
        }
    }
    pub fn normalize(self, raw: &str) -> Result<String> {
        let mut name = raw.trim().to_owned();
        if name.is_empty()
            || name.ends_with('.')
            || name
                .chars()
                .any(|c| c.is_control() || r#"\/:*?"<>|"#.contains(c))
        {
            return Err("名称不能为空、以句点结尾，或包含路径分隔符等特殊字符".into());
        }
        match self {
            Self::File => match name.rsplit_once('.') {
                None => name.push_str(".txt"),
                Some((_, ext))
                    if TEXT_TYPES
                        .split_whitespace()
                        .any(|e| e.eq_ignore_ascii_case(ext)) => {}
                _ => return Err("仅支持文本后缀，如 .txt、.md、.csv 或 .json".into()),
            },
            Self::Archive if !name.to_ascii_lowercase().ends_with(".zip") => name.push_str(".zip"),
            Self::Shortcut if !name.to_ascii_lowercase().ends_with(".lnk") => name.push_str(".lnk"),
            _ => {}
        }
        if name.chars().count() > 255 {
            return Err("名称不能超过 255 个字符".into());
        }
        Ok(name)
    }
    pub fn split(self, name: &str) -> (&str, &str) {
        if self != Self::Folder {
            if let Some(i) = name.rfind('.') {
                return name.split_at(i);
            }
        }
        (name, "")
    }
}
pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}
#[derive(Clone, Serialize, Deserialize)]
pub(crate) struct Item {
    pub id: Id,
    pub parent: Id,
    pub name: String,
    pub kind: Kind,
    pub size: u64,
    pub modified: u64,
    // Older partitions predate multi-window editing. Version zero is the
    // original text, independent of moves, renames and wall-clock precision.
    #[serde(default)]
    pub version: u64,
    pub target: Option<Id>,
    pub deleted: Option<u64>,
    pub original: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub blob: Option<Id>,
}
impl Item {
    pub fn new(id: Id, parent: Id, kind: Kind, name: String) -> Self {
        Self {
            id,
            parent,
            name,
            kind,
            size: 0,
            modified: now(),
            version: 0,
            target: None,
            deleted: None,
            original: None,
            blob: None,
        }
    }
}
#[derive(Clone, Serialize, Deserialize)]
pub(crate) struct Catalog {
    pub version: u8,
    pub revision: u64,
    pub next: Id,
    pub items: BTreeMap<Id, Item>,
}
impl Catalog {
    pub fn new() -> Self {
        Self {
            version: 1,
            revision: 0,
            next: 1,
            items: BTreeMap::new(),
        }
    }
    pub fn allocate(&mut self) -> Id {
        let id = self.next;
        self.next += 1;
        id
    }
    pub fn used(&self) -> u64 {
        self.items.values().map(|v| v.size).sum()
    }
    pub fn item(&self, id: Id) -> Result<&Item> {
        self.items.get(&id).ok_or_else(|| "找不到所选项目".into())
    }
    pub fn ancestors(&self, mut id: Id) -> impl Iterator<Item = &Item> {
        std::iter::from_fn(move || {
            let it = self.items.get(&id)?;
            id = it.parent;
            Some(it)
        })
        .take(self.items.len())
    }
    pub fn active(&self, id: Id) -> Result<&Item> {
        let it = self.item(id)?;
        if self.ancestors(id).any(|v| v.deleted.is_some()) {
            return Err("项目已移至回收站，请先恢复".into());
        }
        Ok(it)
    }
    pub fn folder(&self, id: Id) -> Result<()> {
        if id != 0 && self.active(id)?.kind != Kind::Folder {
            return Err("请选择有效的文件夹".into());
        }
        Ok(())
    }
    pub fn path(&self, id: Id) -> String {
        let mut parts = self
            .ancestors(id)
            .map(|v| v.name.as_str())
            .collect::<Vec<_>>();
        parts.reverse();
        format!("/{}", parts.join("/"))
    }
    pub fn children(&self, id: Id) -> impl Iterator<Item = &Item> {
        self.items
            .values()
            .filter(move |v| v.parent == id && v.deleted.is_none())
    }
    pub fn resolve(&self, path: &str) -> Result<Id> {
        let mut parent = 0;
        let path = path.trim().replace('\\', "/");
        if !path.starts_with('/') {
            return Err("请输入以 / 开头的分区内绝对路径".into());
        }
        for part in path.split('/').filter(|p| !p.is_empty()) {
            let key = part.to_lowercase();
            parent = self
                .children(parent)
                .find(|v| v.kind == Kind::Folder && v.name.to_lowercase() == key)
                .ok_or_else(|| format!("目标文件夹不存在：{part}"))?
                .id;
        }
        Ok(parent)
    }
    pub fn touch(&mut self, id: Id) {
        if let Some(it) = self.items.get_mut(&id) {
            it.modified = now()
        }
    }
    pub fn view(&self, seq: u64, clipboard: Option<super::Clipboard>) -> State {
        // Only roots of deleted trees are recycled. Descendants continue to
        // contribute to that tree's size, never to its old parent.
        let mut items = self.items.clone();
        for it in self
            .items
            .values()
            .filter(|v| v.kind != Kind::Folder && v.size > 0)
        {
            for p in self.ancestors(it.id) {
                if p.id != it.id {
                    items.get_mut(&p.id).unwrap().size += it.size
                }
                if p.deleted.is_some() {
                    break;
                }
            }
        }
        let items = items
            .into_values()
            .map(|mut v| {
                v.blob = None;
                v
            })
            .collect();
        State {
            seq,
            clipboard,
            revision: self.revision,
            used: self.used(),
            capacity: CAPACITY,
            items,
        }
    }
    pub fn validate(&self) -> Result<()> {
        let bad = "分区目录损坏，已停止写入";
        let mut names = HashSet::new();
        let mut checked = HashSet::new();
        let mut bytes = 0u64;
        if self.version != 1 || self.next <= 0 || self.next >= Id::MAX / 65536 {
            return Err(bad.into());
        }
        for (&id, it) in &self.items {
            if id <= 0
                || id >= self.next
                || id != it.id
                || it.kind.normalize(&it.name)? != it.name
                || it.blob.is_some_and(|b| b <= 0 || b >= self.next)
                || it.target.is_some_and(|t| t <= 0 || t >= self.next)
                || (it.kind == Kind::Shortcut) != it.target.is_some()
                || it.deleted.is_some() != it.original.is_some()
                || (it.kind == Kind::Folder && it.size != 0)
                || (it.kind == Kind::Shortcut && it.size != 8)
                || it.blob.is_some()
                    != (matches!(it.kind, Kind::File | Kind::Archive) && it.size > 0)
                || (it.deleted.is_none() && !names.insert((it.parent, it.name.to_lowercase())))
            {
                return Err(bad.into());
            }
            bytes = bytes.checked_add(it.size).ok_or(bad)?;
            // A separately recycled child keeps its original parent ID even
            // after that parent has been moved into the bin.
            let mut path = HashSet::new();
            let mut cur = it;
            while cur.parent != 0 && !checked.contains(&cur.id) {
                if !path.insert(cur.id) {
                    return Err(bad.into());
                }
                cur = self.item(cur.parent)?;
                if cur.kind != Kind::Folder {
                    return Err(bad.into());
                }
            }
            checked.extend(path);
        }
        if bytes > CAPACITY {
            return Err("空间不足，分区容量为 256 MB".into());
        }
        Ok(())
    }
}
