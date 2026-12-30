//! Tests for the kernel loader, compiled on the host by tests/dynamic.py.
//! Both fixtures are actual stripped rust-lld outputs. The mock VFS only
//! accepts the intended lookup and cannot reach the host filesystem.
extern crate alloc;

#[path = "../src/dynamic.rs"]
mod dynamic;

const PIE: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/dynhello"));
const LIB: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/liblesson.so"));
mod fs {
    pub fn read(path: &str) -> Result<Vec<u8>, ()> {
        match path {
            "/lib/liblesson.so" => Ok(super::LIB.to_vec()),
            "/lib/libabsent.so" => Err(()),
            _ => panic!("unexpected library lookup {path}"),
        }
    }
}

fn word(raw: &[u8], offset: usize) -> usize {
    u64::from_le_bytes(raw[offset..offset + 8].try_into().unwrap()) as usize
}

fn headers(raw: &[u8]) -> impl Iterator<Item = &[u8]> {
    let start = word(raw, 32);
    let count = u16::from_le_bytes(raw[56..58].try_into().unwrap()) as usize;
    raw[start..start + 56 * count].chunks(56)
}

// Resolve the file offset independently from the loader. Do not rely on
// compiler-specific function addresses or a section header table.
fn file_offset(raw: &[u8], addr: usize) -> usize {
    let h = headers(raw)
        .find(|h| {
            let start = word(h, 16);
            h[0] == 1 && (start..start + word(h, 32)).contains(&addr)
        })
        .unwrap();
    word(h, 8) + (addr - word(h, 16))
}
fn table(raw: &[u8], tag: usize) -> usize {
    let h = headers(raw).find(|h| h[0] == 2).unwrap();
    let start = word(h, 8);
    let field = raw[start..start + word(h, 32)]
        .chunks(16)
        .find(|d| word(d, 0) == tag)
        .unwrap();
    file_offset(raw, word(field, 8))
}
fn replace(haystack: &mut [u8], before: &[u8], after: &[u8]) {
    let pos = haystack
        .windows(before.len())
        .position(|s| s == before)
        .unwrap();
    haystack[pos..pos + before.len()].copy_from_slice(after);
}
fn rejected(image: &[u8], reason: &str) {
    assert_eq!(dynamic::prepare(image).err(), Some(reason));
}

#[test]
fn two_images_three_relocations() {
    let (entry, segments) = dynamic::prepare(PIE).unwrap();
    let app = 0x4000_0000;
    let lib = 0x4100_0000;
    assert_eq!(entry, app + word(PIE, 24));
    assert!(dynamic::ldd(PIE)
        .unwrap()
        .contains("liblesson.so => /lib/liblesson.so"));
    let segment = |addr| {
        segments
            .iter()
            .find(|s| (s.va..s.va + s.data.len()).contains(&addr))
            .unwrap()
    };
    let load = |addr| word(&segment(addr).data, addr - segment(addr).va);
    assert_eq!(segment(entry).flags, 5);
    for (raw, bias, tag, kind) in [(PIE, app, 7, 2), (PIE, app, 23, 5), (LIB, lib, 7, 3)] {
        let rec = table(raw, tag);
        let slot = bias + word(raw, rec);
        assert_eq!(word(raw, rec + 8) as u32, kind);
        assert_eq!(segment(slot).flags, 4, "RELRO slot is not read-only");
        let value = load(slot);
        assert!(value >= lib);
        match kind {
            2 => assert_eq!(load(value), 1, "imported data value"),
            5 => assert_eq!(segment(value).flags, 5, "PLT points to library code"),
            3 => assert_eq!(value, lib + word(raw, rec + 16), "library call target"),
            _ => unreachable!(),
        }
    }
}

#[test]
fn missing_library_and_symbol() {
    let mut missing = PIE.to_vec();
    replace(&mut missing, b"liblesson.so", b"libabsent.so");
    rejected(&missing, "missing or unreadable shared library");
    assert!(dynamic::ldd(&missing).is_err());
    let mut unresolved = PIE.to_vec();
    replace(&mut unresolved, b"lesson_mul", b"lesson_bad");
    rejected(&unresolved, "undefined dynamic symbol");
    assert!(dynamic::prepare(PIE).is_ok());
}

#[test]
fn unsafe_library_name_never_reaches_vfs() {
    let mut bad = PIE.to_vec();
    replace(&mut bad, b"liblesson.so", b"../lesson.so");
    rejected(&bad, "invalid shared library name");
}

#[test]
fn bad_relocation_does_not_write_text() {
    let rela = table(PIE, 7);
    let mut bad = PIE.to_vec();
    bad[rela..rela + 8].copy_from_slice(&(word(PIE, 24) & !7).to_le_bytes());
    rejected(&bad, "invalid dynamic relocation target");
    let mut unsupported = PIE.to_vec();
    unsupported[rela + 8..rela + 12].copy_from_slice(&99u32.to_le_bytes());
    rejected(&unsupported, "unsupported RISC-V relocation");
}

#[test]
fn malformed_tables_and_entry_points() {
    assert!(dynamic::prepare(&PIE[..128]).is_err());
    rejected(LIB, "invalid dynamic entry point");
    let mut image = PIE.to_vec();
    image[32..40].fill(0xff);
    rejected(&image, "invalid dynamic ELF");
    let mut bad_size = PIE.to_vec();
    let hash = table(PIE, 4);
    bad_size[hash + 4..hash + 8].fill(0xff);
    rejected(&bad_size, "dynamic ELF resource limit");
}

#[test]
fn reject_writable_code_and_overlapping_segments() {
    let text = headers(PIE).find(|h| h[0] == 1 && h[4] == 5).unwrap();
    let offset = text.as_ptr() as usize - PIE.as_ptr() as usize;
    let mut image = PIE.to_vec();
    image[offset + 4] = 7;
    rejected(&image, "invalid dynamic ELF");
    let mut overlap = PIE.to_vec();
    let start = word(text, 16) % 4096;
    overlap[offset + 16..offset + 24].copy_from_slice(&start.to_le_bytes());
    rejected(&overlap, "overlapping ELF load pages");
}
