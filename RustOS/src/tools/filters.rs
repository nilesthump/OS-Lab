use super::pattern::{Pattern, WORK};
use super::*;

pub(super) fn run(name: &str, args: &[&str], input: &str) -> Result {
    match name {
        "awk" => awk(args, input),
        "sed" => sed(args, input),
        _ => grep(name, args, input),
    }
}

fn grep(name: &str, args: &[&str], input: &str) -> Result {
    let op = opts(args, "ivnclhqHwxEFo", "em")?;
    let mut files = &op.free[..];
    let mut patterns = Vec::new();
    for (_, s) in op.values.iter().filter(|(k, _)| *k == 'e') {
        patterns.push(*s);
    }
    if patterns.is_empty() {
        let (&p, rest) = files
            .split_first()
            .ok_or("usage: grep [OPTIONS] PATTERN [FILE ...]")?;
        patterns.push(p);
        files = rest;
    }
    if patterns.len() > 1 && op.has('o') {
        return Err("use one pattern with -o".into());
    }
    let patterns = patterns
        .into_iter()
        .map(|p| {
            Pattern::new(
                p,
                name == "fgrep" || op.has('F'),
                op.has('i'),
                name == "egrep" || op.has('E'),
            )
        })
        .collect::<Result<Vec<_>>>()?;
    let mut budget = WORK;
    let mut total = 0;
    let prefix = op.has('H') || files.len() > 1 && !op.has('h');
    let max = op.val('m').map(number).transpose()?.unwrap_or(usize::MAX);
    let mut out = Out::default();
    let mut any = false;
    for f in sources(files) {
        let source = utf8(bytes(f, input)?)?;
        total += source.len();
        if total > LIMIT {
            return Err(TOO_BIG.into());
        }
        let mut count = 0;
        for (i, line) in source.lines().enumerate() {
            if count == max {
                break;
            }
            let mut hits = Vec::new();
            for p in &patterns {
                hits = p.matches(line, op.has('w'), op.has('x'), op.has('o'), &mut budget)?;
                if !hits.is_empty() {
                    break;
                }
            }
            if hits.is_empty() != op.has('v') {
                continue;
            }
            any = true;
            count += 1;
            if op.has('q') {
                return Ok(String::new());
            }
            if op.has('l') {
                out.line(f);
                break;
            }
            if op.has('c') {
                continue;
            }
            let mut print = |s: &str| -> Result<()> {
                if prefix {
                    let _ = write!(out, "{f}:");
                }
                if op.has('n') {
                    let _ = write!(out, "{}:", i + 1);
                }
                out.line(s);
                out.check()
            };
            if op.has('o') {
                for (a, b) in hits {
                    if a != b {
                        print(&line[a..b])?;
                    }
                }
            } else {
                print(line)?;
            }
        }
        if op.has('c') && !op.has('q') && !op.has('l') {
            if prefix {
                let _ = write!(out, "{f}:");
            }
            let _ = writeln!(out, "{count}");
        }
    }
    if !any && !op.has('c') {
        return Err(String::new());
    }
    out.finish()
}

fn part(s: &str, delimiter: char) -> Result<(String, &str)> {
    let mut out = String::new();
    let mut it = s.chars();
    while let Some(c) = it.next() {
        if c == delimiter {
            return Ok((out, it.as_str()));
        }
        if c == '\\' {
            let ch = it.next().ok_or("trailing escape")?;
            if ch != delimiter {
                out.push('\\');
            }
            out.push(ch);
        } else {
            out.push(c);
        }
    }
    Err("unterminated expression".into())
}

fn replace(out: &mut Out, replace: &str, matched: &str) -> Result<()> {
    let mut it = replace.chars();
    while let Some(c) = it.next() {
        match c {
            '&' => out.add(matched),
            '\\' => out.ch(match it.next().ok_or("trailing escape")? {
                'n' => '\n',
                't' => '\t',
                c => c,
            }),
            _ => out.ch(c),
        }
        out.check()?;
    }
    Ok(())
}

enum Address {
    All,
    Numeric(usize, usize),
    Last,
    Match(Pattern),
}
fn address(cmd: &str, extended: bool) -> Result<(Address, &str)> {
    if let Some(s) = cmd.strip_prefix('/') {
        let (re, rest) = part(s, '/')?;
        return Ok((
            Address::Match(Pattern::new(&re, false, false, extended)?),
            rest,
        ));
    }
    if let Some(rest) = cmd.strip_prefix('$') {
        return Ok((Address::Last, rest));
    }
    let n = cmd
        .bytes()
        .take_while(|&b| b.is_ascii_digit() || b == b',' || b == b'$')
        .count();
    if n == 0 {
        return Ok((Address::All, cmd));
    }
    let (a, b) = match cmd[..n].split_once(',') {
        Some((a, b)) => (
            positive(a)?,
            if b == "$" { usize::MAX } else { positive(b)? },
        ),
        None => {
            let n = positive(&cmd[..n])?;
            (n, n)
        }
    };
    Ok((Address::Numeric(a, b), &cmd[n..]))
}

fn sed(args: &[&str], input: &str) -> Result {
    let op = opts(args, "nE", "e")?;
    if op.values.len() > 1 {
        return Err("only one sed expression is supported".into());
    }
    let (cmd, files) = match op.val('e') {
        Some(e) => (e, &op.free[..]),
        None => {
            let (&s, rest) = op
                .free
                .split_first()
                .ok_or("usage: sed [-nE] SCRIPT [FILE ...]")?;
            (s, rest)
        }
    };
    let (addr, cmd) = address(cmd.trim(), op.has('E'))?;
    let cmd = cmd.trim_start();
    let substitute = if let Some(s) = cmd.strip_prefix('s') {
        let mut chars = s.chars();
        let delim = chars.next().ok_or("missing delimiter")?;
        let (pat, rest) = part(chars.as_str(), delim)?;
        let (replacement, flags) = part(rest, delim)?;
        if !flags.chars().all(|c| "giIp".contains(c)) {
            return Err("unsupported substitution flag".into());
        }
        Some((
            Pattern::new(&pat, false, flags.contains(['i', 'I']), op.has('E'))?,
            replacement,
            flags,
        ))
    } else {
        if !matches!(cmd, "p" | "d" | "q" | "=") {
            return Err("supported sed commands: s, p, d, q, =".into());
        }
        None
    };
    let source = text(files, input)?;
    let count = source.lines().count();
    let mut out = Out::default();
    let mut budget = WORK;
    for (i, line) in source.lines().enumerate() {
        let n = i + 1;
        let yes = match &addr {
            Address::All => true,
            Address::Last => n == count,
            Address::Numeric(a, b) => n >= *a && n <= *b,
            Address::Match(p) => p.accepts(line, &mut budget)?,
        };
        if yes {
            match cmd {
                "d" => continue,
                "p" => out.line(line),
                "=" => {
                    let _ = writeln!(out, "{n}");
                }
                "q" => {
                    if !op.has('n') {
                        out.line(line);
                    }
                    break;
                }
                _ => {
                    if let Some((pat, repl, flags)) = &substitute {
                        let hits =
                            pat.matches(line, false, false, flags.contains('g'), &mut budget)?;
                        if !hits.is_empty() {
                            let mut buf = Out::default();
                            let mut start = 0;
                            for (a, b) in hits {
                                buf.add(&line[start..a]);
                                replace(&mut buf, repl, &line[a..b])?;
                                start = b;
                            }
                            buf.add(&line[start..]);
                            let result = buf.finish()?;
                            if flags.contains('p') {
                                out.line(&result);
                            }
                            if !op.has('n') {
                                out.line(&result);
                            }
                            out.check()?;
                            continue;
                        }
                    }
                }
            }
        }
        if !op.has('n') {
            out.line(line);
        }
        out.check()?;
    }
    out.finish()
}

struct Record<'a> {
    raw: &'a str,
    fields: Vec<&'a str>,
    index: usize,
}
impl Record<'_> {
    fn value(&self, term: &str) -> Result {
        let s = term.trim();
        if s.starts_with('"') && s.ends_with('"') && s.len() > 1 {
            return format::escapes(&s[1..s.len() - 1]);
        }
        Ok(match s {
            "NR" => self.index.to_string(),
            "NF" => self.fields.len().to_string(),
            "$NF" => self.fields.last().unwrap_or(&"").to_string(),
            "$0" => self.raw.to_string(),
            _ if s.starts_with('$') => self
                .fields
                .get(positive(&s[1..])? - 1)
                .unwrap_or(&"")
                .to_string(),
            _ if s.parse::<i64>().is_ok() => s.to_string(),
            _ => return Err(format!("unsupported awk term '{s}'")),
        })
    }
    fn keep(&self, t: &str) -> Result<bool> {
        for op in ["==", "!=", ">=", "<=", ">", "<"] {
            if let Some((a, b)) = t.split_once(op) {
                let (a, b) = (self.value(a)?, self.value(b)?);
                let order = match (a.parse::<i64>(), b.parse::<i64>()) {
                    (Ok(a), Ok(b)) => a.cmp(&b),
                    _ => a.cmp(&b),
                };
                return Ok(match op {
                    "==" => order.is_eq(),
                    "!=" => !order.is_eq(),
                    ">=" => order.is_ge(),
                    "<=" => order.is_le(),
                    ">" => order.is_gt(),
                    _ => order.is_lt(),
                });
            }
        }
        let value = self.value(t)?;
        Ok(!value.is_empty() && value != "0")
    }
}

fn awk(args: &[&str], input: &str) -> Result {
    let op = opts(args, "", "F")?;
    let sep = op.val('F').map(format::escapes).transpose()?;
    if sep.as_deref() == Some("") {
        return Err("empty field delimiter".into());
    }
    let (&script, files) = op
        .free
        .split_first()
        .ok_or("usage: awk [-F SEP] '[condition] {print $1, $2}' [FILE ...]")?;
    if script.len() > 1024 {
        return Err("awk script exceeds 1024 bytes".into());
    }
    let (selector, action) = match script.trim().split_once('{') {
        Some((pre, body)) => (
            pre.trim(),
            body.strip_suffix('}')
                .ok_or("missing }")?
                .trim()
                .trim_end_matches(';')
                .trim(),
        ),
        None => (script.trim(), "print"),
    };
    let re = if selector.starts_with('/') && selector.ends_with('/') && selector.len() > 1 {
        Some(Pattern::new(
            &selector[1..selector.len() - 1],
            false,
            false,
            true,
        )?)
    } else {
        None
    };
    let source = text(files, input)?;
    if selector == "END" && action == "print NR" {
        return Ok(format!("{}\n", source.lines().count()));
    }
    let sum = if let Some((update, last)) = action.split_once('}') {
        let (var, term) = update
            .trim_end_matches([';', ' '])
            .split_once("+=")
            .ok_or("expected sum += $N")?;
        let term = term.trim();
        let end = last.split_whitespace().collect::<String>();
        if end != format!("END{{print{}", var.trim()) {
            return Err("expected END {print sum}".into());
        }
        Some(term)
    } else {
        None
    };
    let mut total = 0i64;
    let columns = if sum.is_some() || action == "print" {
        "$0"
    } else {
        action.strip_prefix("print").ok_or("expected print")?.trim()
    };
    let mut out = Out::default();
    let mut budget = WORK;
    for (i, line) in source.lines().enumerate() {
        budget = budget
            .checked_sub(script.len())
            .ok_or("awk work limit reached")?;
        let record = Record {
            raw: line,
            index: i + 1,
            fields: match &sep {
                Some(s) if s != " " => line.split(s).collect(),
                _ => line.split_whitespace().collect(),
            },
        };
        if let Some(re) = &re {
            if !re.accepts(line, &mut budget)? {
                continue;
            }
        } else if !selector.is_empty() && !record.keep(selector)? {
            continue;
        }
        if let Some(term) = sum {
            let number = record.value(term)?.parse::<i64>().unwrap_or(0);
            total = total.checked_add(number).ok_or("sum overflow")?;
        } else {
            for (i, term) in columns.split(',').enumerate() {
                if i > 0 {
                    out.ch(' ');
                }
                out.add(&record.value(term)?);
                out.check()?;
            }
            out.ch('\n');
        }
    }
    if sum.is_some() {
        let _ = writeln!(out, "{total}");
    }
    out.finish()
}
