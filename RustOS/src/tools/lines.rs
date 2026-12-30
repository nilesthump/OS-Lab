use super::*;
use core::cmp::Ordering;

fn cat(name: &str, args: &[&str], stdin: &str) -> Result {
    let op = opts(args, "nbsET", "")?;
    let text = text(&op.free, stdin)?;
    if name == "cat" && op.flags.is_empty() {
        return Ok(text);
    }
    let mut number = 0;
    let mut blank = false;
    let mut out = Out::default();
    for line in text.split_inclusive('\n') {
        let content = line.trim_end_matches('\n');
        if op.has('s') && blank && content.is_empty() {
            continue;
        }
        blank = content.is_empty();
        if if name == "nl" || op.has('b') {
            !blank
        } else {
            op.has('n')
        } {
            number += 1;
            let _ = write!(out, "{number:>6}\t");
        } else if name == "nl" {
            out.add("       ");
        }
        if op.has('T') {
            out.add(&content.replace('\t', "^I"));
        } else {
            out.add(content);
        }
        if line.ends_with('\n') {
            if op.has('E') {
                out.ch('$');
            }
            out.ch('\n');
        }
    }
    out.finish()
}

fn end(name: &str, args: &[&str], stdin: &str) -> Result {
    let mut options = Opt::default();
    if let Some((&first, rest)) = args.split_first().filter(|(s, _)| {
        s.starts_with('-') && s.len() > 1 && s[1..].bytes().all(|c| c.is_ascii_digit())
    }) {
        options.free = rest.to_vec();
        options.values.push(('n', &first[1..]));
    } else {
        options = opts(args, "qv", "nc")?;
    }
    let op = options;
    let (unit, count) = op.values.last().copied().unwrap_or(('n', "10"));
    let from = count.starts_with('+');
    let n = number(count)?;
    let mut out = Out::default();
    let mut total = 0;
    for (idx, p) in sources(&op.free).into_iter().enumerate() {
        let text = utf8(bytes(p, stdin)?)?;
        total += text.len();
        if total > LIMIT {
            return Err(TOO_BIG.into());
        }
        if op.has('v') || (!op.has('q') && op.free.len() > 1) {
            if idx > 0 {
                out.ch('\n');
            }
            let _ = writeln!(out, "==> {p} <==");
        }
        if unit == 'c' {
            let (a, b) = if name == "head" {
                (0, n.min(text.len()))
            } else if from {
                (n.saturating_sub(1).min(text.len()), text.len())
            } else {
                (text.len().saturating_sub(n), text.len())
            };
            out.add(
                text.get(a..b)
                    .ok_or("byte boundary splits UTF-8 character")?,
            );
        } else {
            let lines = text.split_inclusive('\n');
            let skip = if name == "head" {
                0
            } else if from {
                n.saturating_sub(1)
            } else {
                lines.clone().count().saturating_sub(n)
            };
            for line in lines
                .skip(skip)
                .take(if name == "head" { n } else { usize::MAX })
            {
                out.add(line);
            }
        }
        out.check()?;
    }
    out.finish()
}

fn wc(args: &[&str], stdin: &str) -> Result {
    let op = opts(args, "lwmcL", "")?;
    let mut out = Out::default();
    let mut total = [0usize; 5];
    let mut row = |counts: [usize; 5], label: &str| {
        let mut sep = "";
        for (i, flag) in "lwmcL".chars().enumerate() {
            if op.has(flag) || op.flags.is_empty() && "lwc".contains(flag) {
                let _ = write!(out, "{sep}{}", counts[i]);
                sep = " ";
            }
        }
        if !label.is_empty() {
            out.ch(' ');
            out.add(label);
        }
        out.ch('\n');
    };
    for p in sources(&op.free) {
        let b = bytes(p, stdin)?;
        let s = String::from_utf8_lossy(&b);
        let counts = [
            b.iter().filter(|&&c| c == b'\n').count(),
            s.split_whitespace().count(),
            s.chars().count(),
            b.len(),
            s.lines().map(|l| l.chars().count()).max().unwrap_or(0),
        ];
        for i in 0..4 {
            total[i] += counts[i];
        }
        total[4] = total[4].max(counts[4]);
        if total[3] > LIMIT {
            return Err(TOO_BIG.into());
        }
        row(counts, if op.free.is_empty() { "" } else { p });
    }
    if op.free.len() > 1 {
        row(total, "total");
    }
    out.finish()
}

pub(super) fn display(name: &str, args: &[&str], input: &str) -> Result {
    match name {
        "cat" | "nl" => return cat(name, args, input),
        "head" | "tail" => return end(name, args, input),
        "wc" => return wc(args, input),
        _ => {}
    }
    let op = opts(
        args,
        "",
        match name {
            "expand" => "t",
            "fold" => "w",
            _ => "",
        },
    )?;
    let width = positive(op.val('w').unwrap_or("80"))?;
    let tabs = positive(op.val('t').unwrap_or("8"))?;
    if tabs > 1024 {
        return Err("tab stop too large".into());
    }
    let text = text(&op.free, input)?;
    let mut out = Out::default();
    if name == "tac" {
        for line in text.split_inclusive('\n').rev() {
            out.add(line);
        }
        return out.finish();
    }
    for line in text.split_inclusive('\n') {
        let mut col = 0;
        let content = line.trim_end_matches('\n');
        if name == "rev" {
            for c in content.chars().rev() {
                out.ch(c);
            }
        } else {
            for c in content.chars() {
                if name == "fold" && col == width {
                    out.ch('\n');
                    col = 0;
                }
                if name == "expand" && c == '\t' {
                    let spaces = tabs - col % tabs;
                    for _ in 0..spaces {
                        out.ch(' ');
                    }
                    col += spaces;
                } else {
                    out.ch(c);
                    col += 1;
                }
                out.check()?;
            }
        }
        if line.ends_with('\n') {
            out.ch('\n');
        }
    }
    out.finish()
}

fn ranges(spec: &str) -> Result<Vec<(usize, usize)>> {
    let mut ranges = Vec::new();
    for r in spec.split(',') {
        let (a, b) = match r.split_once('-') {
            Some(("", "")) => return Err("empty range".into()),
            Some((a, b)) => (
                if a.is_empty() { 1 } else { positive(a)? },
                if b.is_empty() {
                    usize::MAX
                } else {
                    positive(b)?
                },
            ),
            _ => (positive(r)?, positive(r)?),
        };
        if b < a {
            return Err("reversed range".into());
        }
        ranges.push((a, b));
        if ranges.len() > 64 {
            return Err("too many ranges".into());
        }
    }
    Ok(ranges)
}

fn cut(args: &[&str], input: &str) -> Result {
    let op = opts(args, "s", "dfcb")?;
    let mut selectors = op.values.iter().filter(|(k, _)| *k != 'd');
    let &(kind, spec) = selectors
        .next()
        .ok_or("usage: cut -f LIST [-d SEP] | -c LIST | -b LIST")?;
    if selectors.next().is_some() {
        return Err("select fields, characters or bytes".into());
    }
    let ranges = ranges(spec)?;
    let selected = |i| ranges.iter().any(|&(a, b)| i >= a && i <= b);
    let sep = format::escapes(op.val('d').unwrap_or("\t"))?;
    if sep.chars().count() != 1 {
        return Err("delimiter must be one character".into());
    }
    let mut out = Out::default();
    for line in text(&op.free, input)?.lines() {
        match kind {
            'f' => {
                if !line.contains(&sep) {
                    if !op.has('s') {
                        out.line(line);
                    }
                    continue;
                }
                let mut join = "";
                for (i, word) in line.split(&sep).enumerate() {
                    if selected(i + 1) {
                        out.add(join);
                        out.add(word);
                        join = &sep;
                    }
                }
            }
            'c' => {
                for (i, c) in line.chars().enumerate() {
                    if selected(i + 1) {
                        out.ch(c);
                    }
                }
            }
            _ => out.add(&utf8(
                line.bytes()
                    .enumerate()
                    .filter_map(|(i, b)| selected(i + 1).then_some(b))
                    .collect(),
            )?),
        }
        out.ch('\n');
    }
    out.finish()
}

fn charset(s: &str) -> Result<Vec<char>> {
    let mut set = Vec::new();
    let chars = format::escapes(s)?
        .replace("[:upper:]", "A-Z")
        .replace("[:lower:]", "a-z")
        .replace("[:digit:]", "0-9")
        .replace("[:alpha:]", "A-Za-z")
        .replace("[:alnum:]", "A-Za-z0-9")
        .replace("[:space:]", " \t\r\n\x0b\x0c");
    let mut chars = chars.chars().peekable();
    while let Some(c) = chars.next() {
        if chars.peek() == Some(&'-') {
            chars.next();
            if let Some(end) = chars.next() {
                if end < c || end as u32 - c as u32 > 1024 {
                    return Err("invalid character range".into());
                }
                set.extend(c..=end);
            } else {
                set.push(c);
                set.push('-');
            }
        } else {
            set.push(c);
        }
        if set.len() > 1024 {
            return Err("character set too large".into());
        }
    }
    if set.is_empty() {
        return Err("empty character set".into());
    }
    Ok(set)
}
fn translate(args: &[&str], input: &str) -> Result {
    let op = opts(args, "ds", "")?;
    let (from, to) = match &op.free[..] {
        [a, b] if !op.has('d') || op.has('s') => (charset(a)?, Some(charset(b)?)),
        [a] if op.has('d') || op.has('s') => (charset(a)?, None),
        _ => return Err("usage: tr [-s] SET1 SET2 | tr -d SET | tr -s SET".into()),
    };
    let mut out = Out::default();
    let mut prev = None;
    for c in input.chars() {
        let pos = from.iter().position(|&a| c == a);
        if op.has('d') && pos.is_some() {
            continue;
        }
        let v = if let (Some(i), Some(set)) = (pos, &to) {
            set[i.min(set.len() - 1)]
        } else {
            c
        };
        if op.has('s') && prev == Some(v) && to.as_ref().unwrap_or(&from).contains(&v) {
            continue;
        }
        out.ch(v);
        prev = Some(v);
    }
    out.finish()
}
fn paste(args: &[&str], input: &str) -> Result {
    let op = opts(args, "s", "d")?;
    let sep = format::escapes(op.val('d').unwrap_or("\t"))?
        .chars()
        .collect::<Vec<_>>();
    if sep.is_empty() {
        return Err("empty delimiter list".into());
    }
    let delim = |o: &mut Out, i: usize| {
        let c = sep[i % sep.len()];
        if c != '\0' {
            o.ch(c);
        }
    };
    let mut total = 0;
    let mut data = Vec::new();
    for p in sources(&op.free) {
        let t = utf8(bytes(p, input)?)?;
        total += t.len();
        if total > LIMIT {
            return Err(TOO_BIG.into());
        }
        data.push(t);
    }
    let mut out = Out::default();
    if op.has('s') {
        for s in data {
            for (i, line) in s.lines().enumerate() {
                if i > 0 {
                    delim(&mut out, i - 1);
                }
                out.add(line);
            }
            out.ch('\n');
        }
    } else {
        let mut streams = data
            .iter()
            .map(|s| s.lines().peekable())
            .collect::<Vec<_>>();
        let mut work = 0;
        while streams.iter_mut().any(|it| it.peek().is_some()) {
            work += streams.len();
            if work > LIMIT * 4 {
                return Err("too many cells".into());
            }
            for (i, it) in streams.iter_mut().enumerate() {
                if i > 0 {
                    delim(&mut out, i - 1);
                }
                out.add(it.next().unwrap_or(""));
            }
            out.ch('\n');
            out.check()?;
        }
    }
    out.finish()
}

fn column(args: &[&str], input: &str) -> Result {
    let op = opts(args, "t", "s")?;
    let source = text(&op.free, input)?;
    let sep = op.val('s').map(format::escapes).transpose()?;
    if sep.as_deref() == Some("") {
        return Err("separator cannot be empty".into());
    }
    let fields = |line| -> Vec<&str> {
        match &sep {
            Some(sep) => str::split(line, sep).collect(),
            None => str::split_whitespace(line).collect(),
        }
    };
    let mut widths = Vec::new();
    for line in source.lines() {
        for (i, s) in fields(line).iter().enumerate() {
            if i >= widths.len() {
                widths.push(0);
            }
            widths[i] = widths[i].max(s.chars().count());
        }
    }
    let mut out = Out::default();
    for line in source.lines() {
        let row = fields(line);
        for (i, word) in row.iter().enumerate() {
            out.add(word);
            if i + 1 < row.len() {
                for _ in word.chars().count()..widths[i] + 2 {
                    out.ch(' ');
                }
                out.check()?;
            }
        }
        out.ch('\n');
    }
    out.finish()
}
pub(super) fn fields(name: &str, args: &[&str], input: &str) -> Result {
    match name {
        "cut" => cut(args, input),
        "tr" => translate(args, input),
        "paste" => paste(args, input),
        _ => column(args, input),
    }
}

fn numeric(a: &str, b: &str) -> Ordering {
    // Compare decimal strings without enabling the floating-point unit.
    fn parts(s: &str) -> (bool, &str, &str) {
        let token = s.trim_start().trim_start_matches('+');
        let unsigned = token.strip_prefix('-').unwrap_or(token);
        let int = unsigned.bytes().take_while(u8::is_ascii_digit).count();
        let whole = unsigned[..int].trim_start_matches('0');
        let tail = unsigned[int..].strip_prefix('.').unwrap_or("");
        let frac =
            tail[..tail.bytes().take_while(u8::is_ascii_digit).count()].trim_end_matches('0');
        (
            token.starts_with('-') && !(whole.is_empty() && frac.is_empty()),
            whole,
            frac,
        )
    }
    let (neg, x, xf) = parts(a);
    let (other, y, yf) = parts(b);
    let order = x
        .len()
        .cmp(&y.len())
        .then_with(|| x.cmp(y))
        .then_with(|| xf.cmp(yf));
    other
        .cmp(&neg)
        .then(if neg { order.reverse() } else { order })
}

fn comm(args: &[&str], stdin: &str) -> Result {
    let op = opts(args, "123", "")?;
    let [left, right] = &op.free[..] else {
        return Err("usage: comm [-123] LEFT RIGHT".into());
    };
    let l = utf8(bytes(left, stdin)?)?;
    let r = utf8(bytes(right, stdin)?)?;
    if l.len() + r.len() > LIMIT {
        return Err(TOO_BIG.into());
    }
    let (mut a, mut b) = (l.lines().peekable(), r.lines().peekable());
    let mut out = Out::default();
    loop {
        let (column, line) = match (a.peek(), b.peek()) {
            (None, None) => break,
            (Some(x), Some(y)) if x == y => {
                b.next();
                ('3', a.next())
            }
            (Some(x), Some(y)) if x > y => ('2', b.next()),
            (None, Some(_)) => ('2', b.next()),
            _ => ('1', a.next()),
        };
        if !op.has(column) {
            for n in '1'..column {
                if !op.has(n) {
                    out.ch('\t');
                }
            }
            out.line(line.unwrap_or(""));
        }
    }
    out.finish()
}

pub(super) fn order(name: &str, args: &[&str], input: &str) -> Result {
    if name == "comm" {
        return comm(args, input);
    }
    let mut out = Out::default();
    if name == "uniq" {
        let op = opts(args, "icdu", "")?;
        let source = text(&op.free, input)?;
        let mut lines = source.lines().peekable();
        while let Some(line) = lines.next() {
            let mut count = 1;
            while lines
                .next_if(|s| {
                    if op.has('i') {
                        line.eq_ignore_ascii_case(s)
                    } else {
                        line == *s
                    }
                })
                .is_some()
            {
                count += 1;
            }
            if op.has('d') && count == 1 || op.has('u') && count != 1 {
                continue;
            }
            if op.has('c') {
                let _ = write!(out, "{count:>7} ");
            }
            out.line(line);
        }
    } else {
        let op = opts(args, "nruf", "kt")?;
        let field = op.val('k').map(positive).transpose()?;
        let sep = op.val('t');
        if sep.is_some_and(|s| s.chars().count() != 1) {
            return Err("separator must be one character".into());
        }
        let source = text(&op.free, input)?;
        let mut lines = source.lines().collect::<Vec<_>>();
        let key = |s| match (field, sep) {
            (Some(k), None) => str::split_whitespace(s).nth(k - 1).unwrap_or(""),
            (Some(k), Some(delim)) => str::split(s, delim).nth(k - 1).unwrap_or(""),
            _ => s,
        };
        let cmp = |a, b| {
            let (a, b) = (key(a), key(b));
            let result = if op.has('n') {
                numeric(a, b)
            } else if op.has('f') {
                a.bytes()
                    .map(|b| b.to_ascii_lowercase())
                    .cmp(b.bytes().map(|b| b.to_ascii_lowercase()))
            } else {
                a.cmp(b)
            };
            if op.has('r') {
                result.reverse()
            } else {
                result
            }
        };
        lines.sort_by(|a, b| cmp(*a, *b));
        if op.has('u') {
            lines.dedup_by(|a, b| cmp(*a, *b).is_eq());
        }
        for line in lines {
            out.line(line);
        }
    }
    out.finish()
}
