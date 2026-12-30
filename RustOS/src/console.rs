use crate::{arch, fs, process::Scheduler, system};
use alloc::{collections::VecDeque, string::String, vec::Vec};
use spin::Mutex;
static QUEUE: Mutex<VecDeque<u8>> = Mutex::new(VecDeque::new());
pub fn queue(b: u8) {
    let mut q = QUEUE.lock();
    if q.len() < 8192 {
        q.push_back(b)
    }
}
pub fn get(s: &mut Scheduler) -> u8 {
    loop {
        if let Some(c) = QUEUE.lock().pop_front().or_else(arch::get) {
            return c;
        }
        s.step();
    }
}
fn redraw(prompt: &str, line: &str, at: usize) {
    print!("\r\x1b[2K{prompt}{line}");
    let count = line[at..].chars().count();
    if count > 0 {
        print!("\x1b[{count}D");
    }
}
fn complete(line: &mut String, at: &mut usize, prompt: &str) {
    let left = &line[..*at];
    let p = left.rsplit([' ', '\t', '|', ';']).next().unwrap_or("");
    let (base, stem) = p.rsplit_once('/').map_or((".", p), |(dir, n)| {
        (if dir.is_empty() { "/" } else { dir }, n)
    });
    let mut options: Vec<String> = if p == left && !p.contains('/') {
        system::all().into_iter().map(String::from).collect()
    } else {
        fs::list(base).unwrap_or_default()
    };
    options.retain(|n| n.starts_with(stem));
    if options.len() == 1 {
        let rest = &options[0][stem.len()..];
        let suffix = if fs::is_dir(&alloc::format!("{base}/{}", options[0])) {
            "/"
        } else {
            " "
        };
        if line.len() + rest.len() + 1 < 4096 {
            line.insert_str(*at, rest);
            *at += rest.len();
            line.insert_str(*at, suffix);
            *at += 1;
        }
    } else if !options.is_empty() {
        println!("\n{}", options[..options.len().min(96)].join("  "));
    }
    redraw(prompt, line, *at);
}
pub enum Line {
    Text(String),
    Cancel,
    End,
}
pub fn readline(s: &mut Scheduler, prompt: &str, history: &VecDeque<String>) -> Line {
    let mut line = String::new();
    let mut at = 0;
    let mut h = history.len();
    let mut draft = String::new();
    print!("{prompt}");
    loop {
        let c = get(s);
        match c {
            b'\r' | b'\n' => {
                println!();
                return Line::Text(line);
            }
            3 => {
                println!("^C");
                return Line::Cancel;
            }
            4 if line.is_empty() => {
                println!();
                return Line::End;
            }
            1 => at = 0,
            5 => at = line.len(),
            21 => {
                line.drain(..at);
                at = 0;
            }
            11 => line.truncate(at),
            12 => print!("\x1b[2J\x1b[H"),
            9 => {
                complete(&mut line, &mut at, prompt);
                continue;
            }
            127 | 8 if at > 0 => {
                at = line[..at].char_indices().next_back().unwrap().0;
                line.remove(at);
            }
            27 => {
                if get(s) != b'[' {
                    continue;
                }
                match get(s) {
                    b'A' if h > 0 => {
                        if h == history.len() {
                            draft = line.clone()
                        }
                        h -= 1;
                        line = history[h].clone();
                        at = line.len();
                    }
                    b'B' if h < history.len() => {
                        h += 1;
                        line = history.get(h).unwrap_or(&draft).clone();
                        at = line.len();
                    }
                    b'C' if at < line.len() => at += line[at..].chars().next().unwrap().len_utf8(),
                    b'D' if at > 0 => at = line[..at].char_indices().next_back().unwrap().0,
                    b'H' => at = 0,
                    b'F' => at = line.len(),
                    b'3' if get(s) == b'~' && at < line.len() => {
                        line.remove(at);
                    }
                    _ => continue,
                }
            }
            32..=126 | 194..=244 if line.len() < 4092 => {
                let mut bytes = [c; 4];
                let n = match c {
                    0..128 => 1,
                    194..224 => 2,
                    224..240 => 3,
                    _ => 4,
                };
                for b in &mut bytes[1..n] {
                    *b = get(s);
                }
                let Ok(text) = core::str::from_utf8(&bytes[..n]) else {
                    continue;
                };
                let end = at == line.len();
                line.insert_str(at, text);
                at += n;
                if end {
                    print!("{text}");
                    continue;
                }
            }
            _ => continue,
        }
        redraw(prompt, &line, at)
    }
}
