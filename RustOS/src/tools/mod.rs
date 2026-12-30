//! Small, bounded text utilities. All paths refer to the guest's file system.
//! The shell handles quoting, variable expansion, pipelines and redirection.
use crate::fs;
use alloc::{
    format,
    string::{String, ToString},
    vec,
    vec::Vec,
};
use core::fmt::{self, Write};

mod archive;
mod binary;
mod filters;
mod format;
mod lines;
mod pattern;

type Result<T = String> = core::result::Result<T, String>;
const LIMIT: usize = 256 * 1024;
const TOO_BIG: &str = "tool input or output exceeds 256 KiB";

macro_rules! register {
    ($($label:literal => $handler:path: [$($name:literal),+]);+ $(;)?) => {
        pub const COMMANDS: &[&str] = &[$($($name,)+)+];
        pub const HELP: &str = concat!($($label, ": ", $($name, " ",)+ "\n",)+);

        pub fn command(args:&[&str], input:&str) -> Option<core::result::Result<String,String>> {
            let (&name,args) = args.split_first()?;
            let output = match name {
                $($($name)|+ => {
                    if input.len()>LIMIT || args.len()>2048 || args.iter().map(|s|s.len()).sum::<usize>()>LIMIT {
                        return Some(Err(TOO_BIG.into()));
                    }
                    $handler(name,args,input)
                },)+
                _=>return None,
            };
            Some(output.and_then(|s| if s.len()>LIMIT {Err(TOO_BIG.into())} else {Ok(s)}))
        }
    }
}

register! {
    "Read" => lines::display: ["cat","nl","head","tail","wc","tac","rev","fold","expand"];
    "Columns" => lines::fields: ["cut","column","paste","tr"];
    "Order" => lines::order: ["sort","uniq","comm"];
    "Filter" => filters::run: ["grep","egrep","fgrep","sed","awk"];
    "Generate" => format::run: ["echo","printf","seq","expr","yes"];
    "Paths" => format::paths: ["basename","dirname","tee"];
    "Compare" => binary::compare: ["cmp","diff"];
    "Archive" => archive::run: ["tar"];
    "Bytes" => binary::run: ["od","xxd","hexdump","base64","cksum","strings"];
}

// A full output buffer is an error, never a truncated success. Keep appending
// cheap in loops and materialize the error once, when the caller takes it.
#[derive(Default)]
struct Out {
    data: String,
    full: bool,
}

impl Out {
    fn add(&mut self, s: &str) {
        if self.full {
            return;
        }
        if s.len() > LIMIT - self.data.len() {
            self.full = true;
        } else {
            self.data.push_str(s);
        }
    }
    fn ch(&mut self, c: char) {
        self.add(c.encode_utf8(&mut [0; 4]));
    }
    fn line(&mut self, s: &str) {
        self.add(s);
        self.ch('\n');
    }
    fn check(&self) -> Result<()> {
        if self.full {
            Err(TOO_BIG.into())
        } else {
            Ok(())
        }
    }
    fn finish(self) -> Result {
        self.check()?;
        Ok(self.data)
    }
}
impl fmt::Write for Out {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        self.add(s);
        Ok(())
    }
}

fn bytes(path: &str, stdin: &str) -> Result<Vec<u8>> {
    let b = if path == "-" {
        stdin.as_bytes().to_vec()
    } else {
        fs::read(path)?
    };
    if b.len() > LIMIT {
        Err(TOO_BIG.into())
    } else {
        Ok(b)
    }
}

fn utf8(b: Vec<u8>) -> Result {
    String::from_utf8(b).map_err(|_| "invalid UTF-8 text (try xxd)".into())
}
fn sources<'a>(files: &[&'a str]) -> Vec<&'a str> {
    if files.is_empty() {
        vec!["-"]
    } else {
        files.to_vec()
    }
}

fn text(files: &[&str], stdin: &str) -> Result {
    let mut out = Out::default();
    for f in sources(files) {
        if f == "-" {
            out.add(stdin)
        } else {
            out.add(&utf8(bytes(f, stdin)?)?)
        }
        out.check()?;
    }
    out.finish()
}

fn number(s: &str) -> Result<usize> {
    s.parse()
        .map_err(|_| format!("expected nonnegative number, got '{s}'"))
}
fn positive(s: &str) -> Result<usize> {
    match number(s)? {
        0 => Err("expected a positive number".into()),
        n => Ok(n),
    }
}

#[derive(Default)]
struct Opt<'a> {
    flags: String,
    values: Vec<(char, &'a str)>,
    free: Vec<&'a str>,
}
impl<'a> Opt<'a> {
    fn has(&self, c: char) -> bool {
        self.flags.contains(c)
    }
    fn val(&self, c: char) -> Option<&'a str> {
        self.values.iter().rev().find(|(k, _)| *k == c).map(|x| x.1)
    }
}
/// Short flags can be combined. Values use either "-n3" or "-n 3".
/// Stop at the first operand to allow negative strings in data positions.
fn opts<'a>(args: &[&'a str], flags: &str, valued: &str) -> Result<Opt<'a>> {
    let mut op = Opt::default();
    let mut it = args.iter().copied();
    while let Some(word) = it.next() {
        if word == "--" {
            break;
        }
        if word == "-" || !word.starts_with('-') {
            op.free.push(word);
            break;
        }
        let mut chars = word[1..].chars();
        while let Some(c) = chars.next() {
            op.flags.push(c);
            if valued.contains(c) {
                let v = if chars.as_str().is_empty() {
                    it.next().ok_or_else(|| format!("-{c} requires a value"))?
                } else {
                    chars.as_str()
                };
                op.values.push((c, v));
                break;
            }
            if !flags.contains(c) {
                return Err(format!("unsupported option -{c}"));
            }
        }
    }
    op.free.extend(it);
    Ok(op)
}
