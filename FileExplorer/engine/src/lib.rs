//! A single durable virtual partition. The host only ever sees numeric blob
//! names and a JSON catalogue. User paths are resolved entirely inside it.
mod archive;
mod model;
mod operations;
mod seed;
mod storage;

use model::{Catalog, Item, Kind};
use serde::{Deserialize, Serialize};
use std::path::Path;

pub use storage::Volume;
pub const CAPACITY: u64 = 256 * 1024 * 1024;
type Id = i64;
type Result<T> = std::result::Result<T, String>;

#[derive(Deserialize)]
pub struct Request {
    #[serde(default)]
    revision: Option<u64>,
    #[serde(default)]
    auto: bool,
    #[serde(default)]
    version: Option<u64>,
    #[serde(flatten)]
    operation: Operation,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
enum Operation {
    List,
    Clip {
        ids: Vec<Id>,
        #[serde(rename = "move")]
        moving: bool,
    },
    Cancel {
        token: u64,
    },
    Paste {
        token: u64,
        parent: Id,
    },
    Drag {
        token: String,
        ids: Vec<Id>,
    },
    Drop {
        token: String,
        parent: Id,
    },
    SaveAs {
        name: String,
        parent: Id,
        content: String,
    },
    Read {
        id: Id,
    },

    Create {
        parent: Id,
        kind: Kind,
        name: String,
    },
    Write {
        id: Id,
        content: String,
    },
    Rename {
        id: Id,
        name: String,
    },
    Copy {
        ids: Vec<Id>,
        parent: Id,
    },
    Move {
        ids: Vec<Id>,
        parent: Id,
    },
    Shortcut {
        ids: Vec<Id>,
        parent: Id,
    },
    Compress {
        ids: Vec<Id>,
        path: String,
        name: String,
    },
    Extract {
        ids: Vec<Id>,
        path: String,
    },
    Delete {
        ids: Vec<Id>,
    },
    Restore {
        ids: Vec<Id>,
    },
    Empty,
}

// Session only: never persisted in the catalogue. A token binds a paste
// (including a conflict confirmation) to the selection the user actually saw.
#[derive(Clone, Serialize)]
struct Clipboard {
    ids: Vec<Id>,
    #[serde(rename = "move")]
    moving: bool,
    token: u64,
}

// The OS drag payload is only an opaque ticket. The actual selection never
// leaves this volume and a drop cannot replace the user's clipboard.
struct DragSession {
    token: String,
    ids: Vec<Id>,
    revision: u64,
    started: std::time::Instant,
}

#[derive(Serialize)]
pub struct State {
    seq: u64,
    clipboard: Option<Clipboard>,
    revision: u64,
    used: u64,
    capacity: u64,
    items: Vec<Item>,
}
#[derive(Serialize)]
pub struct Conflict {
    from: String,
    to: String,
}
#[derive(Serialize)]
#[serde(untagged)]
pub enum Answer {
    Ignored,
    State(State),
    Clipboard(State),
    Text(String),
    Update {
        state: Option<State>,
        ids: Vec<Id>,
        conflicts: Vec<Conflict>,
    },
}

impl Answer {
    /// Only committed changes should wake other windows. In particular, a
    /// conflict preview must neither consume a cut nor cause a refresh loop.
    pub fn changed(&self) -> Option<u64> {
        match self {
            Self::Clipboard(s) | Self::Update { state: Some(s), .. } => Some(s.seq),
            _ => None,
        }
    }
}

impl Volume {
    fn clip(&self, token: u64) -> Result<&Clipboard> {
        self.clipboard
            .as_ref()
            .filter(|c| c.token == token)
            .ok_or_else(|| "剪贴板已被其他窗口更新，请重新选择".into())
    }

    fn set_clip(&mut self, mut state: State, next: Option<Clipboard>) -> Answer {
        self.seq += 1;
        self.clipboard = next;
        state.seq = self.seq;
        state.clipboard = self.clipboard.clone();
        Answer::Clipboard(state)
    }

    pub fn open(dir: &Path) -> Result<Self> {
        let (mut fs, fresh) = Self::load(dir)?;
        if fresh {
            let mut tx = fs.transaction();
            seed::initial_files(&mut tx)?;
            fs.commit(tx)?;
        }
        Ok(fs)
    }

    pub fn execute(&mut self, request: Request) -> Result<Answer> {
        use Operation::*;
        if request
            .revision
            .is_some_and(|revision| revision != self.index.revision)
        {
            return Err("目录已更新，请刷新后重试".into());
        }
        if let (Some(version), Read { id } | Write { id, .. }) =
            (request.version, &request.operation)
        {
            if self.index.item(*id)?.version != version {
                return Err("其他窗口已修改此文件，当前草稿仍保留，可另存副本".into());
            }
        }
        let mut consume_cut = false;
        let operation = match request.operation {
            List => return Ok(Answer::State(self.view()?)),
            Read { id } => {
                let item = self.index.item(id)?;
                if item.kind != Kind::File {
                    return Err("只有文本文件可以打开原文".into());
                }
                return String::from_utf8(self.bytes(item)?)
                    .map(Answer::Text)
                    .map_err(|_| "正文不是有效的 UTF-8 文本".into());
            }
            Drag { token, ids } => {
                if token.len() != 32 || !token.bytes().all(|b| b.is_ascii_hexdigit()) {
                    return Err("拖动标识无效".into());
                }
                self.drag = Some(DragSession {
                    ids: self.index.roots(ids)?,
                    token,
                    revision: self.index.revision,
                    started: std::time::Instant::now(),
                });
                return Ok(Answer::Ignored);
            }
            Drop { token, parent } => {
                let drag = self
                    .drag
                    .as_ref()
                    .filter(|d| d.token == token && d.started.elapsed().as_secs() < 300)
                    .ok_or("拖动已结束，请重新拖动")?;
                if drag.revision != self.index.revision {
                    return Err("拖动期间目录已更新，请重新拖动".into());
                }
                self.index.folder(parent)?;
                let ids: Vec<_> = drag
                    .ids
                    .iter()
                    .copied()
                    .filter(|id| self.index.items[id].parent != parent)
                    .collect();
                if ids.is_empty() {
                    self.drag = None;
                    return Ok(Answer::Ignored);
                }
                Move { ids, parent }
            }
            Clip { ids, moving } => {
                if ids.is_empty() {
                    return Err("请先选择要复制或剪切的项目".into());
                }
                let state = self.view()?;
                let available: std::collections::HashSet<_> =
                    state.items.iter().map(|it| it.id).collect();
                for &id in &ids {
                    if !available.contains(&id) || !self.index.live_source(id) {
                        return Err("项目已被移动到回收站或删除".into());
                    }
                    if moving && id < 0 {
                        return Err("压缩包内仅允许复制".into());
                    }
                }
                let clip = Clipboard {
                    ids,
                    moving,
                    token: self.seq + 1,
                };
                return Ok(self.set_clip(state, Some(clip)));
            }
            Cancel { token } => {
                self.clip(token)?;
                let state = self.view()?;
                return Ok(self.set_clip(state, None));
            }
            Paste { parent, token } => {
                let clip = self.clip(token)?;
                let ids = clip.ids.clone();
                if clip.moving {
                    consume_cut = true;
                    Move { ids, parent }
                } else {
                    Copy { ids, parent }
                }
            }
            op => op,
        };
        let mut tx = self.transaction();
        let ids = tx.apply(operation)?;
        let conflicts = std::mem::take(&mut tx.conflicts);
        if !request.auto && !conflicts.is_empty() {
            return Ok(Answer::Update {
                state: None,
                ids: vec![],
                conflicts,
            });
        }
        self.commit(tx)?;
        self.drag = None;
        if consume_cut
            || self
                .clipboard
                .as_ref()
                .is_some_and(|c| c.ids.iter().any(|&id| !self.index.live_source(id)))
        {
            self.clipboard = None;
        }
        Ok(Answer::Update {
            state: Some(self.view()?),
            ids,
            conflicts,
        })
    }
}

#[cfg(test)]
mod tests;
