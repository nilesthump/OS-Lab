use super::*;

pub(super) fn paths(name: &str, args: &[&str], input: &str) -> Result {
    let mut out = Out::default();
    match name {
        "tee" => {
            let op = opts(args, "a", "")?;
            out.add(input);
            for p in op.free {
                fs::write(p, input.as_bytes(), op.flags.contains('a'))?;
            }
        }
        "dirname" => {
            if args.is_empty() {
                return Err("usage: dirname PATH ...".into());
            }
            for a in args {
                let path = a.trim_end_matches('/');
                let parent = match path.rsplit_once('/') {
                    Some((d, _)) => d.trim_end_matches('/'),
                    None if path.is_empty() && !a.is_empty() => "/",
                    _ => ".",
                };
                out.line(if parent.is_empty() { "/" } else { parent });
            }
        }
        _ => {
            let op = opts(args, "a", "s")?;
            let multi = op.has('a') || op.has('s');
            if op.free.is_empty() || (!multi && op.free.len() > 2) {
                return Err("usage: basename PATH [SUFFIX]".into());
            }
            let suffix = op
                .val('s')
                .or_else(|| if multi { None } else { op.free.get(1).copied() });
            for path in &op.free {
                let mut base = path.trim_end_matches('/').rsplit('/').next().unwrap_or("");
                if base.is_empty() && !path.is_empty() {
                    base = "/";
                }
                if let Some(s) = suffix {
                    if base != s {
                        base = base.strip_suffix(s).unwrap_or(base);
                    }
                }
                out.line(base);
                if !multi {
                    break;
                }
            }
        }
    }
    out.finish()
}

pub(super) fn escapes(s: &str) -> Result {
    let mut out = Out::default();
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        if c != '\\' {
            out.ch(c);
            continue;
        }
        let Some(code) = it.next() else {
            out.ch('\\');
            break;
        };
        match code {
            't' => out.ch('\t'),
            'n' => out.ch('\n'),
            'r' => out.ch('\r'),
            'b' => out.ch('\x08'),
            'a' => out.ch('\x07'),
            'e' => out.ch('\x1b'),
            '\\' => out.ch('\\'),
            '0' | 'x' => {
                let radix = if code == 'x' { 16 } else { 8 };
                let mut value = 0;
                let mut count = 0;
                for _ in 0..if radix == 8 { 3 } else { 2 } {
                    let Some(d) = it.peek().and_then(|x| x.to_digit(radix)) else {
                        break;
                    };
                    it.next();
                    value = value * radix + d;
                    count += 1;
                }
                if radix == 16 && count == 0 {
                    return Err("expected hex escape".into());
                }
                out.ch(char::from_u32(value).ok_or("invalid escape")?);
            }
            _ => {
                out.ch('\\');
                out.ch(code);
            }
        }
    }
    out.finish()
}

fn integer(a: &str) -> Result<i64> {
    a.parse()
        .map_err(|_| format!("expected an integer, got '{a}'"))
}

fn printf(args: &[&str]) -> Result {
    let (&pattern, values) = args
        .split_first()
        .ok_or("usage: printf FORMAT [VALUE ...]")?;
    let format = escapes(pattern)?;
    let mut out = Out::default();
    let mut args = values.iter().copied().peekable();
    loop {
        let mut consumed = false;
        let mut it = format.chars().peekable();
        while let Some(c) = it.next() {
            if c != '%' {
                out.ch(c);
                continue;
            }
            if it.peek() == Some(&'%') {
                it.next();
                out.ch('%');
                continue;
            }
            let left = it.peek() == Some(&'-');
            if left {
                it.next();
            }
            let zero = it.peek() == Some(&'0');
            let mut width = 0;
            while let Some(n) = it.peek().and_then(|ch| ch.to_digit(10)) {
                width = width * 10 + n as usize;
                if width > 4096 {
                    return Err("field width exceeds 4096".into());
                }
                it.next();
            }
            let spec = it.next().ok_or("missing format specifier")?;
            let v = args.next().unwrap_or("");
            let num = || if v.is_empty() { Ok(0) } else { integer(v) };
            let field = match spec {
                's' => v.to_string(),
                'b' => escapes(v)?,
                'c' => v.chars().take(1).collect(),
                'd' | 'i' => num()?.to_string(),
                'u' => (num()? as u64).to_string(),
                'x' => format!("{:x}", num()?),
                'X' => format!("{:X}", num()?),
                'o' => format!("{:o}", num()?),
                _ => return Err(format!("unsupported format %{spec}")),
            };
            if left {
                let _ = write!(out, "{field:<width$}");
            } else if zero && matches!(spec, 'd' | 'i') {
                let _ = write!(out, "{:0width$}", num()?);
            } else if zero {
                let _ = write!(out, "{field:0>width$}");
            } else {
                let _ = write!(out, "{field:>width$}");
            }
            out.check()?;
            consumed = true;
        }
        if !consumed || args.peek().is_none() {
            break;
        }
    }
    out.finish()
}

fn seq(args: &[&str]) -> Result {
    let (separator, args) = match args {
        ["-s", s, rest @ ..] => (escapes(s)?, rest),
        _ => ("\n".into(), args),
    };
    let (mut n, step, last) = match args {
        [end] => (1, 1, integer(end)?),
        [first, end] => (integer(first)?, 1, integer(end)?),
        [first, step, end] => (integer(first)?, integer(step)?, integer(end)?),
        _ => return Err("usage: seq [-s SEP] [FIRST [STEP]] LAST".into()),
    };
    if step == 0 {
        return Err("zero step".into());
    }
    let mut out = Out::default();
    while if step > 0 { n <= last } else { n >= last } {
        if !out.data.is_empty() {
            out.add(&separator);
        }
        let _ = write!(out, "{n}");
        out.check()?;
        let Some(next) = n.checked_add(step) else {
            break;
        };
        n = next;
    }
    if !out.data.is_empty() {
        out.ch('\n');
    }
    out.finish()
}

fn precedence(s: &str) -> u8 {
    match s {
        "|" => 1,
        "&" => 2,
        "=" | "==" | "!=" | "<" | "<=" | ">" | ">=" => 3,
        "+" | "-" => 4,
        "*" | "/" | "%" => 5,
        _ => 0,
    }
}

fn apply(op: &str, x: String, y: String) -> Result {
    let truth = |v: &str| !v.is_empty() && v != "0";
    match op {
        "|" => Ok(if truth(&x) {
            x
        } else if truth(&y) {
            y
        } else {
            "0".into()
        }),
        "&" => Ok(if truth(&x) && truth(&y) {
            x
        } else {
            "0".into()
        }),
        "+" | "-" | "*" | "/" | "%" => {
            let (a, b) = (integer(&x)?, integer(&y)?);
            let v = match op {
                "+" => a.checked_add(b),
                "-" => a.checked_sub(b),
                "*" => a.checked_mul(b),
                _ if b == 0 => return Err("division by zero".into()),
                "/" => a.checked_div(b),
                _ => a.checked_rem(b),
            }
            .ok_or("integer overflow")?;
            Ok(v.to_string())
        }
        _ => {
            let ord = match (x.parse::<i64>(), y.parse::<i64>()) {
                (Ok(a), Ok(b)) => a.cmp(&b),
                _ => x.cmp(&y),
            };
            let v = match op {
                "=" | "==" => ord.is_eq(),
                "!=" => ord.is_ne(),
                "<" => ord.is_lt(),
                "<=" => ord.is_le(),
                ">" => ord.is_gt(),
                _ => ord.is_ge(),
            };
            Ok(if v { "1".into() } else { "0".into() })
        }
    }
}

fn expression(args: &mut &[&str], min: u8, depth: u8) -> Result {
    if depth > 32 {
        return Err("expression nested too deeply".into());
    }
    let (&first, rest) = args.split_first().ok_or("missing operand")?;
    *args = rest;
    let mut x = if first == "(" {
        let s = expression(args, 1, depth + 1)?;
        if args.first() != Some(&")") {
            return Err("missing ')'".into());
        }
        *args = &args[1..];
        s
    } else {
        first.to_string()
    };
    while let Some(&op) = args.first() {
        let p = precedence(op);
        if p < min {
            break;
        }
        *args = &args[1..];
        x = apply(op, x, expression(args, p + 1, depth + 1)?)?;
    }
    Ok(x)
}

fn expr(mut args: &[&str]) -> Result {
    let value = match args {
        ["length", s] => s.chars().count().to_string(),
        ["substr", s, pos, n] => s
            .chars()
            .skip(positive(pos)? - 1)
            .take(number(n)?)
            .collect(),
        ["index", s, chars] => s
            .chars()
            .position(|c| chars.contains(c))
            .map_or(0, |n| n + 1)
            .to_string(),
        _ => {
            let v = expression(&mut args, 1, 0)?;
            if !args.is_empty() {
                return Err("unexpected argument".into());
            }
            v
        }
    };
    Ok(format!("{value}\n"))
}

pub(super) fn run(name: &str, args: &[&str], _: &str) -> Result {
    match name {
        "echo" => {
            let mut newline = true;
            let mut interpret = false;
            let mut items = args;
            while let Some((&flag, rest)) = items.split_first() {
                if flag.len() < 2
                    || !flag.starts_with('-')
                    || !flag[1..].chars().all(|c| "neE".contains(c))
                {
                    break;
                }
                for c in flag[1..].chars() {
                    if c == 'n' {
                        newline = false;
                    } else {
                        interpret = c == 'e';
                    }
                }
                items = rest;
            }
            let mut text = items.join(" ");
            if interpret {
                text = escapes(&text)?;
            }
            if newline {
                text.push('\n');
            }
            Ok(text)
        }
        "printf" => printf(args),
        "expr" => expr(args),
        "seq" => seq(args),
        _ => {
            let op = opts(args, "", "n")?;
            let count = number(op.val('n').unwrap_or("10"))?;
            if count > LIMIT {
                return Err(TOO_BIG.into());
            }
            let value = if op.free.is_empty() {
                "y".into()
            } else {
                op.free.join(" ")
            };
            let mut out = Out::default();
            for _ in 0..count {
                out.line(&value);
                out.check()?;
            }
            out.finish()
        }
    }
}
