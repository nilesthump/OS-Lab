//! File management commands operate on the same inode graph as system calls.
use super::*;
use core::fmt::Write;

macro_rules! groups {
    ($($label:literal => [$($cmd:literal),+]);+ $(;)?) => {
        pub const COMMANDS: &[&str] = &[$($($cmd,)+)+];
        pub const HELP: &str = concat!($($label, ": ", $($cmd, " ",)+ "\n",)+);
    }
}
groups! {
    "Directories" => ["pwd","cd","ls","dir","tree","find","mkdir","rmdir"];
    "Files" => ["touch","write","append","truncate","cp","mv","rm","unlink","install"];
    "Metadata" => ["stat","file","ln","readlink","realpath","chmod","chown","chgrp","umask"];
    "Storage" => ["df","du","lsblk","mount","sync"];
}

const LIMIT: usize = 512 * 1024;
const INVALID_ARGS: &str = "invalid arguments";
const INVALID_MODE: &str = "invalid mode";

fn flags<'a>(args: &'a [&'a str], allowed: &str) -> Result<(String, &'a [&'a str])> {
    let mut options = String::new();
    let mut rest = args;
    while let Some((&arg, tail)) = rest.split_first() {
        if arg == "--" {
            rest = tail;
            break;
        }
        if arg == "-" || !arg.starts_with('-') {
            break;
        }
        for c in arg[1..].chars() {
            if !allowed.contains(c) {
                return Err(format!("unknown option -{c}"));
            }
            options.push(c);
        }
        rest = tail;
    }
    Ok((options, rest))
}

fn one<'a>(args: &[&'a str]) -> Result<&'a str> {
    match args {
        [arg] => Ok(*arg),
        _ => Err(INVALID_ARGS.into()),
    }
}

fn require(args: &[&str]) -> Result<()> {
    if args.is_empty() {
        Err("missing operand".into())
    } else {
        Ok(())
    }
}

fn number(n: usize, human: bool) -> String {
    if !human || n < 1024 {
        n.to_string()
    } else if n < 1024 * 1024 {
        format!("{}K", n.div_ceil(1024))
    } else {
        format!("{}M", n.div_ceil(1024 * 1024))
    }
}

fn file_type(node: &Node) -> (char, &'static str) {
    match node.kind {
        Kind::Dir(..) => ('d', "directory"),
        Kind::File(_) => ('-', "regular file"),
        Kind::Symlink(_) => ('l', "symbolic link"),
        Kind::Virtual(_) => ('-', "virtual file"),
        _ => ('c', "character device"),
    }
}

fn permissions(node: &Node) -> String {
    let mut mode = String::from(file_type(node).0);
    for (i, bit) in "rwxrwxrwx".chars().enumerate() {
        let on = node.mode & (0o400 >> i) != 0;
        mode.push(if i == 8 && node.mode & 0o1000 != 0 {
            if on {
                't'
            } else {
                'T'
            }
        } else if on {
            bit
        } else {
            '-'
        });
    }
    mode
}

fn octal(text: &str) -> Result<u16> {
    u16::from_str_radix(text, 8)
        .ok()
        .filter(|n| *n <= 0o1777)
        .ok_or_else(|| INVALID_MODE.into())
}

fn chmod(old: u16, spec: &str, mask: u16) -> Result<u16> {
    if spec.starts_with(|c: char| c.is_ascii_digit()) {
        return octal(spec);
    }
    let mut current = old;
    for group in spec.split(',') {
        let pos = group.find(['+', '-', '=']).ok_or(INVALID_MODE)?;
        let mut who = 0;
        for c in group[..pos].chars() {
            who |= match c {
                'u' => 0o700,
                'g' => 0o070,
                'o' => 0o007,
                'a' => 0o777,
                _ => return Err(INVALID_MODE.into()),
            };
        }
        if who == 0 {
            who = 0o777 & !mask;
        }
        let mut bits = 0;
        for c in group[pos + 1..].chars() {
            bits |= match c {
                'r' => 0o444,
                'w' => 0o222,
                'x' => 0o111,
                't' => {
                    who |= 0o1000;
                    0o1000
                }
                _ => return Err(INVALID_MODE.into()),
            };
        }
        match group.as_bytes()[pos] {
            b'+' => current |= who & bits,
            b'-' => current &= !(who & bits),
            _ => current = (current & !who) | (who & bits),
        }
    }
    Ok(current)
}

fn owner(s: &str) -> Result<u32> {
    identity::lookup(s)
        .or_else(|| s.parse().ok())
        .ok_or_else(|| format!("unknown owner: {s}"))
}

fn matches_name(pattern: &str, name: &str) -> bool {
    let pattern: Vec<_> = pattern.chars().collect();
    let mut state = vec![false; pattern.len() + 1];
    state[0] = true;
    for (i, &p) in pattern.iter().enumerate() {
        state[i + 1] = state[i] && p == '*';
    }
    for ch in name.chars() {
        let mut prev = state[0];
        state[0] = false;
        for (i, &p) in pattern.iter().enumerate() {
            let ok = if p == '*' {
                state[i + 1] || state[i]
            } else {
                prev && (p == '?' || p == ch)
            };
            prev = state[i + 1];
            state[i + 1] = ok;
        }
    }
    state[pattern.len()]
}

struct Visit {
    path: String,
    id: Id,
    depth: usize,
}

impl Tree {
    /// Pre-order walk. It never descends through a symbolic link. Reversing
    /// the returned order allows safe bottom-up deletion and aggregation.
    fn walk(&self, path: &str, max_depth: usize, hidden: bool) -> Result<Vec<Visit>> {
        let id = self.lookup(path, false)?;
        let mut stack = vec![Visit {
            path: path.into(),
            id,
            depth: 0,
        }];
        let mut result = Vec::new();
        let mut allocated = path.len();
        while let Some(entry) = stack.pop() {
            if entry.depth < max_depth && self.node(entry.id)?.dir().is_ok() {
                for name in self.names(entry.id)?.into_iter().rev() {
                    if !hidden && name.starts_with('.') {
                        continue;
                    }
                    let child = self.node(entry.id)?.dir()?[&name];
                    let path = join(&entry.path, &name);
                    allocated += path.len();
                    if allocated > LIMIT * 4 {
                        return Err("directory walk too large".into());
                    }
                    stack.push(Visit {
                        path,
                        id: child,
                        depth: entry.depth + 1,
                    });
                }
            }
            result.push(entry);
        }
        Ok(result)
    }

    fn ls(&self, args: &[&str], out: &mut String) -> Result<()> {
        let (opt, paths) = flags(args, "laAhdi1FRrtS")?;
        let paths = if paths.is_empty() { &["."][..] } else { paths };
        let recurse = opt.contains('R') && !opt.contains('d');
        for &start in paths {
            let depth = if recurse { MAX_DEPTH } else { 0 };
            for visit in self.walk(start, depth, opt.contains(['a', 'A']))? {
                let path = visit.path;
                let id = visit.id;
                let node = self.node(id)?;
                if visit.depth > 0 && node.dir().is_err() {
                    continue;
                }
                let mut items = Vec::new();
                if node.dir().is_ok() && !opt.contains('d') {
                    if paths.len() > 1 || recurse {
                        writeln!(out, "{path}:").unwrap();
                    }
                    if opt.contains('a') {
                        items.push((".".into(), id));
                        items.push(("..".into(), node.parent()?));
                    }
                    for name in self.names(id)? {
                        if !name.starts_with('.') || opt.contains(['a', 'A']) {
                            let child = node.dir()?[&name];
                            items.push((name, child));
                        }
                    }
                } else {
                    items.push((path, id));
                }
                if opt.contains('t') {
                    items.sort_by_key(|(_, id)| core::cmp::Reverse(self.nodes[id].mtime));
                } else if opt.contains('S') {
                    items.sort_by_key(|(_, id)| core::cmp::Reverse(self.nodes[id].len()));
                }
                if opt.contains('r') {
                    items.reverse();
                }
                for (name, child) in items {
                    let n = self.node(child)?;
                    if opt.contains('i') {
                        write!(out, "{child} ").unwrap();
                    }
                    if opt.contains('l') {
                        write!(
                            out,
                            "{} {:>2} {:<8} {:<8} {:>8} {} ",
                            permissions(n),
                            self.links(child),
                            identity::name(n.uid),
                            identity::name(n.gid),
                            number(n.len(), opt.contains('h')),
                            n.mtime
                        )
                        .unwrap();
                    }
                    out.push_str(&name);
                    if let Kind::Symlink(link) = &n.kind {
                        if opt.contains('l') {
                            write!(out, " -> {link}").unwrap();
                        } else if opt.contains('F') {
                            out.push('@');
                        }
                    } else if opt.contains('F') {
                        if n.dir().is_ok() {
                            out.push('/');
                        } else if n.mode & 0o111 != 0 {
                            out.push('*');
                        }
                    }
                    out.push('\n');
                    if out.len() > LIMIT {
                        return Err("output too large".into());
                    }
                }
            }
        }
        Ok(())
    }

    fn find(&self, args: &[&str], out: &mut String) -> Result<()> {
        let (path, mut options) = match args.split_first() {
            Some((&path, rest)) if !path.starts_with('-') => (path, rest),
            _ => (".", args),
        };
        let (mut pattern, mut kind, mut depth) = (None, None, MAX_DEPTH);
        while !options.is_empty() {
            match options {
                ["-print", rest @ ..] => options = rest,
                ["-name", value, rest @ ..] if value.len() <= MAX_NAME => {
                    pattern = Some(*value);
                    options = rest;
                }
                ["-type", value, rest @ ..] => {
                    kind = Some(match *value {
                        "f" => '-',
                        "d" => 'd',
                        "l" => 'l',
                        "c" => 'c',
                        _ => return Err(INVALID_ARGS.into()),
                    });
                    options = rest;
                }
                ["-maxdepth", n, rest @ ..] => {
                    depth = n.parse().map_err(|_| INVALID_ARGS)?;
                    options = rest;
                }
                _ => {
                    return Err(
                        "usage: find [PATH] [-name GLOB] [-type f|d|l|c] [-maxdepth N]".into(),
                    )
                }
            }
        }
        for v in self.walk(path, depth, true)? {
            let ty = file_type(self.node(v.id)?).0;
            if kind.is_none_or(|k| k == ty)
                && pattern.is_none_or(|p| matches_name(p, basename(&v.path)))
            {
                writeln!(out, "{}", v.path).unwrap();
            }
        }
        Ok(())
    }

    fn du(&self, args: &[&str], out: &mut String) -> Result<()> {
        let (opts, paths) = flags(args, "sha")?;
        let mut seen = BTreeSet::new();
        let paths = if paths.is_empty() { &["."][..] } else { paths };
        for &path in paths {
            let mut sums = [0usize; MAX_DEPTH + 2];
            for item in self.walk(path, MAX_DEPTH, true)?.iter().rev() {
                let d = item.depth;
                let node = self.node(item.id)?;
                let dir = node.dir().is_ok();
                if !seen.insert(item.id) {
                    continue;
                }
                let n = if dir {
                    core::mem::take(&mut sums[d + 1])
                } else if item.id >= VIRTUAL {
                    0
                } else {
                    node.len()
                };
                sums[d] += n;
                if d == 0 || (!opts.contains('s') && (opts.contains('a') || dir)) {
                    writeln!(out, "{}\t{}", number(n, opts.contains('h')), item.path).unwrap();
                }
            }
        }
        Ok(())
    }

    fn mkdir(&mut self, path: &str, parents: bool, mode: u16) -> Result<()> {
        check_path(path)?;
        if !parents {
            let (base, name) = self.split(path)?;
            self.create(base, name, Kind::Dir(base, Entries::new()), mode)?;
            return Ok(());
        }
        let mut current = if path.starts_with('/') {
            "/".to_string()
        } else {
            ".".to_string()
        };
        let mut names = path.split('/').filter(|s| !s.is_empty()).peekable();
        while let Some(name) = names.next() {
            current = join(&current, name);
            if let Ok(id) = self.lookup(&current, true) {
                self.node(id)?.dir()?;
            } else {
                // Parents must remain writable and searchable by their creator.
                let bits = if names.peek().is_none() {
                    mode
                } else {
                    (0o777 & !self.mask) | 0o300
                };
                self.mkdir(&current, false, bits)?;
            }
        }
        Ok(())
    }

    fn remove(&mut self, cmd: &str, args: &[&str]) -> Result<()> {
        let (opts, paths) = flags(args, if cmd == "rm" { "rfR" } else { "" })?;
        if !opts.contains('f') {
            require(paths)?;
        }
        for &path in paths {
            let (base, name) = match self.split(path) {
                Err(e) if opts.contains('f') && e.ends_with(MISSING) => continue,
                result => result?,
            };
            let Some(&id) = self.node(base)?.dir()?.get(name) else {
                if opts.contains('f') {
                    continue;
                }
                return Err(MISSING.into());
            };
            if self.node(id)?.dir().is_ok() {
                if cmd == "rmdir" {
                    self.unlink(base, name)?;
                    continue;
                }
                if !opts.contains(['r', 'R']) {
                    return Err("is a directory".into());
                }
                if self.descendant(self.cwd, id) {
                    return Err(BUSY.into());
                }
                for item in self.walk(path, MAX_DEPTH, true)?.iter().rev() {
                    let (parent, leaf) = self.split(&item.path)?;
                    self.unlink(parent, leaf)?;
                }
            } else {
                if cmd == "rmdir" || path.ends_with('/') {
                    return Err(NOT_DIR.into());
                }
                self.unlink(base, name)?;
            }
        }
        Ok(())
    }

    fn transfer(&mut self, cmd: &str, args: &[&str]) -> Result<()> {
        let mut mode = 0o755;
        let (opts, paths) = if cmd == "install" {
            if let ["-m", value, tail @ ..] = args {
                mode = octal(value)?;
                (String::new(), tail)
            } else {
                (String::new(), args)
            }
        } else {
            flags(
                args,
                match cmd {
                    "cp" => "rRfn",
                    "ln" => "sf",
                    _ => "fn",
                },
            )?
        };
        let (dst, sources) = paths.split_last().ok_or(INVALID_ARGS)?;
        require(sources)?;
        let is_dir = self
            .lookup(dst, true)
            .is_ok_and(|id| self.nodes[&id].dir().is_ok());
        if (sources.len() > 1 || dst.ends_with('/')) && !is_dir {
            return Err(NOT_DIR.into());
        }
        for &path in sources {
            let dest = if is_dir {
                join(dst, basename(path))
            } else {
                dst.to_string()
            };
            let (parent, name) = self.split(&dest)?;
            let old = self.node(parent)?.dir()?.get(name).copied();
            if cmd == "ln" && opts.contains('s') {
                check_path(path)?;
                if opts.contains('f') && old.is_some() {
                    self.unlink_file(parent, name)?;
                }
                self.create(parent, name, Kind::Symlink(path.into()), 0o777)?;
                continue;
            }
            let id = self.lookup(path, false)?;
            let no_replace = opts
                .rfind(['f', 'n'])
                .is_some_and(|idx| opts.as_bytes()[idx] == b'n');
            if no_replace && old.is_some() && (cmd == "mv" || self.node(id)?.dir().is_err()) {
                continue;
            }
            if Some(id) == old {
                return Err("source and destination are the same file".into());
            }
            let dir = self.node(id)?.dir().is_ok();
            if dir && self.descendant(parent, id) {
                return Err("cannot place a directory inside itself".into());
            }
            match cmd {
                "ln" => {
                    if opts.contains('f') && old.is_some() {
                        self.unlink_file(parent, name)?;
                    }
                    self.hard_link(id, parent, name)?;
                }
                "mv" => self.rename_entry(path, &dest)?,
                _ => {
                    if dir && !opts.contains(['R', 'r']) {
                        return Err("omitting directory, use cp -r".into());
                    }
                    if cmd == "install" {
                        // Installing replaces the destination directory entry,
                        // never the contents or permissions of a symlink target.
                        let source = self.lookup(path, true)?;
                        let data = self.node(source)?.read()?;
                        if old.is_some() {
                            self.unlink_file(parent, name)?;
                        }
                        self.create(parent, name, Kind::File(Arc::new(data)), mode)?;
                    } else {
                        self.copy(path, &dest, opts.contains('f'), no_replace)?;
                    }
                }
            }
        }
        Ok(())
    }

    fn unlink_file(&mut self, parent: Id, leaf: &str) -> Result<()> {
        let id = *self.node(parent)?.dir()?.get(leaf).ok_or(MISSING)?;
        if self.node(id)?.dir().is_ok() {
            return Err("is a directory".into());
        }
        self.unlink(parent, leaf)
    }

    fn copy(&mut self, path: &str, dest: &str, force: bool, no_replace: bool) -> Result<()> {
        let base = path.trim_end_matches('/');
        for entry in self.walk(path, MAX_DEPTH, true)? {
            let suffix = entry.path.strip_prefix(base).ok_or(INVALID)?;
            let dst = format!("{dest}{suffix}");
            let (parent, name) = self.split(&dst)?;
            let old = self.node(parent)?.dir()?.get(name).copied();
            if no_replace && old.is_some() && self.node(entry.id)?.dir().is_err() {
                continue;
            }
            if old == Some(entry.id) {
                return Err("cannot copy onto the same file".into());
            }
            let n = self.node(entry.id)?.clone();
            match n.kind {
                Kind::Dir(..) => {
                    if let Some(child) = old {
                        self.node(child)?.dir()?;
                    } else {
                        self.create(
                            parent,
                            name,
                            Kind::Dir(parent, Entries::new()),
                            0o777 & !self.mask,
                        )?;
                    }
                }
                Kind::Symlink(target) => {
                    if old.is_some() {
                        self.unlink_file(parent, name)?;
                    }
                    self.create(parent, name, Kind::Symlink(target), 0o777)?;
                }
                _ => {
                    n.access(4)?;
                    if force && old.is_some() {
                        self.unlink_file(parent, name)?;
                    }
                    if old.is_none() || force {
                        let data = match n.kind {
                            Kind::File(bytes) => bytes,
                            _ => Arc::new(n.read()?),
                        };
                        self.create(parent, name, Kind::File(data), n.mode & 0o777 & !self.mask)?;
                    } else {
                        // Keep copies distinct in the inode map. Sharing the
                        // immutable buffer avoids a large temporary allocation
                        // for every name referring to a hard-linked source.
                        let target = self.lookup(&dst, true)?;
                        if target == entry.id {
                            return Err("cannot copy onto the same file".into());
                        }
                        if let (Kind::File(source), Kind::File(_)) =
                            (&n.kind, &self.node(target)?.kind)
                        {
                            let node = self.edit(target)?;
                            node.access(2)?;
                            node.kind = Kind::File(source.clone());
                            node.mtime = arch::epoch();
                        } else {
                            self.write(&dst, &n.read()?, false)?;
                        }
                    }
                }
            }
        }
        Ok(())
    }

    fn attributes(&mut self, cmd: &str, args: &[&str]) -> Result<()> {
        let recursive = args.first() == Some(&"-R");
        let (mode, paths) = args[usize::from(recursive)..]
            .split_first()
            .ok_or(INVALID_ARGS)?;
        require(paths)?;
        for &path in paths {
            let ids: Vec<_> = if recursive {
                self.walk(path, MAX_DEPTH, true)?
                    .into_iter()
                    .filter(|v| !matches!(self.nodes[&v.id].kind, Kind::Symlink(_)))
                    .map(|v| v.id)
                    .collect()
            } else {
                vec![self.lookup(path, true)?]
            };
            for id in ids {
                let mask = self.mask;
                let node = self.edit(id)?;
                let root = identity::uid() == 0;
                if !root && node.uid != identity::uid() {
                    return Err(DENIED.into());
                }
                match cmd {
                    "chmod" => node.mode = chmod(node.mode, mode, mask)?,
                    "chgrp" => {
                        let group = owner(mode)?;
                        if !root && identity::gid() != group {
                            return Err(DENIED.into());
                        }
                        node.gid = group;
                    }
                    _ => {
                        if !root {
                            return Err(DENIED.into());
                        }
                        let (who, group) = mode.split_once(':').unwrap_or((mode, ""));
                        if !who.is_empty() {
                            node.uid = owner(who)?;
                        }
                        if !group.is_empty() {
                            node.gid = owner(group)?;
                        }
                    }
                }
            }
        }
        Ok(())
    }
}

pub(super) fn run(fs: &mut Fs, args: &[&str], input: &str) -> Result<String> {
    let (&cmd, args) = args.split_first().ok_or(INVALID_ARGS)?;
    let mut out = String::new();
    let disk_used = fs.used();
    let t = &mut fs.tree;
    match cmd {
        "pwd" if args.is_empty() || args == ["-P"] => writeln!(out, "{}", t.path(t.cwd)?).unwrap(),
        "cd" => {
            let to = match args {
                [] if identity::uid() == 0 => t.lookup("/root", true)?,
                [] => t.lookup("/home/student", true)?,
                ["-"] => t.prev,
                _ => t.lookup(one(args)?, true)?,
            };
            t.node(to)?.dir()?;
            t.node(to)?.access(1)?;
            t.prev = t.cwd;
            t.cwd = to;
            if args == ["-"] {
                writeln!(out, "{}", t.path(to)?).unwrap();
            }
        }
        "ls" | "dir" => t.ls(args, &mut out)?,
        "find" => t.find(args, &mut out)?,
        "tree" => {
            let (opts, paths) = flags(args, "a")?;
            let path = if paths.is_empty() { "." } else { one(paths)? };
            for item in t.walk(path, MAX_DEPTH, opts.contains('a'))? {
                let name = if item.depth == 0 {
                    path
                } else {
                    basename(&item.path)
                };
                let suffix = if item.depth > 0 && t.node(item.id)?.dir().is_ok() {
                    "/"
                } else {
                    ""
                };
                writeln!(out, "{:w$}{name}{suffix}", "", w = item.depth * 2).unwrap();
            }
        }
        "stat" | "file" => {
            let (opts, paths) = flags(args, "L")?;
            require(paths)?;
            for &path in paths {
                let id = t.lookup(path, opts.contains('L'))?;
                let n = t.node(id)?;
                let desc = if cmd == "file" {
                    match &n.kind {
                        Kind::Virtual(read) if read().starts_with(b"\x7fELF") => "ELF",
                        Kind::File(data) if data.is_empty() => "empty",
                        Kind::File(data) if data.starts_with(b"\x7fELF") => "ELF",
                        Kind::File(data) if data.starts_with(b"#!") => "script",
                        Kind::File(data)
                            if core::str::from_utf8(data).is_ok() && !data.contains(&0) =>
                        {
                            "UTF-8 text"
                        }
                        Kind::File(_) => "data",
                        _ => file_type(n).1,
                    }
                } else {
                    file_type(n).1
                };
                writeln!(out, "{path}: {desc}").unwrap();
                if cmd == "stat" {
                    writeln!(out, "  Inode: {id}  Links: {}  Size: {}  Modified: {}\n  Mode: {:04o} {}  Uid: {} ({})  Gid: {} ({})",
                        t.links(id), n.len(), n.mtime, n.mode, permissions(n), n.uid, identity::name(n.uid), n.gid, identity::name(n.gid)).unwrap();
                }
                if out.len() > LIMIT {
                    return Err("output too large".into());
                }
            }
        }
        "realpath" | "readlink" => {
            let (opts, paths) = flags(args, "f")?;
            require(paths)?;
            for &path in paths {
                if cmd == "realpath" || opts.contains('f') {
                    writeln!(out, "{}", t.canonical(path)?).unwrap();
                } else if let Kind::Symlink(target) = &t.node(t.lookup(path, false)?)?.kind {
                    writeln!(out, "{target}").unwrap();
                } else {
                    return Err("not a symbolic link".into());
                }
                if out.len() > LIMIT {
                    return Err("output too large".into());
                }
            }
        }
        "umask" => {
            if args.is_empty() {
                writeln!(out, "{:04o}", t.mask).unwrap();
            } else {
                t.mask = octal(one(args)?)? & 0o777;
            }
        }
        "du" => t.du(args, &mut out)?,
        "df" => {
            let (opts, paths) = flags(args, "h")?;
            for path in paths {
                t.lookup(path, true)?;
            }
            let cap = fs.disk.capacity();
            let used = disk_used;
            let human = opts.contains('h');
            let name = if fs.disk.sectors == 0 {
                "ramfs"
            } else {
                "/dev/vda"
            };
            writeln!(
                out,
                "Filesystem  {}  Used  Available  Use%  Mounted on\n{name}  {}  {}  {}  {}%  /",
                if human { "Size" } else { "Bytes" },
                number(cap, human),
                number(used, human),
                number(cap - used, human),
                (used * 100).div_ceil(cap)
            )
            .unwrap();
        }
        "lsblk" if args.is_empty() => {
            let n = crate::devices::block_count();
            out.push_str("NAME  SIZE  TYPE  MOUNTPOINT\n");
            if n > 0 {
                let mp = if fs.disk.sectors > 0 { "/" } else { "-" };
                writeln!(
                    out,
                    "vda   {}  disk  {mp}",
                    number(n.saturating_mul(512), true)
                )
                .unwrap();
            }
            if crate::swap::available() {
                writeln!(
                    out,
                    "vdb   16M  disk  {}",
                    if crate::swap::active() { "[SWAP]" } else { "-" }
                )
                .unwrap();
            }
        }
        "mount" if args.is_empty() => {
            out.push_str(if fs.disk.sectors == 0 {
                "ramfs on / type ramfs (rw,volatile)\n"
            } else {
                "/dev/vda on / type rustfs (rw,sync)\n"
            });
            out.push_str("proc on /proc type procfs (ro)\ndev on /dev type devfs (ro)\n");
        }
        "sync" if args.is_empty() => fs.disk.verify(t)?,
        "write" | "append" => {
            let (path, rest) = args.split_first().ok_or(INVALID_ARGS)?;
            let text = if rest.is_empty() {
                input.to_string()
            } else {
                rest.join(" ")
            };
            fs.change(|t| t.write(path, text.as_bytes(), cmd == "append"))?;
        }
        "mkdir" => {
            let mut paths = args;
            let mut parents = false;
            let mut mode = 0o777 & !t.mask;
            while let Some((&flag, rest)) = paths.split_first() {
                match flag {
                    "-p" => parents = true,
                    "-m" | "-pm" => {
                        parents |= flag == "-pm";
                        let (value, tail) = rest.split_first().ok_or(INVALID_MODE)?;
                        mode = octal(value)?;
                        paths = tail;
                        continue;
                    }
                    "--" => {
                        paths = rest;
                        break;
                    }
                    arg if arg.starts_with("-m") => mode = octal(&arg[2..])?,
                    arg if arg.starts_with('-') && arg != "-" => return Err(INVALID_ARGS.into()),
                    _ => break,
                }
                paths = rest;
            }
            require(paths)?;
            fs.change(|t| {
                for path in paths {
                    t.mkdir(path, parents, mode)?;
                }
                Ok(())
            })?;
        }
        "touch" => {
            let (opt, paths) = flags(args, "c")?;
            require(paths)?;
            fs.change(|t| {
                for &path in paths {
                    let id = if opt.contains('c') {
                        match t.lookup(path, true) {
                            Err(e) if e.ends_with(MISSING) => continue,
                            result => result?,
                        }
                    } else {
                        t.file_id(path)?
                    };
                    let node = t.edit(id)?;
                    if identity::uid() != node.uid {
                        node.access(2)?;
                    }
                    node.mtime = arch::epoch();
                }
                Ok(())
            })?;
        }
        "truncate" => {
            let ["-s", length, path] = args else {
                return Err("usage: truncate -s SIZE PATH".into());
            };
            let length: usize = length.parse().map_err(|_| INVALID_ARGS)?;
            if length > fs.disk.capacity() {
                return Err(FULL.into());
            }
            fs.change(|t| {
                let id = t.file_id(path)?;
                let n = t.edit(id)?;
                n.access(2)?;
                let Kind::File(bytes) = &mut n.kind else {
                    return Err("not a regular file".into());
                };
                Arc::make_mut(bytes).resize(length, 0);
                n.mtime = arch::epoch();
                Ok(())
            })?;
        }
        "rm" | "rmdir" | "unlink" => fs.change(|t| t.remove(cmd, args))?,
        "mv" | "ln" | "cp" | "install" => fs.change(|t| t.transfer(cmd, args))?,
        "chmod" | "chown" | "chgrp" => fs.change(|t| t.attributes(cmd, args))?,
        _ => return Err(INVALID_ARGS.into()),
    }
    if out.len() > LIMIT {
        return Err("output too large".into());
    }
    Ok(out)
}
