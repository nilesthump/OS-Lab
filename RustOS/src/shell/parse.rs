//! Lexer separates syntax from expanded strings. Data in an environment
//! variable can never turn into an operator or an extra command.
use super::*;
#[derive(Debug, PartialEq)]
pub enum Token {
    Word(String, bool),
    Op(char),
}
use Token::*;
pub fn lex(src: &str) -> Result<Vec<Token>> {
    let mut out = Vec::new();
    let mut word = String::new();
    let mut it = src.chars().peekable();
    let (mut quote, mut started, mut glob) = ('\0', false, false);
    while let Some(ch) = it.next() {
        if ch == '\\' && quote != '\'' {
            let next = it.next().ok_or("trailing escape")?;
            if quote == '"' && !matches!(next, '$' | '"' | '\\') {
                word.push('\\');
            }
            if next == '$' {
                word.push('\x01')
            } else {
                word.push(next)
            }
            started = true;
        } else if quote != '\0' {
            if ch == quote {
                quote = '\0';
            } else if ch == '$' && quote == '\'' {
                word.push('\x01')
            } else {
                word.push(ch);
            }
        } else if ch == '\'' || ch == '"' {
            quote = ch;
            started = true;
        } else if ch == '#' && !started {
            break;
        } else if ch.is_whitespace() || "|&;<>".contains(ch) {
            if started {
                out.push(Word(core::mem::take(&mut word), glob));
                started = false;
                glob = false;
            }
            if !ch.is_whitespace() {
                let op = if matches!(ch, '>' | '|' | '&') && it.peek() == Some(&ch) {
                    it.next();
                    match ch {
                        '>' => '+',
                        '|' => 'O',
                        _ => 'A',
                    }
                } else {
                    ch
                };
                out.push(Op(op));
            }
        } else {
            if !started && ch == '~' && it.peek().is_none_or(|c| *c == '/' || c.is_whitespace()) {
                word.push_str(system::home())
            } else {
                word.push(ch);
            }
            glob |= ch == '*' || ch == '?';
            started = true;
        }
    }
    if quote != '\0' {
        return Err("unclosed quote".into());
    }
    if started {
        out.push(Word(word, glob));
    }
    Ok(out)
}
pub fn expand(raw: &str, sh: &Shell) -> Result<String> {
    let mut s = String::new();
    let mut chars = raw.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\x01' {
            s.push('$');
            continue;
        }
        if c != '$' {
            s.push(c);
            continue;
        }
        let key = match chars.peek() {
            Some('{') => {
                chars.next();
                let k: String = chars.by_ref().take_while(|&ch| ch != '}').collect();
                k
            }
            Some('?' | '!' | '$') => chars.next().unwrap().to_string(),
            Some(ch) if ch.is_ascii_alphanumeric() || *ch == '_' => {
                let mut k = String::new();
                while chars
                    .peek()
                    .is_some_and(|ch| ch.is_ascii_alphanumeric() || *ch == '_')
                {
                    k.push(chars.next().unwrap());
                }
                k
            }
            _ => {
                s.push('$');
                continue;
            }
        };
        match key.as_str() {
            "?" => s.push_str(&sh.status.to_string()),
            "!" => s.push_str(&sh.last_pid.to_string()),
            "$" => s.push('1'),
            "PWD" => s.push_str(&fs::cwd()),
            _ => {
                if let Some(v) = sh.env.get(&key) {
                    s.push_str(v)
                }
            }
        }
        if s.len() > 65536 {
            return Err("expansion too large".into());
        }
    }
    Ok(s)
}
fn matches(pattern: &str, name: &str) -> bool {
    let p: Vec<_> = pattern.chars().collect();
    let mut state = vec![false; p.len() + 1];
    state[0] = true;
    for (i, &ch) in p.iter().enumerate() {
        state[i + 1] = state[i] && ch == '*';
    }
    for c in name.chars() {
        let mut prev = state[0];
        state[0] = false;
        for (i, &ch) in p.iter().enumerate() {
            let old = state[i + 1];
            state[i + 1] = if ch == '*' {
                old || state[i]
            } else {
                prev && (ch == '?' || ch == c)
            };
            prev = old;
        }
    }
    state[p.len()]
}
pub fn glob(s: String) -> Vec<String> {
    let (dir, pat) = s.rsplit_once('/').map_or((".", s.as_str()), |(d, n)| {
        (if d.is_empty() { "/" } else { d }, n)
    });
    if pat.len() > 256 {
        return vec![s];
    }
    let mut out = Vec::new();
    for name in fs::list(dir).unwrap_or_default() {
        if name.starts_with('.') && !pat.starts_with('.') || !matches(pat, &name) {
            continue;
        }
        out.push(if dir == "." {
            name
        } else {
            format!("{}/{}", dir.trim_end_matches('/'), name)
        });
    }
    if out.is_empty() {
        out.push(s)
    }
    out
}
