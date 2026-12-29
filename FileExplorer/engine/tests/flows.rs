//! End-to-end checks through the same JSON contract used by the desktop client.
use explorer_engine::{Volume, CAPACITY};
use serde_json::{json, Value};
use std::{
    fs,
    path::PathBuf,
    sync::atomic::{AtomicUsize, Ordering},
};

struct Partition(PathBuf);

impl Partition {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        loop {
            let n = NEXT.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!("os-lab-flow-{}-{n}", std::process::id()));
            match fs::create_dir(&path) {
                Ok(()) => return Self(path),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => panic!("{e}"),
            }
        }
    }

    fn open(&self) -> Client {
        Client(Volume::open(&self.0).unwrap())
    }
}

impl Drop for Partition {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

struct Client(Volume);
impl Client {
    fn request(&mut self, input: Value) -> Result<Value, String> {
        let request = serde_json::from_value(input).map_err(|e| e.to_string())?;
        self.0
            .execute(request)
            .map(|answer| serde_json::to_value(answer).unwrap())
    }
    fn send(&mut self, input: Value) -> Value {
        self.request(input).unwrap()
    }
    fn list(&mut self) -> Value {
        self.send(json!({"type":"list"}))
    }
    fn create(&mut self, parent: i64, kind: &str, name: &str) -> i64 {
        let res = self.send(json!({"type":"create", "parent":parent, "kind":kind, "name":name}));
        res["ids"][0].as_i64().unwrap()
    }
    fn write(&mut self, id: i64, content: &str) {
        self.send(json!({"type":"write", "id":id, "content":content}));
    }
    fn read(&mut self, id: i64) -> Value {
        self.send(json!({"type":"read", "id":id}))
    }
}

fn item(state: &Value, id: i64) -> &Value {
    state["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|v| v["id"] == id)
        .unwrap()
}

fn child(state: &Value, parent: i64, name: &str) -> i64 {
    let mut found = state["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|v| v["parent"] == parent && v["name"] == name && v["deleted"].is_null());
    let id = found
        .next()
        .unwrap_or_else(|| panic!("missing {parent}/{name}"))["id"]
        .as_i64()
        .unwrap();
    assert!(found.next().is_none(), "duplicate {parent}/{name}");
    id
}

#[test]
fn edited_text_and_shortcut_follow_a_renamed_moved_file_after_reopen() {
    let disk = Partition::new();
    let mut app = disk.open();
    let initial = app.list();
    assert_eq!(initial["capacity"], CAPACITY);
    let folder = app.create(0, "folder", "移动目标");
    let doc = app.create(0, "file", "流验收.md");
    app.create(0, "file", "流验收.txt");
    let source = "# 标题\n第一行\n";
    app.write(doc, "草稿");
    app.write(doc, source);
    let res = app.send(json!({"type":"shortcut","ids":[doc],"parent":0}));
    let link = res["ids"][0].as_i64().unwrap();
    app.send(json!({"type":"rename","id":doc,"name":"搬迁.md"}));
    app.send(json!({"type":"move","ids":[doc],"parent":folder}));
    drop(app);

    let mut app = disk.open();
    let state = app.list();
    assert_eq!(child(&state, folder, "搬迁.md"), doc);
    assert_eq!(item(&state, link)["target"], doc);
    assert!(item(&state, link)["name"]
        .as_str()
        .unwrap()
        .ends_with(".lnk"));
    assert_eq!(app.read(doc), source);
    assert_eq!(item(&state, folder)["size"], source.len());
    assert_eq!(
        state["used"],
        initial["used"].as_u64().unwrap() + source.len() as u64 + 8
    );
}

#[test]
fn multi_copy_is_atomic_until_numbered_names_are_confirmed() {
    let disk = Partition::new();
    let mut app = disk.open();
    let src = app.create(0, "folder", "批量来源");
    let dst = app.create(0, "folder", "批量目标");
    let a = app.create(src, "file", "A.md");
    let b = app.create(src, "file", "B.txt");
    app.write(a, "原件");
    let existing = app.create(dst, "file", "A.md");
    app.write(existing, "保留");
    let before = app.list();
    let mut copy = json!({"type":"copy","ids":[b,a],"parent":dst});
    let preview = app.send(copy.clone());
    assert!(preview["state"].is_null());
    assert_eq!(preview["conflicts"].as_array().unwrap().len(), 1);
    assert_eq!(app.list(), before);
    let proposed = preview["conflicts"][0]["to"].as_str().unwrap();
    assert!(proposed.ends_with(".md") && proposed != "A.md");
    copy["auto"] = json!(true);
    let state = app.send(copy);
    let duplicate = child(&state["state"], dst, proposed);
    assert_ne!(child(&state["state"], dst, "B.txt"), b);
    assert_eq!(app.read(duplicate), "原件");
    app.write(duplicate, "副本");
    assert_eq!(app.read(a), "原件");
    assert_eq!(app.read(existing), "保留");
}

#[test]
fn recycled_tree_survives_reopen_until_purged() {
    let disk = Partition::new();
    let mut app = disk.open();
    let before = app.list()["used"].clone();
    let folder = app.create(0, "folder", "回收验收");
    let file = app.create(folder, "file", "记录.txt");
    app.write(file, "恢复内容");
    let used = app.list()["used"].clone();
    let delete = json!({"type":"delete","ids":[folder]});
    app.send(delete.clone());
    drop(app);

    let mut app = disk.open();
    let bin = app.list();
    assert!(!item(&bin, folder)["deleted"].is_null());
    assert_eq!(bin["used"], used);
    let restore = json!({"type":"restore","ids":[folder]});
    app.send(restore.clone());
    assert_eq!(child(&app.list(), 0, "回收验收"), folder);
    assert_eq!(app.read(file), "恢复内容");
    app.send(delete);
    app.send(json!({"type":"empty"}));
    drop(app);

    let mut app = disk.open();
    assert_eq!(app.list()["used"], before);
    assert!(app.request(restore).is_err());
    assert!(app.request(json!({"type":"read","id":file})).is_err());
}

#[test]
fn zip_is_read_only_but_its_contents_can_be_copied_or_extracted() {
    let disk = Partition::new();
    let mut app = disk.open();
    let src = app.create(0, "folder", "打包源");
    app.create(src, "folder", "空目录");
    let file = app.create(src, "file", "清单.csv");
    app.write(file, "x,y\n1,2");
    let out = app.create(0, "folder", "归档目标");
    let dest = app.create(out, "folder", "解压目标");
    app.send(json!({"type":"compress","ids":[src],"path":"/归档目标","name":"备份.zip"}));
    app.write(file, "已变化");
    drop(app);

    let mut app = disk.open();
    let state = app.list();
    let zip = child(&state, out, "备份.zip");
    assert!(item(&state, zip)["size"].as_u64().unwrap() > 0);
    let dir = child(&state, zip, "打包源");
    let text = child(&state, dir, "清单.csv");
    assert!(dir < 0 && text < 0 && child(&state, dir, "空目录") < 0);
    for req in [
        json!({"type":"create","parent":dir,"kind":"file","name":"不允许.txt"}),
        json!({"type":"read","id":text}),
        json!({"type":"write","id":text,"content":"替换"}),
        json!({"type":"delete","ids":[text]}),
        json!({"type":"move","ids":[text],"parent":out}),
        json!({"type":"rename","id":dir,"name":"不允许"}),
    ] {
        assert!(app.request(req).is_err());
    }
    assert_eq!(app.list(), state);
    app.send(json!({"type":"copy","ids":[text],"parent":out}));
    let copied = child(&app.list(), out, "清单.csv");
    assert_eq!(app.read(copied), "x,y\n1,2");
    app.send(json!({"type":"extract","ids":[zip],"path":"/归档目标/解压目标"}));
    let state = app.list();
    let restored = child(&state, dest, "打包源");
    assert!(child(&state, restored, "空目录") > 0);
    assert_eq!(app.read(child(&state, restored, "清单.csv")), "x,y\n1,2");
    assert_eq!(app.read(file), "已变化");
}
