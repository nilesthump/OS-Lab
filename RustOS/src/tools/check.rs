//! Host tests with an isolated in-memory disk. No host shell utilities invoked.
#![no_std]
extern crate alloc;
extern crate std;

#[path = "mod.rs"]
mod tools;
mod identity {
    pub fn uid() -> u32 {
        0
    }
    pub fn gid() -> u32 {
        0
    }
    pub fn name(_: u32) -> alloc::string::String {
        "root".into()
    }
}
mod fs {
    use alloc::{collections::BTreeMap, string::String, vec::Vec};
    use core::cell::RefCell;
    std::thread_local! {
        static FILES:RefCell<BTreeMap<String,Vec<u8>>>=const{RefCell::new(BTreeMap::new())};
    }
    pub fn member_info(path: &str) -> Result<(bool, u16, u64), String> {
        let dir = !list(path)?.is_empty();
        if !dir {
            read(path)?;
        }
        Ok((dir, if dir { 0o755 } else { 0o644 }, 100))
    }
    pub fn list(path: &str) -> Result<Vec<String>, String> {
        let prefix = alloc::format!("{path}/");
        FILES.with(|f| {
            let mut items = f
                .borrow()
                .keys()
                .filter_map(|name| {
                    name.strip_prefix(&prefix)?
                        .split('/')
                        .next()
                        .map(String::from)
                })
                .collect::<Vec<_>>();
            items.dedup();
            Ok(items)
        })
    }
    pub fn unpack(root: &str, entries: &[(&str, Option<&[u8]>, u16)]) -> Result<(), String> {
        for &(key, contents, _) in entries {
            if let Some(data) = contents {
                let dst = if root == "." {
                    key.into()
                } else {
                    alloc::format!("{root}/{key}")
                };
                write(&dst, data, false)?;
            }
        }
        Ok(())
    }
    pub fn read(path: &str) -> Result<Vec<u8>, String> {
        FILES.with(|f| {
            f.borrow()
                .get(path)
                .cloned()
                .ok_or_else(|| "no such file".into())
        })
    }
    pub fn write(path: &str, data: &[u8], append: bool) -> Result<(), String> {
        FILES.with(|f| {
            let mut files = f.borrow_mut();
            let file = files.entry(path.into()).or_default();
            if !append {
                file.clear();
            }
            file.extend_from_slice(data);
        });
        Ok(())
    }
}
use alloc::string::String;
fn run(args: &[&str], stdin: &str) -> String {
    tools::command(args, stdin)
        .expect("command exists")
        .expect("success")
}
fn fails(args: &[&str], stdin: &str) -> bool {
    tools::command(args, stdin)
        .expect("command exists")
        .is_err()
}

#[test]
fn dispatch() {
    assert_eq!(tools::command(&[], ""), None);
    assert_eq!(tools::command(&["ps"], ""), None);
    for (i, name) in tools::COMMANDS.iter().enumerate() {
        assert!(tools::HELP.split_whitespace().any(|n| n == *name));
        assert!(!tools::COMMANDS[..i].contains(name));
        assert!(tools::command(&[name], "").is_some());
    }
}
#[test]
fn files_and_redirects() {
    assert_eq!(run(&["tee", "a", "b"], "alpha\n"), "alpha\n");
    assert_eq!(run(&["tee", "-a", "a"], "beta\n"), "beta\n");
    assert_eq!(run(&["cat", "a", "b"], ""), "alpha\nbeta\nalpha\n");
    assert_eq!(
        run(&["cat", "-n", "a"], ""),
        "     1\talpha\n     2\tbeta\n"
    );
    assert_eq!(run(&["diff", "a", "b"], ""), "2d1\n< beta\n");
    assert_eq!(run(&["cmp", "b", "a"], ""), "b a differ: byte 7, line 2\n");
    assert!(fails(&["cmp", "-s", "b", "a"], ""));
    assert_eq!(run(&["cmp", "a", "a"], ""), "");
    assert_eq!(run(&["comm", "-12", "a", "b"], ""), "alpha\n");
    assert_eq!(run(&["paste", "-d,", "a", "b"], ""), "alpha,alpha\nbeta,\n");
    assert_eq!(run(&["paste", "-sd:", "a"], ""), "alpha:beta\n");
    assert!(fails(&["cat", "missing"], ""));
}
#[test]
fn lines() {
    let s = "小雨\nabc def\nxyz";
    assert_eq!(run(&["wc"], s), "2 4 18\n");
    assert_eq!(run(&["wc", "-m"], s), "14\n");
    assert_eq!(run(&["head", "-1"], s), "小雨\n");
    assert_eq!(run(&["head", "-c3"], s), "小");
    assert!(fails(&["head", "-c2"], s));
    assert_eq!(run(&["tail", "-n", "+2"], s), "abc def\nxyz");
    assert_eq!(run(&["tail", "-n1"], s), "xyz");
    assert_eq!(run(&["nl"], "小雨\n"), "     1\t小雨\n");
    assert_eq!(run(&["cat", "-sET"], "a\tb\n\n\nc"), "a^Ib$\n$\nc");
    assert_eq!(run(&["rev"], "abc\n小雨"), "cba\n雨小");
    assert_eq!(run(&["tac"], "a\nb\n"), "b\na\n");
    assert_eq!(run(&["fold", "-w2"], "安卓OS\n"), "安卓\nOS\n");
    assert_eq!(run(&["expand", "-t4"], "ab\tc"), "ab  c");
}
#[test]
fn fields() {
    assert_eq!(run(&["cut", "-d,", "-f1,3-"], "x,y,z,2\n"), "x,z,2\n");
    assert_eq!(run(&["cut", "-c2-3"], "我爱Rust"), "爱R\n");
    assert_eq!(run(&["cut", "-b1-3"], "多选"), "多\n");
    assert!(fails(&["cut", "-b1-2"], "多选"));
    assert_eq!(run(&["tr", "[:lower:]", "[:upper:]"], "abcZ\nx"), "ABCZ\nX");
    assert_eq!(run(&["tr", "-s", " "], "a   b"), "a b");
    assert_eq!(run(&["tr", "-d", "0-9"], "1a2b3"), "ab");
    assert_eq!(
        run(&["column", "-t", "-s:"], "abc:1\nx:2"),
        "abc  1\nx    2\n"
    );
    assert!(fails(&["cut", "-f0"], "x"));
}
#[test]
fn ordered() {
    assert_eq!(
        run(&["sort", "-nr"], "2\n-10\n-2\n10\n1.50\n1.05\n"),
        "10\n2\n1.50\n1.05\n-2\n-10\n"
    );
    assert_eq!(
        run(&["sort", "-k2", "-t,", "-n"], "a,20\nb,3\n"),
        "b,3\na,20\n"
    );
    assert_eq!(run(&["sort", "-uf"], "a\nB\nA\nB\na\n"), "a\nB\n");
    assert_eq!(
        run(&["uniq", "-icd"], "a\nA\nb\nc\nc\n"),
        "      2 a\n      2 c\n"
    );
}
#[test]
fn search() {
    let s = "root:x:0\nrootless\nAdmin:x:2\n";
    assert_eq!(run(&["grep", "-in", "^root:"], s), "1:root:x:0\n");
    assert_eq!(run(&["grep", "-iw", "root"], s), "root:x:0\n");
    assert_eq!(run(&["egrep", "-o", "[0-9]+|Admin"], s), "0\nAdmin\n2\n");
    assert_eq!(run(&["fgrep", "-c", "."], s), "0\n");
    assert_eq!(run(&["grep", "-nv", "[0-9]$"], s), "2:rootless\n");
    assert!(fails(&["grep", "-q", "abc"], s));
    assert!(fails(&["grep", "["], s));
    assert_eq!(run(&["grep", "-Eo", "a.?b"], "ab a中b\n"), "ab\na中b\n");
    assert_eq!(run(&["sed", "s/a/b/g"], "aa\n"), "bb\n");
    assert_eq!(run(&["sed", "s/.*/[&]/g"], "你好\n\n"), "[你好]\n[]\n");
    assert_eq!(run(&["sed", "-n", "2,$p"], s), "rootless\nAdmin:x:2\n");
    assert_eq!(run(&["sed", "/less/d"], s), "root:x:0\nAdmin:x:2\n");
    assert_eq!(run(&["sed", r"s/a\/b/c/"], "a/b"), "c\n");
    assert!(fails(&["sed", "s/x/"], ""));
}
#[test]
fn records() {
    let text = "apple 2\npeach 3\n";
    assert_eq!(
        run(&["awk", "{ print NR, $1, $NF }"], text),
        "1 apple 2\n2 peach 3\n"
    );
    assert_eq!(run(&["awk", "$2 >= 3 {print $1}"], text), "peach\n");
    assert_eq!(run(&["awk", "/app/ {print NF}"], text), "2\n");
    assert_eq!(run(&["awk", "END {print NR}"], text), "2\n");
    assert_eq!(run(&["awk", "{sum += $2} END {print sum}"], text), "5\n");
    assert_eq!(run(&["awk", "-F:", "{ print $2 }"], "1:x\n2:y"), "x\ny\n");
    assert!(fails(&["awk", "{system($1)}"], text));
}
#[test]
fn generate() {
    assert_eq!(run(&["echo", "-en", "a\\tb"], ""), "a\tb");
    assert_eq!(
        run(&["printf", "%03d %s\\n", "-4", "abc", "7", "xyz"], ""),
        "-04 abc\n007 xyz\n"
    );
    assert_eq!(run(&["seq", "-s", ",", "3", "-1", "0"], ""), "3,2,1,0\n");
    assert_eq!(run(&["yes", "-n2", "ok"], ""), "ok\nok\n");
    assert_eq!(run(&["expr", "3", "+", "4", "*", "5"], ""), "23\n");
    assert_eq!(
        run(&["expr", "(", "3", "+", "4", ")", "*", "5"], ""),
        "35\n"
    );
    assert_eq!(run(&["expr", "substr", "你好", "2", "1"], ""), "好\n");
    assert_eq!(run(&["basename", "/a/b.txt", ".txt"], ""), "b\n");
    assert_eq!(run(&["dirname", "/a/b/", "/", "test"], ""), "/a\n/\n.\n");
    assert!(fails(&["seq", "1", "0", "5"], ""));
    assert!(fails(&["expr", "1", "/", "0"], ""));
    assert!(fails(&["expr", "9223372036854775807", "+", "1"], ""));
}
#[test]
fn binary() {
    assert_eq!(run(&["cksum"], "abc"), "1219131554 3\n");
    assert_eq!(run(&["base64"], "test"), "dGVzdA==\n");
    assert_eq!(run(&["base64", "-d"], "dGVzdA==\n"), "test");
    assert_eq!(run(&["base64", "-w0"], "abc"), "YWJj");
    assert!(fails(&["base64", "-d"], "aabb="));
    assert_eq!(run(&["xxd", "-p"], "abc"), "616263\n");
    assert_eq!(run(&["xxd", "-rp"], "616263"), "abc");
    assert_eq!(run(&["od", "-An", "-tx1"], "ABC"), " 41 42 43\n");
    assert!(run(&["hexdump", "-C"], "abc").contains("61 62 63"));
    assert_eq!(run(&["strings"], "a\0abcde\0b\n"), "abcde\n");
    fs::write("binary", &[255, 0, 255], false).unwrap();
    assert_eq!(run(&["xxd", "-p", "binary"], ""), "ff00ff\n");
    assert!(fails(&["cat", "binary"], ""));
}
#[test]
fn bounds() {
    assert!(fails(&["printf", "%9999999999999999d", "1"], ""));
    assert!(fails(&["yes", "-n9999999999"], ""));
    assert!(fails(&["seq", "-1", "9223372036854775807"], ""));
    assert!(fails(&["tr", "a-z", ""], "abc"));
    assert!(fails(&["grep", &"a".repeat(1100)], "foo"));
    assert!(fails(&["cat"], &"a".repeat(256 * 1024 + 1)));
}

#[test]
fn archive_roundtrip() {
    let path = alloc::format!("docs/{}/test.bin", "folder".repeat(16));
    fs::write("docs/note.txt", b"test", false).unwrap();
    fs::write(&path, &[0, 1, 255], false).unwrap();
    run(&["tar", "cf", "a.tar", "docs"], "");
    assert!(run(&["tar", "-tf", "a.tar"], "").contains("docs/note.txt\n"));
    assert!(run(&["tar", "-tvf", "a.tar"], "").contains("0644"));
    assert!(run(&["tar", "-xvf", "a.tar", "-C", "out"], "").contains(&path));
    assert_eq!(fs::read("out/docs/note.txt").unwrap(), b"test");
    assert_eq!(
        fs::read(&alloc::format!("out/{path}")).unwrap(),
        [0, 1, 255]
    );
    assert!(fails(&["tar", "-cf", "a.tar", "../docs"], ""));
    assert!(fails(&["tar", "-cf", "a.tar", "unknown"], ""));
    assert!(fails(&["tar", "-czf", "b.tar", "docs"], ""));
}

#[test]
fn archive_rejects_invalid_data_before_extracting() {
    fs::write("first", b"a", false).unwrap();
    fs::write("second", b"b", false).unwrap();
    run(&["tar", "-cf", "a.tar", "first", "second"], "");
    let mut archive = fs::read("a.tar").unwrap();
    let reject = |data: &[u8]| {
        fs::write("bad.tar", data, false).unwrap();
        assert!(fails(&["tar", "-xf", "bad.tar", "-C", "out"], ""));
        assert!(fs::read("out/first").is_err());
    };
    reject(&archive[..archive.len() - 512]);
    archive[1024] ^= 1;
    reject(&archive);
    let mut test = |name: &[u8], flag: u8| {
        let h = &mut archive[1024..1536];
        h[..100].fill(0);
        h[..name.len()].copy_from_slice(name);
        h[156] = flag;
        h[148..156].fill(b' ');
        let sum = h.iter().map(|&b| b as u32).sum::<u32>();
        h[148..156].copy_from_slice(alloc::format!("{sum:06o}\0 ").as_bytes());
        reject(&archive);
    };
    test(b"../outside", b'0');
    test(b"/absolute", b'0');
    test(b"x/../../file", b'0');
    test(b"first", b'0');
    test(b"link", b'2');
}
