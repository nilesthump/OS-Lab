//! POSIX ustar, 512-byte records. Only regular files and directories are
//! supported. Check the whole stream before asking the VFS to commit anything.
use super::*;
use crate::identity;
use alloc::collections::BTreeSet;

const BLOCK: usize = 512;
const USAGE: &str =
    "usage: tar -c[v]f FILE [-C DIR] PATH ... | tar -t[v]f FILE | tar -x[v]f FILE [-C DIR]";
const TRUNCATED: &str = "truncated tar archive";

fn name(raw: &str) -> Result {
    if raw.is_empty()
        || raw.starts_with('/')
        || raw.contains('\\')
        || raw.chars().any(char::is_control)
    {
        return Err("unsafe archive path".into());
    }
    let mut path = Vec::new();
    for part in raw.split('/') {
        match part {
            "." | "" => {}
            ".." => return Err("parent component in archive path".into()),
            _ => path.push(part),
        }
    }
    Ok(path.join("/"))
}

fn octal(dst: &mut [u8], value: u64) -> Result<()> {
    let width = dst.len() - 1;
    let s = format!("{value:0width$o}");
    if s.len() != width {
        return Err("number too large for ustar".into());
    }
    dst[..width].copy_from_slice(s.as_bytes());
    Ok(())
}
fn checksum(h: &[u8]) -> u64 {
    h[..148]
        .iter()
        .chain(&h[156..])
        .map(|&b| u64::from(b))
        .sum::<u64>()
        + 8 * 32
}

fn header(path: &str, dir: bool, mode: u16, mtime: u64, size: usize) -> Result<[u8; BLOCK]> {
    let mut h = [0u8; BLOCK];
    let (prefix, base) = if path.len() <= 100 {
        ("", path)
    } else {
        let slash = path
            .match_indices('/')
            .map(|(i, _)| i)
            .find(|&i| i <= 155 && path.len() - i - 1 <= 100)
            .ok_or("path too long for ustar")?;
        (&path[..slash], &path[slash + 1..])
    };
    h[..base.len()].copy_from_slice(base.as_bytes());
    h[345..345 + prefix.len()].copy_from_slice(prefix.as_bytes());
    octal(&mut h[100..108], u64::from(mode & 0o777))?;
    octal(&mut h[108..116], identity::uid().into())?;
    octal(&mut h[116..124], identity::gid().into())?;
    octal(&mut h[124..136], size as u64)?;
    octal(&mut h[136..148], mtime)?;
    h[156] = if dir { b'5' } else { b'0' };
    h[257..265].copy_from_slice(b"ustar\x0000");
    for (i, id) in [(265, identity::uid()), (297, identity::gid())] {
        let who = identity::name(id);
        if who.len() <= 31 {
            h[i..i + who.len()].copy_from_slice(who.as_bytes());
        }
    }
    let sum = checksum(&h);
    octal(&mut h[148..155], sum)?;
    h[155] = b' ';
    Ok(h)
}

fn pack(root: &str, paths: &[&str], file: &str, verbose: bool) -> Result {
    let mut stack = Vec::new();
    for &path in paths.iter().rev() {
        let abs = path.starts_with('/');
        let rel = name(if abs {
            path.trim_start_matches('/')
        } else {
            path
        })?;
        let src = if abs {
            format!("/{rel}")
        } else if rel.is_empty() {
            root.into()
        } else if root == "." {
            rel.clone()
        } else {
            format!("{root}/{rel}")
        };
        stack.push((src, rel));
    }
    let mut seen = BTreeSet::new();
    let mut out = Out::default();
    let mut buf = Vec::new();
    while let Some((path, key)) = stack.pop() {
        if path == file || !seen.insert(key.clone()) {
            continue;
        }
        let (dir, mode, mtime) = fs::member_info(&path)?;
        if !key.is_empty() {
            let data = if dir { Vec::new() } else { fs::read(&path)? };
            let end = buf.len() + BLOCK + data.len().next_multiple_of(BLOCK);
            if end + BLOCK * 2 > LIMIT {
                return Err(TOO_BIG.into());
            }
            buf.extend_from_slice(&header(&key, dir, mode, mtime, data.len())?);
            buf.extend_from_slice(&data);
            buf.resize(end, 0);
            if verbose {
                out.line(&key);
            }
        }
        if dir {
            let children = fs::list(&path)?;
            if children.len() + stack.len() > LIMIT / BLOCK {
                return Err(TOO_BIG.into());
            }
            for child in children.into_iter().rev() {
                let sub = if key.is_empty() {
                    child.clone()
                } else {
                    format!("{key}/{child}")
                };
                let src = if path == "." {
                    child
                } else {
                    format!("{path}/{child}")
                };
                stack.push((src, sub));
            }
        }
    }
    if buf.is_empty() {
        return Err("no files to archive".into());
    }
    buf.resize(buf.len() + 2 * BLOCK, 0);
    fs::write(file, &buf, false)?;
    out.finish()
}

fn field(bytes: &[u8]) -> Result<&str> {
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    core::str::from_utf8(&bytes[..end]).map_err(|_| "invalid UTF-8 in tar header".into())
}
fn value(bytes: &[u8]) -> Result<u64> {
    u64::from_str_radix(field(bytes)?.trim(), 8).map_err(|_| "invalid octal tar field".into())
}

fn unpack(file: &str, root: &str, list: bool, verbose: bool) -> Result {
    let data = fs::read(file)?;
    if data.len() > LIMIT {
        return Err(TOO_BIG.into());
    }
    if data.len() % BLOCK != 0 {
        return Err(TRUNCATED.into());
    }
    let mut seen = BTreeSet::new();
    let mut out = Out::default();
    let mut entries = Vec::new();
    let mut pos = 0usize;
    loop {
        let h = data.get(pos..pos + BLOCK).ok_or(TRUNCATED)?;
        if h.iter().all(|&b| b == 0) {
            if data.len() - pos < 2 * BLOCK || !data[pos..].iter().all(|&b| b == 0) {
                return Err("bad tar trailer".into());
            }
            break;
        }
        if h.get(257..265) != Some(b"ustar\x0000") {
            return Err("expected POSIX ustar".into());
        }
        if checksum(h) != value(&h[148..156])? {
            return Err("tar header checksum mismatch".into());
        }
        let dir = match h[156] {
            b'0' | 0 => false,
            b'5' => true,
            _ => return Err("unsupported tar member type".into()),
        };
        let mode = (value(&h[100..108])? & 0o777) as u16;
        let size = usize::try_from(value(&h[124..136])?).map_err(|_| TRUNCATED)?;
        if dir && size != 0 {
            return Err("directory contains tar payload".into());
        }
        pos += BLOCK;
        if size > data.len() - pos {
            return Err(TRUNCATED.into());
        }
        let contents = (!dir).then_some(&data[pos..pos + size]);
        pos += size.next_multiple_of(BLOCK);
        let leaf = field(&h[..100])?;
        let prefix = field(&h[345..500])?;
        if leaf.is_empty() || leaf.starts_with('/') || !dir && leaf.ends_with('/') {
            return Err("invalid tar name".into());
        }
        let path = if prefix.is_empty() {
            name(leaf)?
        } else {
            name(&format!("{prefix}/{leaf}"))?
        };
        if dir && path.is_empty() {
            continue;
        }
        if path.is_empty() || !seen.insert(path.clone()) {
            return Err("empty or duplicate tar member".into());
        }
        if list || verbose {
            if list && verbose {
                let _ = write!(out, "{mode:04o} {size:>8} ");
            }
            out.add(&path);
            if dir {
                out.ch('/');
            }
            out.ch('\n');
        }
        entries.push((path, contents, mode));
    }
    let output = out.finish()?;
    if !list {
        let refs = entries
            .iter()
            .map(|(path, data, mode)| (path.as_str(), *data, *mode))
            .collect::<Vec<_>>();
        fs::unpack(root, &refs)?;
    }
    Ok(output)
}

pub(super) fn run(_: &str, args: &[&str], _: &str) -> Result {
    let mut args = args.to_vec();
    let short;
    if let Some(first) = args.first_mut() {
        if !first.starts_with('-') {
            short = format!("-{first}");
            *first = &short;
        }
    }
    let op = opts(&args, "ctxv", "fC")?;
    let file = op.val('f').ok_or(USAGE)?;
    let root = op.val('C').unwrap_or(".");
    if file == "-"
        || file.is_empty()
        || op.flags.chars().filter(|c| "ctx".contains(*c)).count() != 1
    {
        return Err(USAGE.into());
    }
    if op.has('c') {
        if op.free.is_empty() {
            return Err(USAGE.into());
        }
        pack(root, &op.free, file, op.has('v'))
    } else {
        if !op.free.is_empty() {
            return Err(USAGE.into());
        }
        unpack(file, root, op.has('t'), op.has('v'))
    }
}
