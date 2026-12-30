mod builtin;
mod parse;
mod script;
use crate::{
    arch,
    console::{self, Line},
    fs, identity, net,
    process::{self, Scheduler},
    system, tools,
};
use alloc::{
    collections::{BTreeMap, VecDeque},
    format,
    string::{String, ToString},
    vec,
    vec::Vec,
};
use core::fmt::Write;
use parse::Token::{self, Op, Word};

type Result<T = String> = core::result::Result<T, String>;
pub use builtin::BUILTINS;
pub struct Shell {
    jobs: Scheduler,
    history: VecDeque<String>,
    env: BTreeMap<String, String>,
    aliases: BTreeMap<String, String>,
    status: usize,
    last_pid: usize,
    depth: usize,
    steps_left: usize,
}
pub fn run() -> ! {
    let mut sh = Shell {
        jobs: Scheduler::new(),
        history: VecDeque::new(),
        env: BTreeMap::new(),
        aliases: BTreeMap::new(),
        status: 0,
        last_pid: 0,
        depth: 0,
        steps_left: 0,
    };
    sh.environment();
    println!(
        "{} commands   help / man / commands   Ctrl+D to exit",
        system::all().len()
    );
    loop {
        let prompt = format!(
            "{}@rustos:{}{} ",
            identity::name(identity::uid()),
            fs::cwd(),
            if identity::uid() == 0 { '#' } else { '$' }
        );
        let text = match console::readline(&mut sh.jobs, &prompt, &sh.history) {
            Line::Text(t) => t,
            Line::Cancel => {
                sh.status = 130;
                continue;
            }
            Line::End => "exit".into(),
        };
        if text.trim().is_empty() {
            continue;
        }
        if sh.history.len() >= 100 {
            sh.history.pop_front();
        }
        sh.history.push_back(text.clone());
        match sh.eval(&text) {
            Ok(out) => {
                print!("{out}");
                if !out.is_empty() && !out.ends_with('\n') {
                    println!();
                }
            }
            Err(e) => {
                sh.status = 2;
                println!("sh: {e}");
            }
        }
    }
}
impl Shell {
    fn environment(&mut self) {
        self.env.clear();
        self.aliases.clear();
        for (key, value) in [
            ("PATH", "/bin:/usr/bin"),
            ("HOME", system::home()),
            ("SHELL", "/bin/sh"),
            ("HOSTNAME", "rustos"),
            ("TERM", "vt100"),
        ] {
            self.env.insert(key.into(), value.into());
        }
        self.env
            .insert("USER".into(), identity::name(identity::uid()));
    }
    fn eval(&mut self, src: &str) -> Result {
        if self.depth >= 8 || src.len() > 65536 {
            return Err("script depth or line limit exceeded".into());
        }
        self.depth += 1;
        let res = script::execute(self, src);
        self.depth -= 1;
        res
    }
    fn sequence(&mut self, tokens: &[Token]) -> Result {
        let mut out = String::new();
        let mut start = 0;
        let mut run = true;
        for i in 0..=tokens.len() {
            if i < tokens.len() && !matches!(tokens[i], Op(';' | 'O' | 'A' | '&')) {
                continue;
            }
            if start == i {
                if i < tokens.len() || matches!(tokens.last(), Some(Op('O' | 'A'))) {
                    return Err("missing command".into());
                }
                break;
            }
            if run {
                let bg = tokens.get(i) == Some(&Op('&'));
                let mut input = String::new();
                let mut ok = true;
                for stage in tokens[start..i].split(|t| *t == Op('|')) {
                    if stage.is_empty() {
                        return Err("missing pipeline command".into());
                    }
                    match self.stage(stage, &input, bg) {
                        Ok(s) => {
                            input = s;
                            self.status = 0;
                        }
                        Err(e) => {
                            self.status = if self.status == 0 { 1 } else { self.status };
                            if !e.is_empty() {
                                println!("{e}");
                            }
                            ok = false;
                            break;
                        }
                    }
                }
                if ok {
                    out.push_str(&input);
                }
                if out.len() > 1024 * 1024 {
                    return Err("shell output limit".into());
                }
            }
            run = match tokens.get(i) {
                Some(Op('A')) => self.status == 0,
                Some(Op('O')) => self.status != 0,
                _ => true,
            };
            start = i + 1;
        }
        Ok(out)
    }
    fn stage(&mut self, tokens: &[Token], input: &str, bg: bool) -> Result {
        let mut args = Vec::<String>::new();
        let mut input_file = None;
        let mut dest = None;
        let mut iter = tokens.iter();
        let mut total = 0;
        while let Some(token) = iter.next() {
            match token {
                Word(raw, wild) => {
                    let s = parse::expand(raw, self)?;
                    let values = if *wild && (s.contains('*') || s.contains('?')) {
                        parse::glob(s)
                    } else {
                        vec![s]
                    };
                    total += values.iter().map(String::len).sum::<usize>();
                    if total > 256 * 1024 || args.len() + values.len() > 4096 {
                        return Err("too many arguments".into());
                    }
                    args.extend(values);
                }
                Op(op) => {
                    let Some(Word(path, _)) = iter.next() else {
                        return Err("missing redirection path".into());
                    };
                    let path = parse::expand(path, self)?;
                    match op {
                        '<' => {
                            input_file = Some(
                                String::from_utf8(fs::read(&path)?)
                                    .map_err(|_| "input is not UTF-8")?,
                            )
                        }
                        '>' | '+' => dest = Some((path, *op == '+')),
                        _ => return Err("unexpected operator".into()),
                    }
                }
            }
        }
        self.status = 0;
        if args.is_empty() {
            return Err("missing command".into());
        }
        if let Some(body) = self.aliases.get(&args[0]).cloned() {
            let mut words = Vec::new();
            for t in parse::lex(&body)? {
                if let Word(s, _) = t {
                    words.push(parse::expand(&s, self)?)
                } else {
                    return Err("aliases accept words only".into());
                }
            }
            if words.is_empty() {
                return Err("empty alias".into());
            }
            args.splice(..1, words);
        }
        let argv: Vec<_> = args.iter().map(String::as_str).collect();
        if bg && dest.is_some() {
            return Err("background redirection is unsupported".into());
        }
        let out = self.dispatch(&argv, input_file.as_deref().unwrap_or(input), bg)?;
        if let Some((path, append)) = dest {
            fs::write(&path, out.as_bytes(), append)?;
            return Ok(String::new());
        }
        Ok(out)
    }
    fn dispatch(&mut self, args: &[&str], input: &str, bg: bool) -> Result {
        let mut a = args;
        let timed = a.first() == Some(&"time");
        if timed {
            a = &a[1..]
        }
        let start = arch::time();
        let mut limit = None;
        let mut nice = None;
        if let ["timeout", secs, rest @ ..] = a {
            limit = Some(
                secs.parse::<u64>()
                    .map_err(|_| "invalid timeout")?
                    .saturating_mul(1000),
            );
            a = rest;
        }
        if let ["nice", "-n", n, rest @ ..] = a {
            nice = Some(priority(n)?);
            a = rest;
        }
        let force = matches!(a.first(), Some(&"run" | &"exec"));
        if force {
            a = &a[1..];
        }
        let name = *a.first().ok_or("missing command")?;
        let mut result = if force
            || process::APPS.contains(&name)
            || name.starts_with('/')
            || name.starts_with("./")
            || name.starts_with("../")
        {
            if name == "sleep" && (a.len() != 2 || a[1].parse::<u64>().is_err()) {
                return Err("usage: sleep SECONDS".into());
            }
            if bg && limit.is_some() {
                return Err("timeout requires foreground process".into());
            }
            let pid = self.jobs.spawn(&a.join(" "), input)?;
            if let Some(n) = nice {
                self.jobs.renice(pid, n)?;
            }
            if bg {
                self.last_pid = pid;
                format!("[{pid}] {name}\n")
            } else {
                self.wait(pid, limit)?
            }
        } else if bg || limit.is_some() || nice.is_some() {
            return Err("use a user program (help proc)".into());
        } else if let Some(r) = fs::command(a, input)
            .or_else(|| tools::command(a, input))
            .or_else(|| net::command(a, input))
        {
            r?
        } else {
            self.builtin(a, input)?
        };
        if timed {
            let _ = writeln!(result, "elapsed {} us", arch::micros(arch::time() - start));
        }
        Ok(result)
    }
    fn wait(&mut self, pid: usize, limit: Option<u64>) -> Result {
        let (code, out) = self.jobs.wait(pid, limit)?;
        if code == 0 {
            return Ok(out);
        }
        if code == 148 {
            self.last_pid = pid;
        }
        self.status = code;
        print!("{out}");
        Err(format!(
            "[{pid}] {}",
            match code {
                148 => "stopped".into(),
                124 => "timed out".into(),
                _ => format!("exit {code}"),
            }
        ))
    }
}
fn priority(s: &str) -> Result<i32> {
    let n = s.parse::<i32>().map_err(|_| "invalid priority")?;
    if !(-20..=19).contains(&n) || n < 0 && identity::uid() != 0 {
        return Err("priority outside permitted range".into());
    }
    Ok(n)
}
