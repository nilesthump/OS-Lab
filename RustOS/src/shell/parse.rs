//! The lexer marks literal dollars and quoted tokens. Expansion results
//! are data, never parsed as shell operators or script keywords.
use super::*;
use core::{iter::Peekable, str::Chars};
#[derive(Debug, PartialEq)]
pub enum Token {
    Word(String, bool),
    Op(char),
}
use Token::*;

const LITERAL_DOLLAR: char = '\x01';
const QUOTED: char = '\x02';

// Read through the matching closing parenthesis. Nested substitutions have
// their own quoting context, including those inside a double-quoted string.
fn parenthetic(it: &mut Peekable<Chars<'_>>) -> Result {
    let mut outer = Vec::new();
    let mut quote = '\0';
    let mut body = String::new();
    while let Some(c) = it.next() {
        if c == '\\' && quote != '\'' {
            body.push(c);
            body.push(it.next().ok_or("trailing escape")?);
            continue;
        }
        let sub = c == '$' && quote != '\'' && it.peek() == Some(&'(');
        if sub || (c == '(' && quote == '\0') {
            if outer.len() == 32 {
                return Err("substitution depth limit".into());
            }
            outer.push(quote);
            quote = '\0';
            if sub {
                it.next();
                body.push('$');
            }
            body.push('(');
            continue;
        }
        if quote == '\0' && c == ')' {
            if let Some(previous) = outer.pop() {
                quote = previous;
            } else {
                return Ok(body);
            }
        } else if quote == '\0' && matches!(c, '\'' | '"') {
            quote = c;
        } else if c == quote {
            quote = '\0';
        }
        body.push(c);
    }
    Err("unclosed substitution".into())
}

pub fn lex(src: &str) -> Result<Vec<Token>> {
    if src.contains(['\0', LITERAL_DOLLAR, QUOTED]) {
        return Err("invalid control character".into());
    }
    let mut out = Vec::new();
    let mut word = String::new();
    let mut it = src.chars().peekable();
    let (mut quote, mut started, mut glob) = ('\0', false, false);
    while let Some(mut ch) = it.next() {
        if ch == '#' && !started {
            if !it.by_ref().any(|c| c == '\n') {
                break;
            }
            ch = '\n';
        }
        if ch == '$' && quote != '\'' && it.peek() == Some(&'(') {
            it.next();
            word.push_str("$(");
            word.push_str(&parenthetic(&mut it)?);
            word.push(')');
            started = true;
        } else if ch == '\\' && quote != '\'' {
            let next = it.next().ok_or("trailing escape")?;
            if next == '\n' {
                continue;
            }
            if quote == '"' && !matches!(next, '$' | '"' | '\\') {
                word.push('\\');
            }
            if !started {
                word.push(QUOTED);
            }
            word.push(if next == '$' { LITERAL_DOLLAR } else { next });
            started = true;
        } else if quote != '\0' {
            if ch == quote {
                quote = '\0';
            } else if ch == '$' && quote == '\'' {
                word.push(LITERAL_DOLLAR)
            } else {
                word.push(ch);
            }
        } else if ch == '\'' || ch == '"' {
            if !started {
                word.push(QUOTED);
            }
            quote = ch;
            started = true;
        } else if ch.is_whitespace() || "|&;<>".contains(ch) {
            if started {
                out.push(Word(core::mem::take(&mut word), glob));
                started = false;
                glob = false;
            }
            if ch == '\n' && matches!(out.last(), Some(Word(..) | Op('&'))) {
                out.push(Op(';'));
            } else if !ch.is_whitespace() {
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

pub fn expand(raw: &str, sh: &mut Shell) -> Result {
    let mut s = String::new();
    let mut chars = raw.chars().peekable();
    while let Some(c) = chars.next() {
        if s.len() > 65536 {
            return Err("expansion too large".into());
        }
        if c == QUOTED {
            continue;
        }
        if c != '$' {
            s.push(if c == LITERAL_DOLLAR { '$' } else { c });
            continue;
        }
        let key = match chars.peek() {
            Some('(') => {
                chars.next();
                let sub = parenthetic(&mut chars)?;
                if let Some(expr) = sub.strip_prefix('(').and_then(|e| e.strip_suffix(')')) {
                    s.push_str(&arithmetic(&expand(expr, sh)?, sh)?.to_string());
                } else {
                    let capture = script::substitute(sh, &sub)?;
                    s.push_str(capture.trim_end_matches('\n'));
                }
                continue;
            }
            Some('{') => {
                chars.next();
                let mut k = String::new();
                loop {
                    match chars.next().ok_or("unclosed parameter expansion")? {
                        '}' => break,
                        ch => k.push(ch),
                    }
                }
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
    }
    if s.len() > 65536 {
        return Err("expansion too large".into());
    }
    Ok(s)
}

// Signed decimal expressions with C-style operator precedence. Variable
// values are read as integers, never reinterpreted as more expressions.
fn arithmetic(text: &str, sh: &Shell) -> Result<i64> {
    let mut rest = text.trim();
    let value = expression(&mut rest, sh, 0, 0)?;
    if !rest.trim().is_empty() {
        return Err("invalid arithmetic expression".into());
    }
    Ok(value)
}

fn expression(rest: &mut &str, sh: &Shell, min: u8, depth: u8) -> Result<i64> {
    if depth > 32 {
        return Err("arithmetic depth limit".into());
    }
    let s = rest.trim_start();
    let first = s.as_bytes().first().ok_or("expected number")?;
    let mut left = match first {
        b'(' => {
            *rest = &s[1..];
            let n = expression(rest, sh, 0, depth + 1)?;
            *rest = rest.trim_start().strip_prefix(')').ok_or("missing )")?;
            n
        }
        b'-' | b'+' | b'!' | b'~' => {
            *rest = &s[1..];
            let n = expression(rest, sh, 9, depth + 1)?;
            match first {
                b'-' => n.checked_neg().ok_or("arithmetic overflow")?,
                b'!' => i64::from(n == 0),
                b'~' => !n,
                _ => n,
            }
        }
        _ => {
            let end = s
                .bytes()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == b'_')
                .count();
            if end == 0 {
                return Err("expected number".into());
            }
            *rest = &s[end..];
            let name = &s[..end];
            let value = if first.is_ascii_digit() {
                name
            } else {
                sh.env.get(name).map_or("0", String::as_str)
            };
            value.parse::<i64>().map_err(|_| "invalid integer")?
        }
    };
    loop {
        let s = rest.trim_start();
        let (op, precedence) = match s.as_bytes() {
            [b'|', ..] => ("|", 1),
            [b'^', ..] => ("^", 2),
            [b'&', ..] => ("&", 3),
            [b'=', b'=', ..] => ("==", 4),
            [b'!', b'=', ..] => ("!=", 4),
            [b'<', b'=', ..] => ("<=", 5),
            [b'>', b'=', ..] => (">=", 5),
            [b'<', b'<', ..] => ("<<", 6),
            [b'>', b'>', ..] => (">>", 6),
            [b'<', ..] => ("<", 5),
            [b'>', ..] => (">", 5),
            [b'+', ..] => ("+", 7),
            [b'-', ..] => ("-", 7),
            [b'*', ..] => ("*", 8),
            [b'/', ..] => ("/", 8),
            [b'%', ..] => ("%", 8),
            _ => break,
        };
        if precedence < min {
            break;
        }
        *rest = &s[op.len()..];
        let right = expression(rest, sh, precedence + 1, depth + 1)?;
        left = match op {
            "+" => left.checked_add(right),
            "-" => left.checked_sub(right),
            "*" => left.checked_mul(right),
            "/" | "%" if right == 0 => return Err("division by zero".into()),
            "/" => left.checked_div(right),
            "%" => left.checked_rem(right),
            "<<" => u32::try_from(right).ok().and_then(|r| left.checked_shl(r)),
            ">>" => u32::try_from(right).ok().and_then(|r| left.checked_shr(r)),
            "&" => Some(left & right),
            "^" => Some(left ^ right),
            "|" => Some(left | right),
            "==" => Some(i64::from(left == right)),
            "!=" => Some(i64::from(left != right)),
            "<" => Some(i64::from(left < right)),
            ">" => Some(i64::from(left > right)),
            "<=" => Some(i64::from(left <= right)),
            ">=" => Some(i64::from(left >= right)),
            _ => unreachable!(),
        }
        .ok_or("arithmetic overflow")?;
    }
    Ok(left)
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
