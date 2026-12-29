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

// Interleave requests from two windows against their shared Volume. Each
// window keeps its own previous clipboard token and document version.
fn clip(app: &mut Client, ids: &[i64], moving: bool) -> u64 {
    let before = app.list();
    let after = app.send(json!({"type":"clip","ids":ids,"move":moving}));
    assert_eq!(after["revision"], before["revision"]);
    assert!(after["seq"].as_u64().unwrap() > before["seq"].as_u64().unwrap());
    assert_eq!(after["clipboard"]["move"], moving);
    assert_eq!(after["clipboard"]["ids"], json!(ids));
    assert_eq!(app.list(), after);
    after["clipboard"]["token"].as_u64().unwrap()
}

#[test]
fn only_the_current_clipboard_can_be_pasted_or_cancelled() {
    let disk = Partition::new();
    let mut app = disk.open();
    let initial = app.list();
    assert_eq!(initial["seq"], initial["revision"]);
    assert_eq!(initial.get("clipboard"), Some(&Value::Null));
    let a = app.create(0, "file", "甲.md");
    let b = app.create(0, "file", "乙.md");
    let c = app.create(0, "file", "丙.md");
    let dst = app.create(0, "folder", "粘贴目录");
    let other = app.create(0, "folder", "第二个目录");
    let stale = clip(&mut app, &[a], true);
    let token = clip(&mut app, &[b, c], false);
    assert_ne!(token, stale);
    let current = app.list();
    let _ = app.request(json!({"type":"cancel","token":stale}));
    assert_eq!(app.list(), current);
    assert!(app
        .request(json!({"type":"paste","token":stale,"parent":dst}))
        .is_err());
    assert_eq!(app.list(), current);

    for parent in [dst, other] {
        let result = app.send(json!({"type":"paste","token":token,"parent":parent}));
        let state = &result["state"];
        assert_eq!(state["clipboard"], current["clipboard"]);
        assert_ne!(child(state, parent, "乙.md"), b);
        assert_ne!(child(state, parent, "丙.md"), c);
    }
    let before = app.list();
    let cancelled = app.send(json!({"type":"cancel","token":token}));
    assert!(cancelled["clipboard"].is_null());
    assert_eq!(cancelled["revision"], before["revision"]);
    assert!(cancelled["seq"].as_u64().unwrap() > before["seq"].as_u64().unwrap());
    assert_eq!(app.list(), cancelled);
}

#[test]
fn cut_is_consumed_once_only_after_the_conflict_is_confirmed() {
    let disk = Partition::new();
    let mut app = disk.open();
    let dst = app.create(0, "folder", "剪切目标");
    let file = app.create(0, "file", "同名.txt");
    let existing = app.create(dst, "file", "同名.txt");
    app.write(file, "剪切正文");
    let token = clip(&mut app, &[file], true);
    let before = app.list();
    let mut paste = json!({"type":"paste","token":token,"parent":dst,"auto":false});
    let proposed = app.send(paste.clone());
    assert!(proposed["state"].is_null());
    assert_eq!(app.list(), before);
    paste["auto"] = json!(true);
    let result = app.send(paste);
    let state = &result["state"];
    assert!(state["clipboard"].is_null());
    assert!(state["seq"].as_u64().unwrap() > before["seq"].as_u64().unwrap());
    assert_eq!(child(state, dst, "同名.txt"), existing);
    assert_eq!(
        child(state, dst, proposed["conflicts"][0]["to"].as_str().unwrap()),
        file
    );
    assert_eq!(app.read(file), "剪切正文");
    assert!(app
        .request(json!({"type":"paste","token":token,"parent":0}))
        .is_err());
    assert_eq!(&app.list(), state);
}

#[test]
fn recycling_the_source_invalidates_a_pending_copy_or_cut_even_after_restore() {
    let disk = Partition::new();
    let mut app = disk.open();
    let folder = app.create(0, "folder", "待回收目录");
    let file = app.create(folder, "file", "待回收.txt");
    for (moving, removed) in [(false, file), (true, folder)] {
        let token = clip(&mut app, &[file], moving);
        app.send(json!({"type":"delete","ids":[removed]}));
        let recycled = app.list();
        assert!(recycled["clipboard"].is_null());
        let paste = json!({"type":"paste","token":token,"parent":0});
        assert!(app.request(paste.clone()).is_err());
        assert_eq!(app.list(), recycled);
        app.send(json!({"type":"restore","ids":[removed]}));
        assert!(app.request(paste).is_err());
        assert_eq!(child(&app.list(), folder, "待回收.txt"), file);
    }
}

#[test]
fn archive_entries_support_shared_copy_but_never_cut() {
    let disk = Partition::new();
    let mut app = disk.open();
    let file = app.create(0, "file", "独立快照.md");
    let dst = app.create(0, "folder", "跨窗口复制");
    app.write(file, "压缩前");
    app.send(json!({"type":"compress","ids":[file],"name":"共享.zip","path":"/"}));
    app.write(file, "压缩后");
    let state = app.list();
    let zip = child(&state, 0, "共享.zip");
    let inner = child(&state, zip, "独立快照.md");
    assert!(inner < 0);
    assert!(app
        .request(json!({"type":"clip","ids":[inner],"move":true}))
        .is_err());
    assert_eq!(app.list(), state);
    let token = clip(&mut app, &[inner], false);
    let update = app.send(json!({"type":"paste","token":token,"parent":dst}));
    assert_eq!(
        app.read(child(&update["state"], dst, "独立快照.md")),
        "压缩前"
    );
    app.send(json!({"type":"delete","ids":[zip]}));
    assert!(app.list()["clipboard"].is_null());
    assert!(app
        .request(json!({"type":"paste","token":token,"parent":0,"auto":true}))
        .is_err());
}

#[test]
fn a_stale_editor_can_save_its_own_copy_without_overwriting_the_other_window() {
    let disk = Partition::new();
    let mut app = disk.open();
    let file = app.create(0, "file", "共同编辑.md");
    app.write(file, "初始内容");
    let version = item(&app.list(), file)["version"].as_u64().unwrap();
    let dst = app.create(0, "folder", "保存目标");
    app.send(json!({"type":"rename","id":file,"name":"新版.md"}));
    app.send(json!({"type":"move","ids":[file],"parent":dst}));
    assert_eq!(item(&app.list(), file)["version"], version);
    app.send(json!({"type":"write","id":file,"version":version,"content":"先保存"}));
    let current = app.list();
    assert_ne!(item(&current, file)["version"], version);
    let draft = "尚未保存的草稿";
    assert!(app
        .request(json!({"type":"write","id":file,"version":version,"content":draft}))
        .is_err());
    assert_eq!(app.list(), current);
    let mut save = json!({"type":"saveas","parent":dst,"name":"新版.md","content":draft});
    let proposal = app.send(save.clone());
    assert!(proposal["state"].is_null());
    assert_eq!(app.list(), current);
    save["auto"] = json!(true);
    let saved = app.send(save);
    let copy = child(
        &saved["state"],
        dst,
        proposal["conflicts"][0]["to"].as_str().unwrap(),
    );
    assert_ne!(copy, file);
    assert_eq!(saved["ids"], json!([copy]));
    assert_eq!(
        saved["state"]["used"],
        current["used"].as_u64().unwrap() + draft.len() as u64
    );
    drop(app);
    let mut app = disk.open();
    assert_eq!(app.read(copy), draft);
    assert_eq!(app.read(file), "先保存");
}

// Drag sessions cross window boundaries but do not change the partition or
// clipboard until a drop commits. Check the notification signal as well as JSON.
fn with_event(app: &mut Client, input: Value) -> (Value, Option<u64>) {
    let answer = app
        .0
        .execute(serde_json::from_value(input).unwrap())
        .unwrap();
    let changed = answer.changed();
    (serde_json::to_value(answer).unwrap(), changed)
}

fn begin_drag(app: &mut Client, ids: &[i64], token: &str, revision: &Value) {
    let input = json!({"type":"drag","token":token,"ids":ids,"revision":revision});
    assert_eq!(with_event(app, input), (Value::Null, None));
}

#[test]
fn drag_to_same_folder_is_silent_and_preserves_pending_cut() {
    let disk = Partition::new();
    let mut app = disk.open();
    let src = app.create(0, "folder", "拖放源");
    let file = app.create(src, "file", "留在原处.txt");
    let other = app.create(0, "file", "等待剪切.txt");
    clip(&mut app, &[other], true);
    let before = app.list();
    let token = "0123456789abcdef0123456789abcdef";
    begin_drag(&mut app, &[file], token, &before["revision"]);
    assert_eq!(app.list(), before);
    let same = json!({"type":"drop","token":token,"parent":src,"revision":before["revision"]});
    assert_eq!(with_event(&mut app, same), (Value::Null, None));
    assert_eq!(app.list(), before);
}

#[test]
fn drag_conflict_is_retryable_and_the_move_commits_only_once() {
    let disk = Partition::new();
    let mut app = disk.open();
    let src = app.create(0, "folder", "拖放来源");
    let dst = app.create(0, "folder", "拖放目标");
    let file = app.create(src, "file", "保留两者.md");
    let folder = app.create(src, "folder", "附带文件夹");
    let nested = app.create(folder, "file", "嵌套.txt");
    let existing = app.create(dst, "file", "保留两者.md");
    app.write(file, "移动的正文");
    clip(&mut app, &[existing], false);
    let token = "123456789abcdef0123456789abcdef0";
    let before = app.list();
    begin_drag(&mut app, &[folder, file], token, &before["revision"]);
    let mut paste = json!({"type":"drop","token":token,"parent":dst,"revision":before["revision"]});
    let (proposal, changed) = with_event(&mut app, paste.clone());
    assert!(proposal["state"].is_null());
    assert_eq!(changed, None);
    assert_eq!(app.list(), before);

    paste["auto"] = json!(true);
    let (update, changed) = with_event(&mut app, paste);
    let state = &update["state"];
    assert_eq!(changed, Some(state["seq"].as_u64().unwrap()));
    assert_eq!(state["clipboard"], before["clipboard"]);
    assert_eq!(state["used"], before["used"]);
    assert_eq!(child(state, dst, "附带文件夹"), folder);
    assert_eq!(child(state, folder, "嵌套.txt"), nested);
    assert_eq!(child(state, dst, "保留两者.md"), existing);
    assert_eq!(
        child(state, dst, proposal["conflicts"][0]["to"].as_str().unwrap()),
        file
    );
    assert_eq!(app.read(file), "移动的正文");
    // A fresh target revision must not permit replaying the consumed token.
    assert!(app
        .request(json!({"type":"drop","token":token,"parent":0,"revision":state["revision"]}))
        .is_err());
    assert_eq!(&app.list(), state);
}

#[test]
fn drag_source_is_bound_to_its_original_revision() {
    let disk = Partition::new();
    let mut app = disk.open();
    let file = app.create(0, "file", "跨窗口.md");
    let dst = app.create(0, "folder", "其他窗口");
    let token = "23456789abcdef0123456789abcdef01";
    let old = app.list();
    begin_drag(&mut app, &[file], token, &old["revision"]);
    app.write(file, "其他窗口的更改");
    let fresh = app.list();
    assert!(app
        .request(json!({"type":"drop","token":token,"parent":dst,"revision":fresh["revision"]}))
        .is_err());
    assert!(app
        .request(json!({"type":"drag","token":token,"ids":[file],"revision":old["revision"]}))
        .is_err());
    assert_eq!(app.list(), fresh);
}

#[test]
fn drag_rejects_invalid_tokens_recycled_trees_zip_entries_and_recursive_moves() {
    let disk = Partition::new();
    let mut app = disk.open();
    let root = app.create(0, "folder", "测试源");
    let sub = app.create(root, "folder", "子目录");
    let bin = app.create(0, "folder", "待删除");
    let hidden = app.create(bin, "folder", "回收站中的子目录");
    app.send(json!({"type":"delete","ids":[bin]}));
    app.send(json!({"type":"compress","ids":[root],"path":"/","name":"只读.zip"}));
    let before = app.list();
    let zip = child(&before, 0, "只读.zip");
    let packed = child(&before, zip, "测试源");
    let revision = &before["revision"];
    for token in ["short", "0123456789abcdef0123456789abcdeg"] {
        assert!(app
            .request(json!({"type":"drag","ids":[root],"token":token,"revision":revision}))
            .is_err());
    }
    for invalid in [bin, hidden, packed] {
        let token = format!("{invalid:032x}");
        assert!(app
            .request(json!({"type":"drag","ids":[root,invalid],"token":token,"revision":revision}))
            .is_err());
    }
    for (n, parent) in [root, sub, bin, hidden, zip, packed]
        .into_iter()
        .enumerate()
    {
        let token = format!("{:032x}", n + 100);
        begin_drag(&mut app, &[root], &token, revision);
        assert!(app
            .request(json!({"type":"drop","token":token,"parent":parent,"revision":revision}))
            .is_err());
    }
    assert_eq!(app.list(), before);
}

#[test]
fn drag_moves_a_zip_itself_to_root_without_disturbing_a_newer_clipboard() {
    let disk = Partition::new();
    let mut app = disk.open();
    let dir = app.create(0, "folder", "压缩包来源");
    let zip = app.create(dir, "archive", "可移动.zip");
    let note = app.create(dir, "file", "临时剪切.txt");
    let revision = app.list()["revision"].clone();
    let token = "9876543210abcdef9876543210abcdef";
    begin_drag(&mut app, &[zip], token, &revision);
    let cut = clip(&mut app, &[note], true);
    let mut target = json!({"type":"drop","token":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","parent":0,"revision":revision});
    assert!(app.request(target.clone()).is_err());
    target["token"] = json!(token);
    let (update, changed) = with_event(&mut app, target);
    let state = &update["state"];
    assert_eq!(changed, Some(state["seq"].as_u64().unwrap()));
    assert_eq!(child(state, 0, "可移动.zip"), zip);
    assert_eq!(child(state, dir, "临时剪切.txt"), note);
    assert_eq!(state["clipboard"]["token"], cut);
    let pasted = app.send(json!({"type":"paste","token":cut,"parent":0}));
    assert_eq!(child(&pasted["state"], 0, "临时剪切.txt"), note);
}
