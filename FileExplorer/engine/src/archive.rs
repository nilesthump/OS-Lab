//! In-memory ZIP32 for this partition. Each directory has an explicit record,
//! even when empty. Nested archives and virtual shortcuts are opaque bytes.
//! Preview reads only headers. Extraction checks the total before inflating.

use crate::CAPACITY;
use flate2::{read::DeflateEncoder, Compression, Decompress, FlushDecompress, Status};
use std::io::Read;

const BAD: &str = "压缩包已损坏或格式不受支持";
const FULL: &str = "分区剩余空间不足";
const UTF8: u16 = 1 << 11;
const LOCAL: usize = 30;
const CENTRAL: usize = 46;
const END: usize = 22;

#[derive(Debug, PartialEq, Eq)]
pub struct Entry {
    pub path: String,
    pub data: Option<Vec<u8>>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Info {
    pub path: String,
    pub size: u64,
    pub folder: bool,
}

fn validate(path: &str) -> Result<(), String> {
    if path.contains(['\\', ':'])
        || path.chars().any(char::is_control)
        || path.split('/').any(|s| matches!(s, "" | "." | ".."))
    {
        return Err("压缩包中的相对路径无效".into());
    }
    Ok(())
}

pub fn pack(entries: &[Entry], limit: u64) -> Result<Vec<u8>, String> {
    // Reserve the ZIP64 sentinel. The 256 MiB quota bounds every byte offset.
    if entries.len() >= u16::MAX as usize {
        return Err("单个 ZIP 最多容纳 65534 个文件及文件夹".into());
    }
    let count = entries.len() as u16;
    let mut budget = limit.min(CAPACITY).checked_sub(END as u64).ok_or(FULL)?;
    let mut remaining = CAPACITY;
    let mut body = Vec::new();
    let mut index = Vec::new();
    for entry in entries {
        validate(&entry.path)?;
        let mut name = entry.path.clone();
        let folder = entry.data.is_none();
        if folder {
            name.push('/');
        }
        let name_len = u16::try_from(name.len()).map_err(|_| "压缩包中的路径过长")?;
        let raw = entry.data.as_deref().unwrap_or_default();
        remaining = remaining.checked_sub(raw.len() as u64).ok_or(FULL)?;
        budget = budget
            .checked_sub((LOCAL + CENTRAL + 2 * name.len()) as u64)
            .ok_or(FULL)?;

        // Stop if the stream cannot beat Stored or cannot fit in the partition.
        let mut deflated = Vec::new();
        if raw.len() > 8 {
            DeflateEncoder::new(raw, Compression::fast())
                .take(budget.min(raw.len() as u64) + 1)
                .read_to_end(&mut deflated)
                .map_err(|_| "压缩数据失败")?;
        }
        let (method, payload) = if !deflated.is_empty() && deflated.len() < raw.len() {
            (8u16, deflated.as_slice())
        } else {
            (0u16, raw)
        };
        budget = budget.checked_sub(payload.len() as u64).ok_or(FULL)?;

        let start = body.len();
        body.extend(b"PK\x03\x04");
        body.extend(20u16.to_le_bytes());
        body.extend(UTF8.to_le_bytes());
        body.extend(method.to_le_bytes());
        body.extend([0, 0, 33, 0]); // DOS epoch, 1980-01-01
        body.extend(crc32fast::hash(raw).to_le_bytes());
        body.extend((payload.len() as u32).to_le_bytes());
        body.extend((raw.len() as u32).to_le_bytes());
        body.extend(name_len.to_le_bytes());
        body.extend([0, 0]); // no extra fields

        index.extend(b"PK\x01\x02");
        index.extend(20u16.to_le_bytes());
        index.extend_from_slice(&body[start + 4..]); // shared header fields
        index.extend([0; 6]); // no comments, single disk, no internal attributes
        index.extend(if folder { 0x10u32 } else { 0 }.to_le_bytes());
        index.extend((start as u32).to_le_bytes());
        index.extend_from_slice(name.as_bytes());
        body.extend_from_slice(name.as_bytes());
        body.extend_from_slice(payload);
    }
    let offset = body.len() as u32;
    body.extend_from_slice(&index);
    body.extend(b"PK\x05\x06");
    body.extend([0; 4]);
    body.extend(count.to_le_bytes());
    body.extend(count.to_le_bytes());
    body.extend((index.len() as u32).to_le_bytes());
    body.extend(offset.to_le_bytes());
    body.extend([0, 0]);
    Ok(body)
}

struct Record<'a> {
    info: Info,
    packed: &'a [u8],
    method: u16,
    crc: u32,
}

fn take<'a>(bytes: &mut &'a [u8], len: usize) -> Result<&'a [u8], String> {
    let (head, tail) = bytes.split_at_checked(len).ok_or(BAD)?;
    *bytes = tail;
    Ok(head)
}

// Offsets below are within fixed-size, length-checked ZIP structures.
fn word(header: &[u8], i: usize) -> u16 {
    u16::from_le_bytes([header[i], header[i + 1]])
}

fn dword(header: &[u8], i: usize) -> u32 {
    u32::from_le_bytes([header[i], header[i + 1], header[i + 2], header[i + 3]])
}

fn records(bytes: &[u8], limit: u64) -> Result<Vec<Record<'_>>, String> {
    let (archive, end) = bytes.split_at(bytes.len().checked_sub(END).ok_or(BAD)?);
    let count = word(end, 10);
    if &end[..8] != b"PK\x05\x06\0\0\0\0"
        || count == u16::MAX
        || word(end, 8) != count
        || word(end, 20) != 0
        || bytes.len() as u64 > CAPACITY
    {
        return Err(BAD.into());
    }
    let offset = dword(end, 16) as usize;
    let (mut body, mut index) = archive.split_at_checked(offset).ok_or(BAD)?;
    if index.len() != dword(end, 12) as usize || index.len() < count as usize * CENTRAL {
        return Err(BAD.into());
    }

    // Our writer emits matching headers in physical order without gaps. Check
    // both copies, so records can never overlap or point into the index.
    let mut result = Vec::with_capacity(count as usize);
    let mut remaining = limit.min(CAPACITY);
    for _ in 0..count {
        let header = take(&mut index, CENTRAL)?;
        if &header[..4] != b"PK\x01\x02"
            || header[30..36] != [0; 6]
            || dword(header, 42) as usize != offset - body.len()
        {
            return Err(BAD.into());
        }
        let local = take(&mut body, LOCAL)?;
        if &local[..4] != b"PK\x03\x04" || local[4..] != header[6..32] || word(local, 6) != UTF8 {
            return Err(BAD.into());
        }
        let name_len = word(local, 26) as usize;
        let name = take(&mut index, name_len)?;
        if name != take(&mut body, name_len)? {
            return Err(BAD.into());
        }
        let name = std::str::from_utf8(name).map_err(|_| BAD)?;
        let folder = name.ends_with('/');
        let path = name.strip_suffix('/').unwrap_or(name);
        validate(path)?;
        let method = word(local, 8);
        let crc = dword(local, 14);
        let packed = take(&mut body, dword(local, 18) as usize)?;
        let size = u64::from(dword(local, 22));
        if !matches!(method, 0 | 8)
            || (method == 0 && packed.len() as u64 != size)
            || (folder && (method != 0 || size != 0 || crc != 0))
        {
            return Err(BAD.into());
        }
        remaining = remaining.checked_sub(size).ok_or(FULL)?;
        let info = Info {
            path: path.to_owned(),
            size,
            folder,
        };
        result.push(Record {
            info,
            packed,
            method,
            crc,
        });
    }
    if !body.is_empty() || !index.is_empty() {
        return Err(BAD.into());
    }
    Ok(result)
}

pub fn list(bytes: &[u8]) -> Result<Vec<Info>, String> {
    Ok(records(bytes, CAPACITY)?
        .into_iter()
        .map(|r| r.info)
        .collect())
}

pub fn unpack(bytes: &[u8], limit: u64) -> Result<Vec<Entry>, String> {
    let records = records(bytes, limit)?;
    let mut entries = Vec::with_capacity(records.len());
    for r in records {
        let data = if r.info.folder {
            None
        } else {
            let data = if r.method == 0 {
                r.packed.to_vec()
            } else {
                let mut decoder = Decompress::new(false);
                // A dishonest length cannot make us grow the output buffer.
                let mut out = Vec::with_capacity(r.info.size as usize + 1);
                let status = decoder
                    .decompress_vec(r.packed, &mut out, FlushDecompress::Finish)
                    .map_err(|_| BAD)?;
                if status != Status::StreamEnd
                    || decoder.total_in() != r.packed.len() as u64
                    || decoder.total_out() != r.info.size
                {
                    return Err(BAD.into());
                }
                out
            };
            if crc32fast::hash(&data) != r.crc {
                return Err(BAD.into());
            }
            Some(data)
        };
        entries.push(Entry {
            path: r.info.path,
            data,
        });
    }
    Ok(entries)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(path: &str, data: Option<Vec<u8>>) -> Entry {
        Entry {
            path: path.to_owned(),
            data,
        }
    }

    #[test]
    fn round_trip_preserves_empty_directories_shortcuts_and_nested_archives() {
        let note = "数据\n".repeat(50_000).into_bytes();
        let nested = pack(&[entry("短文.md", Some(note.clone()))], CAPACITY).unwrap();
        let entries = [
            entry("文档", None),
            entry("文档/空文件夹", None),
            entry("文档/工作笔记.md", Some(note)),
            entry("文档/空文件.txt", Some(vec![])),
            entry("归档.zip", Some(nested)),
            entry("指针.lnk", Some(42u64.to_le_bytes().to_vec())),
        ];
        let zip = pack(&entries, CAPACITY).unwrap();
        assert!(zip.len() < 10000);
        assert_eq!(unpack(&zip, CAPACITY).unwrap(), entries);
        let info = list(&zip).unwrap();
        assert_eq!(info.len(), entries.len());
        for (file, record) in entries.iter().zip(info) {
            assert_eq!(file.path, record.path);
            assert_eq!(file.data.is_none(), record.folder);
            assert_eq!(file.data.as_ref().map_or(0, Vec::len) as u64, record.size);
        }
    }

    #[test]
    fn quotas_include_all_headers_when_packing_and_all_data_when_unpacking() {
        let entries = [
            entry("a.txt", Some(vec![1; 10_000])),
            entry("b.txt", Some(vec![2; 3])),
        ];
        let zip = pack(&entries, CAPACITY).unwrap();
        let size = zip.len() as u64;
        assert_eq!(pack(&entries, size).unwrap(), zip);
        assert!(pack(&entries, size - 1).is_err());
        assert!(pack(&entries, 0).is_err());
        assert!(unpack(&zip, 10_002).is_err());
        assert_eq!(unpack(&zip, 10_003).unwrap(), entries);
        assert!(unpack(&pack(&[entry("空", None)], CAPACITY).unwrap(), 0).is_ok());
    }

    #[test]
    fn rejects_invalid_paths_in_both_directions() {
        for name in [
            "", ".", "./1", "..", "../2", "a/../2", "a//b", "/ab", "ab/", "C:/a", "a\\b", "a\0b",
        ] {
            assert!(pack(&[entry(name, None)], CAPACITY).is_err());
        }
        let mut zip = pack(&[entry("aa/1", Some(vec![]))], CAPACITY).unwrap();
        let index = LOCAL + 4;
        zip[LOCAL..LOCAL + 2].copy_from_slice(b"..");
        zip[index + CENTRAL..index + CENTRAL + 2].copy_from_slice(b"..");
        assert!(list(&zip).is_err());
        assert!(unpack(&zip, CAPACITY).is_err());
    }

    #[test]
    fn rejects_truncation_mismatched_headers_and_damaged_payloads() {
        let zip = pack(&[entry("a.txt", Some(vec![3; 8]))], CAPACITY).unwrap();
        for cut in 0..zip.len() {
            assert!(unpack(&zip[..cut], CAPACITY).is_err());
        }
        let mut changed = zip.clone();
        changed[LOCAL] ^= 1;
        assert!(list(&changed).is_err());
        let mut changed = zip;
        changed[LOCAL + 5] ^= 1;
        assert!(list(&changed).is_ok()); // listing deliberately skips file data
        assert!(unpack(&changed, CAPACITY).is_err());
    }

    #[test]
    fn oversized_inflation_is_stopped_even_if_both_headers_understate_length() {
        let mut zip = pack(&[entry("large.txt", Some(vec![0; 1_000_000]))], CAPACITY).unwrap();
        let index = dword(&zip[zip.len() - END..], 16) as usize;
        assert_eq!(word(&zip, 8), 8);
        zip[22..26].copy_from_slice(&1u32.to_le_bytes());
        zip[index + 24..index + 28].copy_from_slice(&1u32.to_le_bytes());
        assert_eq!(list(&zip).unwrap()[0].size, 1);
        assert!(unpack(&zip, 1).is_err());
    }
}
