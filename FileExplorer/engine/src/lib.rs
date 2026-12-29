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
    #[serde(flatten)]
    operation: Operation,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
enum Operation {
    List,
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

#[derive(Serialize)]
pub struct State {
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
    State(State),
    Text(String),
    Update {
        state: Option<State>,
        ids: Vec<Id>,
        conflicts: Vec<Conflict>,
    },
}

impl Volume {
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
        match request.operation {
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
            _ => {}
        }
        let mut tx = self.transaction();
        let ids = tx.apply(request.operation)?;
        let conflicts = std::mem::take(&mut tx.conflicts);
        if !request.auto && !conflicts.is_empty() {
            return Ok(Answer::Update {
                state: None,
                ids: vec![],
                conflicts,
            });
        }
        self.commit(tx)?;
        Ok(Answer::Update {
            state: Some(self.view()?),
            ids,
            conflicts,
        })
    }
}

#[cfg(test)]
mod tests;
