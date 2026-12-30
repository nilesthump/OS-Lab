//! Eager RV64 ELF linking. Decode through PT_LOAD and PT_DYNAMIC only. All
//! relocation targets are checked offsets into the owning image's private
//! buffer, never supervisor pointers. Publish the buffers only after binding.
use crate::fs;
use alloc::{
    collections::{BTreeMap, BTreeSet},
    format,
    string::{String, ToString},
    vec,
    vec::Vec,
};
use core::fmt::Write;

type Res<T> = Result<T, &'static str>;
const BAD: &str = "invalid dynamic ELF";
const LIMIT: &str = "dynamic ELF resource limit";
const BASE: usize = 0x4000_0000;
const STRIDE: usize = 0x0100_0000;
const MAX_OBJECTS: usize = 16;
const PAGE: usize = 4096;
const MAX_SYMBOLS: usize = 512;
const MAX_RELOCATIONS: usize = 2048;
const DT_NEEDED: usize = 1;
const DT_HASH: usize = 4;
const DT_STRTAB: usize = 5;
const DT_SYMTAB: usize = 6;
const DT_RELA: usize = 7;
const DT_RELASZ: usize = 8;
const DT_RELAENT: usize = 9;
const DT_STRSZ: usize = 10;
const DT_SYMENT: usize = 11;
const DT_SONAME: usize = 14;
const DT_PLTREL: usize = 20;
const DT_JMPREL: usize = 23;
const DT_PLTRELSZ: usize = 2;

pub struct Segment {
    pub va: usize,
    pub data: Vec<u8>,
    pub flags: u8,
}

struct Load {
    start: usize,
    offset: usize,
    filesz: usize,
    memsz: usize,
    flags: u8,
}

fn at(bytes: &[u8], start: usize, size: usize) -> Res<&[u8]> {
    bytes
        .get(start..start.checked_add(size).ok_or(BAD)?)
        .ok_or(BAD)
}
// These readers operate only on complete, fixed-size ELF records.
fn word(b: &[u8], pos: usize) -> usize {
    u64::from_le_bytes(b[pos..pos + 8].try_into().unwrap()) as usize
}
fn u32at(b: &[u8], pos: usize) -> usize {
    u32::from_le_bytes(b[pos..pos + 4].try_into().unwrap()) as usize
}
fn u16at(b: &[u8], pos: usize) -> usize {
    u16::from_le_bytes([b[pos], b[pos + 1]]) as usize
}
fn string(table: &[u8], offset: usize) -> Res<&str> {
    let tail = table.get(offset..).ok_or(BAD)?;
    let end = tail.iter().take(256).position(|&b| b == 0).ok_or(BAD)?;
    core::str::from_utf8(&tail[..end]).map_err(|_| BAD)
}
fn page(x: usize) -> usize {
    x & !(PAGE - 1)
}

#[derive(Clone, Copy)]
struct Definition {
    address: usize,
    function: bool,
}
struct Symbol {
    name: String,
    binding: u8,
    definition: Option<Definition>,
}
struct Relocation {
    slot: usize,
    index: usize,
    kind: u32,
    addend: isize,
}
struct Object {
    name: String,
    base: usize,
    entry: usize,
    needed: Vec<String>,
    segments: Vec<Segment>,
    symbols: Vec<Symbol>,
    relocations: Vec<Relocation>,
    relro: Option<(usize, usize)>,
}

fn parse(elf: &[u8], index: usize, name: &str, pages: &mut usize) -> Res<Object> {
    let header = at(elf, 0, 64)?;
    if !header.starts_with(b"\x7fELF\x02\x01\x01")
        || header[16..20] != [3, 0, 243, 0]
        || u32at(header, 20) != 1
        || u16at(header, 52) != 64
        || u16at(header, 54) != 56
    {
        return Err(BAD);
    }
    let base = BASE + index * STRIDE;
    let count = u16at(header, 56);
    if count > 64 {
        return Err(LIMIT);
    }
    let mut loads = Vec::<Load>::new();
    let mut dynamic = None;
    let mut relro = None;
    for h in at(elf, word(header, 32), count * 56)?.as_chunks::<56>().0 {
        let (offset, start, filesz, memsz) = (word(h, 8), word(h, 16), word(h, 32), word(h, 40));
        let flags = u32at(h, 4);
        let end = start.checked_add(memsz).ok_or(BAD)?;
        match u32at(h, 0) {
            1 => {
                let align = word(h, 48);
                if end > STRIDE
                    || filesz > memsz
                    || !matches!(flags, 4..=6)
                    || align > STRIDE
                    || (align > 1 && (!align.is_power_of_two() || offset % align != start % align))
                {
                    return Err(BAD);
                }
                at(elf, offset, filesz)?;
                if memsz == 0 {
                    continue;
                }
                if loads
                    .iter()
                    .any(|l| page(start) < l.start + l.memsz && page(l.start) < end)
                {
                    return Err("overlapping ELF load pages");
                }
                *pages = pages
                    .checked_sub((end - page(start)).div_ceil(PAGE))
                    .ok_or(LIMIT)?;
                loads.push(Load {
                    start,
                    offset,
                    filesz,
                    memsz,
                    flags: flags as u8,
                });
            }
            2 => {
                if dynamic.replace((start, filesz, offset)).is_some()
                    || filesz > memsz
                    || filesz > 4096
                    || filesz % 16 != 0
                {
                    return Err(BAD);
                }
            }
            3 | 7 => return Err("ELF interpreter and TLS not supported"),
            0x6474_e551 if flags & 1 != 0 => return Err("executable stack not supported"),
            0x6474_e552 => {
                if end > STRIDE
                    || relro
                        .replace((base + page(start), base + end.next_multiple_of(PAGE)))
                        .is_some()
                {
                    return Err(BAD);
                }
            }
            _ => {}
        }
    }
    // Dynamic pointers are link-time virtual addresses, not file offsets.
    // Tables must come from initialized file bytes, never the zero tail.
    let file = |va: usize, n: usize| -> Res<&[u8]> {
        let end = va.checked_add(n).ok_or(BAD)?;
        let l = loads
            .iter()
            .find(|l| l.start <= va && end <= l.start + l.filesz)
            .ok_or(BAD)?;
        at(elf, l.offset + (va - l.start), n)
    };
    let (va, size, off) = dynamic.ok_or("missing PT_DYNAMIC")?;
    let entries = file(va, size)?;
    if entries.as_ptr() != at(elf, off, size)?.as_ptr() {
        return Err(BAD);
    }
    let mut tags = BTreeMap::new();
    let mut deps = Vec::new();
    let mut terminated = false;
    for d in entries.as_chunks::<16>().0 {
        let (key, value) = (word(d, 0), word(d, 8));
        match key {
            0 => {
                terminated = true;
                break;
            }
            DT_NEEDED => deps.push(value),
            DT_HASH | DT_STRTAB | DT_SYMTAB | DT_STRSZ | DT_SYMENT | DT_SONAME | DT_RELA
            | DT_RELASZ | DT_RELAENT | DT_PLTREL | DT_JMPREL | DT_PLTRELSZ => {
                if tags.insert(key, value).is_some() {
                    return Err(BAD);
                }
            }
            30 if value & 4 != 0 => return Err("text relocations are not supported"),
            // PLTGOT, DEBUG, BIND_NOW, FLAGS, GNU_HASH, RELACOUNT, FLAGS_1.
            3 | 21 | 24 | 30 | 0x6fff_fef5 | 0x6fff_fff9 | 0x6fff_fffb => {}
            _ => return Err("unsupported dynamic ELF tag"),
        }
    }
    if !terminated {
        return Err(BAD);
    }
    let tag = |k| tags.get(&k).copied().ok_or(BAD);
    let strings = file(tag(DT_STRTAB)?, tag(DT_STRSZ)?)?;
    if strings.first() != Some(&0) || tag(DT_SYMENT)? != 24 {
        return Err(BAD);
    }
    if let Some(&soname) = tags.get(&DT_SONAME) {
        if index != 0 && string(strings, soname)? != name {
            return Err("shared library SONAME mismatch");
        }
    }
    let mut needed = Vec::new();
    for id in deps {
        let name = string(strings, id)?;
        if name.is_empty()
            || name.starts_with('.')
            || !name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._+-".contains(&b))
        {
            return Err("invalid shared library name");
        }
        needed.push(name.to_string());
    }

    // SysV DT_HASH.nchain is the dynamic symbol count. Resolution below uses
    // a bounded kernel map, so no traversal of user-controlled hash chains.
    let hash = file(tag(DT_HASH)?, 8)?;
    let (buckets, nsyms) = (u32at(hash, 0), u32at(hash, 4));
    if nsyms == 0 || nsyms > MAX_SYMBOLS || buckets == 0 || buckets > MAX_SYMBOLS * 2 {
        return Err(LIMIT);
    }
    file(tag(DT_HASH)?, 8 + (buckets + nsyms) * 4)?;
    let mut symbols = Vec::new();
    for rec in file(tag(DT_SYMTAB)?, nsyms * 24)?.as_chunks::<24>().0 {
        let (binding, kind, section) = (rec[4] >> 4, rec[4] & 15, u16at(rec, 6));
        if binding > 2 || kind > 2 || rec[5] != 0 || section >= 0xff00 {
            return Err("unsupported dynamic symbol");
        }
        let definition = if section != 0 {
            let value = word(rec, 8);
            let end = value.checked_add(word(rec, 16).max(1)).ok_or(BAD)?;
            let l = loads
                .iter()
                .find(|l| l.start <= value && end <= l.start + l.memsz)
                .ok_or(BAD)?;
            if kind == 2 && (l.flags & 1 == 0 || value % 2 != 0) {
                return Err(BAD);
            }
            Some(Definition {
                address: base + value,
                function: l.flags & 1 != 0 && kind != 1,
            })
        } else {
            None
        };
        symbols.push(Symbol {
            name: string(strings, u32at(rec, 0))?.into(),
            binding,
            definition,
        });
    }
    let mut relocations = Vec::new();
    let mut targets = BTreeSet::new();
    for (ptr, len) in [(DT_RELA, DT_RELASZ), (DT_JMPREL, DT_PLTRELSZ)] {
        if !tags.contains_key(&ptr) && !tags.contains_key(&len) {
            continue;
        }
        if ptr == DT_RELA && tag(DT_RELAENT)? != 24
            || ptr == DT_JMPREL && tag(DT_PLTREL)? != DT_RELA
        {
            return Err("expected ELF64 RELA");
        }
        let size = tag(len)?;
        if size % 24 != 0 || size / 24 > MAX_RELOCATIONS - relocations.len() {
            return Err(LIMIT);
        }
        for r in file(tag(ptr)?, size)?.as_chunks::<24>().0 {
            let slot = word(r, 0);
            let info = word(r, 8);
            let kind = info as u32;
            if kind == 0 {
                continue;
            }
            if slot > STRIDE - 8
                || slot % 8 != 0
                || !targets.insert(slot)
                || !loads
                    .iter()
                    .any(|l| l.flags & 2 != 0 && l.start <= slot && slot + 8 <= l.start + l.memsz)
            {
                return Err("invalid dynamic relocation target");
            }
            relocations.push(Relocation {
                slot: base + slot,
                index: info >> 32,
                kind,
                addend: word(r, 16) as isize,
            });
        }
    }
    let entry = base.checked_add(word(header, 24)).ok_or(BAD)?;
    let mut segments = Vec::new();
    for l in loads {
        let mut data = vec![0u8; l.memsz];
        data[..l.filesz].copy_from_slice(at(elf, l.offset, l.filesz)?);
        segments.push(Segment {
            va: base + l.start,
            data,
            flags: l.flags,
        });
    }
    Ok(Object {
        name: name.into(),
        base,
        entry,
        segments,
        symbols,
        relocations,
        relro,
        needed,
    })
}

type Scope = BTreeMap<String, Definition>;
impl Object {
    fn relocate(&mut self, scope: &Scope) -> Res<()> {
        for r in &self.relocations {
            let value = match r.kind {
                // R_RISCV_RELATIVE = load bias + addend.
                3 if r.index == 0 => {
                    let addr = self.base.checked_add_signed(r.addend).ok_or(BAD)?;
                    if !self
                        .segments
                        .iter()
                        .any(|s| (s.va..s.va + s.data.len()).contains(&addr))
                    {
                        return Err(BAD);
                    }
                    addr
                }
                // R_RISCV_64 = symbol + addend; JUMP_SLOT = symbol.
                2 | 5 => {
                    let sym = self.symbols.get(r.index).ok_or(BAD)?;
                    let def = if sym.binding == 0 {
                        sym.definition
                    } else {
                        scope.get(&sym.name).copied()
                    };
                    match def {
                        None if sym.binding == 2 && r.kind == 2 => r.addend as usize,
                        None => return Err("undefined dynamic symbol"),
                        Some(d) if r.kind == 5 => {
                            if !d.function || d.address % 2 != 0 || r.addend != 0 {
                                return Err("invalid PLT symbol");
                            }
                            d.address
                        }
                        Some(d) => d.address.checked_add_signed(r.addend).ok_or(BAD)?,
                    }
                }
                _ => return Err("unsupported RISC-V relocation"),
            };
            let seg = self
                .segments
                .iter_mut()
                .find(|s| s.va <= r.slot && r.slot + 8 <= s.va + s.data.len() && s.flags & 2 != 0)
                .ok_or("relocation outside writable segment")?;
            let i = r.slot - seg.va;
            seg.data[i..i + 8].copy_from_slice(&value.to_le_bytes());
        }
        // Our bundled linker separates RELRO at page boundaries. Seal the
        // relocated GOT and function pointers before the first user instruction.
        if let Some((start, end)) = self.relro {
            for seg in &mut self.segments {
                if start < seg.va + seg.data.len() && page(seg.va) < end {
                    if page(seg.va) < start || seg.va + seg.data.len() > end {
                        return Err("partial RELRO segments not supported");
                    }
                    seg.flags &= !2;
                }
            }
        }
        Ok(())
    }
}

fn link(elf: &[u8]) -> Res<Vec<Object>> {
    let mut pages = 1024 - 16; // Leave room for the user stack.
    let mut objects = vec![parse(elf, 0, "", &mut pages)?];
    let mut seen = BTreeSet::new();
    let mut cursor = 0;
    while cursor < objects.len() {
        for dep in core::mem::take(&mut objects[cursor].needed) {
            if !seen.insert(dep.clone()) {
                continue;
            }
            if objects.len() >= MAX_OBJECTS {
                return Err(LIMIT);
            }
            let bytes = fs::read(&format!("/lib/{dep}"))
                .map_err(|_| "missing or unreadable shared library")?;
            let object = parse(&bytes, objects.len(), &dep, &mut pages)?;
            objects.push(object);
        }
        cursor += 1;
    }
    let mut scope = Scope::new();
    for obj in &objects {
        for symbol in &obj.symbols {
            if let Some(def) = symbol.definition {
                if symbol.binding != 0 && !symbol.name.is_empty() {
                    scope.entry(symbol.name.clone()).or_insert(def);
                }
            }
        }
    }
    for obj in &mut objects {
        obj.relocate(&scope)?;
    }
    Ok(objects)
}

pub fn prepare(elf: &[u8]) -> Res<(usize, Vec<Segment>)> {
    let images = link(elf)?;
    let main = &images[0];
    let entry = main.entry;
    if entry % 2 != 0
        || !main
            .segments
            .iter()
            .any(|s| s.flags & 1 != 0 && (s.va..s.va + s.data.len()).contains(&entry))
    {
        return Err("invalid dynamic entry point");
    }
    Ok((entry, images.into_iter().flat_map(|o| o.segments).collect()))
}

pub fn ldd(elf: &[u8]) -> Res<String> {
    if elf.len() >= 64 && elf.starts_with(b"\x7fELF\x02\x01\x01") && elf[16..20] == [2, 0, 243, 0] {
        return Ok("statically linked\n".into());
    }
    let images = link(elf)?;
    let mut out = String::new();
    for object in images.iter().skip(1) {
        let _ = writeln!(
            out,
            "{} => /lib/{} (0x{:08x})",
            object.name, object.name, object.base
        );
    }
    if out.is_empty() {
        out.push_str("no shared libraries\n");
    }
    Ok(out)
}
