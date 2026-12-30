use super::*;

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

fn base64(args: &[&str], stdin: &str) -> Result {
    let op = opts(args, "d", "w")?;
    if op.free.len() > 1 {
        return Err("usage: base64 [-d] [-w WIDTH] [FILE]".into());
    }
    let mut data = bytes(op.free.first().unwrap_or(&"-"), stdin)?;
    if op.has('d') {
        data.retain(|b| !b.is_ascii_whitespace());
        if data.len() % 4 != 0 {
            return Err("incomplete base64 input".into());
        }
        let mut decoded = Vec::new();
        for (i, q) in data.as_chunks::<4>().0.iter().enumerate() {
            let mut acc = 0u32;
            let mut pad = 0;
            for &c in q {
                acc <<= 6;
                if c == b'=' {
                    pad += 1;
                    continue;
                }
                if pad != 0 {
                    return Err("misplaced padding".into());
                }
                acc |= B64.iter().position(|x| *x == c).ok_or("invalid base64")? as u32;
            }
            if pad > 2 || pad > 0 && (i + 1) * 4 != data.len() {
                return Err("invalid padding".into());
            }
            decoded.extend_from_slice(&acc.to_be_bytes()[1..4 - pad]);
        }
        return utf8(decoded);
    }
    let width = number(op.val('w').unwrap_or("76"))?;
    let mut out = Out::default();
    let mut column = 0;
    for chunk in data.chunks(3) {
        let mut bits = [0u8; 4];
        bits[1..=chunk.len()].copy_from_slice(chunk);
        let n = u32::from_be_bytes(bits);
        for j in 0..4 {
            let b = if j <= chunk.len() {
                B64[((n >> (18 - 6 * j)) & 0x3f) as usize]
            } else {
                b'='
            };
            out.ch(b as char);
            column += 1;
            if width > 0 && column == width {
                out.ch('\n');
                column = 0;
            }
        }
    }
    if width > 0 && column != 0 {
        out.ch('\n');
    }
    out.finish()
}

// POSIX cksum, including the length in least-significant-byte order.
fn checksum(b: &[u8]) -> u32 {
    let mut crc = 0u32;
    let mut feed = |byte: u8| {
        crc ^= (byte as u32) << 24;
        for _ in 0..8 {
            crc = if crc & 0x8000_0000 != 0 {
                (crc << 1) ^ 0x04c1_1db7
            } else {
                crc << 1
            };
        }
    };
    for &byte in b {
        feed(byte);
    }
    let mut n = b.len();
    while n > 0 {
        feed(n as u8);
        n >>= 8;
    }
    !crc
}

fn dump(name: &str, args: &[&str], stdin: &str) -> Result {
    let op = match name {
        "xxd" => opts(args, "pr", "glc")?,
        "hexdump" => opts(args, "C", "n")?,
        _ => opts(args, "xbc", "ANt")?,
    };
    if op.free.len() > 1 {
        return Err("expected one input file".into());
    }
    let mut data = bytes(op.free.first().unwrap_or(&"-"), stdin)?;
    if let Some(n) = op.val('l').or(op.val('n')).or(op.val('N')) {
        data.truncate(number(n)?);
    }
    let plain = op.has('p');
    let width = positive(op.val('c').unwrap_or(if plain { "30" } else { "16" }))?;
    if width > 256 {
        return Err("maximum row width is 256".into());
    }
    let group = positive(op.val('g').unwrap_or("2"))?;
    if op.has('r') {
        if !plain {
            return Err("use xxd -r -p with a plain hex stream".into());
        }
        data.retain(|c| !c.is_ascii_whitespace());
        if data.len() % 2 != 0 {
            return Err("incomplete byte".into());
        }
        let mut bytes = Vec::new();
        for q in data.as_chunks::<2>().0 {
            let byte = u8::from_str_radix(core::str::from_utf8(q).map_err(|_| "invalid hex")?, 16)
                .map_err(|_| "invalid hex")?;
            bytes.push(byte);
        }
        return utf8(bytes);
    }
    let mut out = Out::default();
    let address = op.val('A').unwrap_or("o");
    if !matches!(address, "o" | "d" | "x" | "n") {
        return Err("use -A o|d|x|n".into());
    }
    let mode = op.val('t').unwrap_or(if op.has('b') {
        "o1"
    } else if op.has('c') {
        "c"
    } else if op.has('x') {
        "x2"
    } else {
        "o2"
    });
    if !matches!(mode, "c" | "o1" | "x1" | "x2" | "o2") {
        return Err("use -t c|o1|o2|x1|x2".into());
    }
    for (i, row) in data.chunks(width).enumerate() {
        let base = i * width;
        if name == "od" {
            offset(&mut out, address, base);
            if matches!(mode, "x2" | "o2") {
                for q in row.chunks(2) {
                    let n = u16::from_le_bytes([q[0], q.get(1).copied().unwrap_or(0)]);
                    if mode == "x2" {
                        let _ = write!(out, " {n:04x}");
                    } else {
                        let _ = write!(out, " {n:06o}");
                    }
                }
            } else {
                for &b in row {
                    let _ = match mode {
                        "x1" => write!(out, " {b:02x}"),
                        "c" => match b {
                            b' '..=b'~' => write!(out, "   {}", b as char),
                            b'\n' => write!(out, "  \\n"),
                            b'\t' => write!(out, "  \\t"),
                            0 => write!(out, "  \\0"),
                            _ => write!(out, " {b:03o}"),
                        },
                        _ => write!(out, " {b:03o}"),
                    };
                }
            }
        } else if plain {
            for byte in row {
                let _ = write!(out, "{byte:02x}");
            }
        } else {
            let canonical = name == "hexdump";
            if canonical {
                let _ = write!(out, "{base:08x}  ");
            } else {
                let _ = write!(out, "{base:08x}: ");
            }
            for pos in 0..width {
                if pos > 0 && (canonical || pos % group == 0) {
                    out.ch(' ');
                }
                if canonical && pos == 8 {
                    out.ch(' ');
                }
                if let Some(b) = row.get(pos) {
                    let _ = write!(out, "{b:02x}");
                } else {
                    out.add("  ");
                }
            }
            out.add(if canonical { "  |" } else { "  " });
            for &b in row {
                out.ch(if b.is_ascii_graphic() || b == b' ' {
                    b as char
                } else {
                    '.'
                });
            }
            if canonical {
                out.ch('|');
            }
        }
        out.ch('\n');
        out.check()?;
    }
    if name == "hexdump" {
        let _ = writeln!(out, "{:08x}", data.len());
    }
    if name == "od" && address != "n" {
        offset(&mut out, address, data.len());
        out.ch('\n');
    }
    out.finish()
}

fn offset(out: &mut Out, address: &str, n: usize) {
    let _ = match address {
        "o" => write!(out, "{n:07o}"),
        "d" => write!(out, "{n:07}"),
        "x" => write!(out, "{n:07x}"),
        _ => Ok(()),
    };
}

pub(super) fn run(name: &str, args: &[&str], stdin: &str) -> Result {
    match name {
        "base64" => return base64(args, stdin),
        "cksum" | "strings" => {}
        _ => return dump(name, args, stdin),
    }
    let op = opts(args, "", if name == "strings" { "n" } else { "" })?;
    let min = positive(op.val('n').unwrap_or("4"))?;
    let mut out = Out::default();
    let mut total = 0;
    for f in sources(&op.free) {
        let data = bytes(f, stdin)?;
        total += data.len();
        if total > LIMIT {
            return Err(TOO_BIG.into());
        }
        if name == "cksum" {
            let _ = write!(out, "{} {}", checksum(&data), data.len());
            if !op.free.is_empty() {
                out.ch(' ');
                out.add(f);
            }
            out.ch('\n');
        } else {
            for run in data.split(|b| !matches!(b, b' '..=b'~' | b'\t')) {
                if run.len() >= min {
                    out.line(core::str::from_utf8(run).unwrap_or(""));
                }
            }
        }
    }
    out.finish()
}

pub(super) fn compare(name: &str, args: &[&str], stdin: &str) -> Result {
    let op = opts(args, if name == "cmp" { "s" } else { "qs" }, "")?;
    let [a, b] = &op.free[..] else {
        return Err(format!("usage: {name} LEFT RIGHT"));
    };
    let left = bytes(a, stdin)?;
    let right = bytes(b, stdin)?;
    if left.len() + right.len() > LIMIT {
        return Err(TOO_BIG.into());
    }
    if left == right {
        if name == "diff" && op.has('s') {
            return Ok(format!("Files {a} and {b} are identical\n"));
        }
        return Ok(String::new());
    }
    if name == "cmp" {
        if op.has('s') {
            return Err(String::new());
        }
        let pos = left.iter().zip(&right).take_while(|(x, y)| x == y).count();
        let line = left[..pos].iter().filter(|&&b| b == b'\n').count() + 1;
        return Ok(format!("{a} {b} differ: byte {}, line {line}\n", pos + 1));
    }
    if op.has('q') {
        return Ok(format!("Files {a} and {b} differ\n"));
    }
    let (l, r) = (utf8(left)?, utf8(right)?);
    let x = l.split_inclusive('\n').collect::<Vec<_>>();
    let y = r.split_inclusive('\n').collect::<Vec<_>>();
    // A single replacement hunk remains valid regardless of input size. It
    // avoids allocating a quadratic edit matrix in the kernel heap.
    let same = x.iter().zip(&y).take_while(|(a, b)| a == b).count();
    let tail = x[same..]
        .iter()
        .rev()
        .zip(y[same..].iter().rev())
        .take_while(|(a, b)| a == b)
        .count();
    let (dx, dy) = (&x[same..x.len() - tail], &y[same..y.len() - tail]);
    let range = |len| match len {
        0 => same.to_string(),
        1 => (same + 1).to_string(),
        _ => format!("{},{}", same + 1, same + len),
    };
    let op = if dx.is_empty() {
        'a'
    } else if dy.is_empty() {
        'd'
    } else {
        'c'
    };
    let mut out = Out::default();
    let _ = writeln!(out, "{}{op}{}", range(dx.len()), range(dy.len()));
    for (lines, tag) in [(dx, "< "), (dy, "> ")] {
        if tag == "> " && op == 'c' {
            out.line("---");
        }
        for s in lines {
            out.add(tag);
            out.add(s);
            if !s.ends_with('\n') {
                out.line("\n\\ No newline at end of file");
            }
        }
    }
    out.finish()
}
