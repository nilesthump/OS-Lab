//! Structured shell scripts. Parse control flow before running any command.
//! Only selected branches and current loop iterations expand their words.
use super::*;

type Block<'a> = Vec<Statement<'a>>;
enum Statement<'a> {
    Simple(&'a [Token]),
    Assign(&'a [Token]),
    If(Vec<(Block<'a>, Block<'a>)>, Block<'a>),
    While {
        until: bool,
        condition: Block<'a>,
        body: Block<'a>,
    },
    For {
        key: &'a str,
        words: &'a [Token],
        body: Block<'a>,
    },
    Break,
    Continue,
    Noop,
}

fn assignment(t: &Token) -> Option<(&str, &str)> {
    let Word(raw, _) = t else { return None };
    raw.split_once('=').filter(|(k, _)| builtin::valid_key(k))
}

struct Parser<'a> {
    rest: &'a [Token],
    loops: usize,
}

impl<'a> Parser<'a> {
    fn first(&self) -> Option<&'a str> {
        match self.rest.first() {
            Some(Word(name, _)) => Some(name),
            _ => None,
        }
    }

    fn pop(&mut self) {
        self.rest = &self.rest[1..];
    }

    fn expect(&mut self, keyword: &str) -> Result<()> {
        if self.first() != Some(keyword) {
            return Err(format!("expected {keyword}"));
        }
        self.pop();
        Ok(())
    }

    fn separator(&mut self) -> Result<()> {
        if self.rest.first() == Some(&Op(';')) {
            self.pop();
        } else if !self.rest.is_empty() {
            return Err("expected command separator".into());
        }
        Ok(())
    }

    fn simple(&mut self) -> &'a [Token] {
        let n = self
            .rest
            .iter()
            .position(|t| *t == Op(';'))
            .unwrap_or(self.rest.len());
        let (line, rest) = self.rest.split_at(n);
        self.rest = rest;
        line
    }

    fn loop_body(&mut self, depth: usize) -> Result<Block<'a>> {
        self.expect("do")?;
        self.loops += 1;
        let body = self.block(depth + 1, &["done"])?;
        self.loops -= 1;
        self.expect("done")?;
        Ok(body)
    }

    fn block(&mut self, depth: usize, stop: &[&str]) -> Result<Block<'a>> {
        if depth > 16 {
            return Err("compound command depth limit".into());
        }
        let mut list = Vec::new();
        if depth > 0 && self.rest.first() == Some(&Op(';')) {
            self.pop();
        }
        while !self.rest.is_empty() && !self.first().is_some_and(|w| stop.contains(&w)) {
            let stmt = match self.first() {
                Some("if") => {
                    let mut branches = Vec::new();
                    loop {
                        self.pop(); // if or elif
                        let test = self.block(depth + 1, &["then"])?;
                        self.expect("then")?;
                        let body = self.block(depth + 1, &["elif", "else", "fi"])?;
                        branches.push((test, body));
                        if self.first() != Some("elif") {
                            break;
                        }
                    }
                    let other = if self.first() == Some("else") {
                        self.pop();
                        self.block(depth + 1, &["fi"])?
                    } else {
                        Vec::new()
                    };
                    self.expect("fi")?;
                    Statement::If(branches, other)
                }
                Some("while" | "until") => {
                    let until = self.first() == Some("until");
                    self.pop();
                    let condition = self.block(depth + 1, &["do"])?;
                    let body = self.loop_body(depth)?;
                    Statement::While {
                        until,
                        condition,
                        body,
                    }
                }
                Some("for") => {
                    self.pop();
                    let key = self
                        .first()
                        .filter(|s| builtin::valid_key(s))
                        .ok_or("expected loop variable")?;
                    self.pop();
                    self.expect("in")?;
                    let words = self.simple();
                    if words.iter().any(|t| matches!(t, Op(_))) {
                        return Err("expected for word list".into());
                    }
                    self.separator()?;
                    let body = self.loop_body(depth)?;
                    Statement::For { key, words, body }
                }
                Some("do" | "done" | "then" | "elif" | "else" | "fi") => {
                    return Err("unexpected shell keyword".into());
                }
                _ => {
                    let tokens = self.simple();
                    match tokens {
                        [] => return Err("missing command".into()),
                        [Word(w, _)] if w == "break" || w == "continue" => {
                            if self.loops == 0 {
                                return Err(format!("{w} outside loop"));
                            }
                            if w == "break" {
                                Statement::Break
                            } else {
                                Statement::Continue
                            }
                        }
                        [Word(w, _)] if w == ":" => Statement::Noop,
                        line if line.iter().all(|t| assignment(t).is_some()) => {
                            Statement::Assign(line)
                        }
                        _ => Statement::Simple(tokens),
                    }
                }
            };
            self.separator()?;
            list.push(stmt);
        }
        if depth > 0 && list.is_empty() {
            return Err("empty condition or body".into());
        }
        Ok(list)
    }
}

fn set(sh: &mut Shell, key: &str, value: String) -> Result<()> {
    if value.len() > 4096 || sh.env.len() >= 128 && !sh.env.contains_key(key) {
        return Err("shell variable limit".into());
    }
    sh.env.insert(key.into(), value);
    Ok(())
}

fn items(sh: &mut Shell, words: &[Token]) -> Result<Vec<String>> {
    let mut values = Vec::new();
    let mut size = 0;
    for t in words {
        let Word(raw, wildcard) = t else {
            return Err("expected word".into());
        };
        let expanded = parse::expand(raw, sh)?;
        let start = values.len();
        if *wildcard && (expanded.contains('*') || expanded.contains('?')) {
            values.extend(parse::glob(expanded));
        } else if raw.starts_with('$') {
            values.extend(expanded.split_ascii_whitespace().map(String::from));
        } else {
            values.push(expanded);
        }
        size += values[start..].iter().map(String::len).sum::<usize>();
        if size > 256 * 1024 || values.len() > 4096 {
            return Err("too many loop values".into());
        }
    }
    Ok(values)
}

#[derive(PartialEq)]
enum Flow {
    Next,
    Break,
    Continue,
}

fn run(sh: &mut Shell, list: &[Statement<'_>], output: &mut String) -> Result<Flow> {
    for statement in list {
        sh.steps_left = sh.steps_left.checked_sub(1).ok_or("script step limit")?;
        if sh.depth > 1 || sh.steps_left.is_multiple_of(32) {
            sh.jobs.step();
        }
        match statement {
            Statement::Simple(tokens) => output.push_str(&sh.sequence(tokens)?),
            Statement::Assign(words) => {
                for word in *words {
                    let (key, raw) = assignment(word).ok_or("invalid assignment")?;
                    let value = parse::expand(raw, sh)?;
                    set(sh, key, value)?;
                }
                sh.status = 0;
            }
            Statement::If(branches, other) => {
                let mut chosen = other;
                for (test, body) in branches {
                    let action = run(sh, test, output)?;
                    if action != Flow::Next {
                        return Ok(action);
                    }
                    if sh.status == 0 {
                        chosen = body;
                        break;
                    }
                }
                if chosen.is_empty() {
                    sh.status = 0;
                }
                let action = run(sh, chosen, output)?;
                if action != Flow::Next {
                    return Ok(action);
                }
            }
            Statement::While {
                until,
                condition,
                body,
            } => {
                let mut last = 0;
                loop {
                    let action = run(sh, condition, output)?;
                    if action != Flow::Next {
                        return Ok(action);
                    }
                    if (sh.status == 0) == *until {
                        break;
                    }
                    let action = run(sh, body, output)?;
                    last = sh.status;
                    if action == Flow::Break {
                        break;
                    }
                }
                sh.status = last;
            }
            Statement::For { key, words, body } => {
                let values = items(sh, words)?;
                sh.status = 0;
                for value in values {
                    set(sh, key, value)?;
                    if run(sh, body, output)? == Flow::Break {
                        break;
                    }
                }
            }
            Statement::Break | Statement::Continue => {
                sh.status = 0;
                return Ok(if matches!(statement, Statement::Break) {
                    Flow::Break
                } else {
                    Flow::Continue
                });
            }
            Statement::Noop => sh.status = 0,
        }
        if output.len() > 1024 * 1024 {
            return Err("script output limit".into());
        }
    }
    Ok(Flow::Next)
}

pub(super) fn execute(sh: &mut Shell, src: &str) -> Result {
    if sh.depth == 1 {
        sh.steps_left = 8192;
    }
    let tokens = parse::lex(src)?;
    let program = Parser {
        rest: &tokens,
        loops: 0,
    }
    .block(0, &[])?;
    let mut output = String::new();
    run(sh, &program, &mut output)?;
    Ok(output)
}

// Keep the session's variable bindings, directory and mask across $(...).
// File operations and jobs still belong to the running operating system.
pub(super) fn substitute(sh: &mut Shell, src: &str) -> Result {
    let (env, aliases) = (sh.env.clone(), sh.aliases.clone());
    let (status, last) = (sh.status, sh.last_pid);
    let cwd = fs::cwd();
    let mask = fs::command(&["umask"], "").ok_or("umask unavailable")??;
    let result = sh.eval(src);
    sh.env = env;
    sh.aliases = aliases;
    sh.status = status;
    sh.last_pid = last;
    fs::command(&["umask", mask.trim()], "").ok_or("umask unavailable")??;
    if fs::cwd() != cwd {
        fs::command(&["cd", &cwd], "").ok_or("cd unavailable")??;
    }
    result
}
