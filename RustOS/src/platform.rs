//! Read the firmware-provided flattened device tree before bringing up drivers.
//! Only QEMU virt's 64-bit MMIO "reg" and single-cell CPU IDs are supported.
use alloc::vec::Vec;
pub struct Board {
    pub cpus: Vec<usize>,
    pub buses: Vec<usize>,
    pub timebase: u32,
}
fn be(bytes: &[u8], at: usize) -> Option<usize> {
    Some(u32::from_be_bytes(bytes.get(at..at + 4)?.try_into().ok()?) as usize)
}
fn name(bytes: &[u8]) -> Option<&[u8]> {
    bytes.split(|&b| b == 0).next()
}
impl Board {
    pub fn detect(dtb: usize, boot: usize) -> Self {
        if (0x8020_0000..=0x87ff_ffd8).contains(&dtb) {
            // OpenSBI places the read-only tree in guest memory away from kernel pages.
            let header = unsafe { core::slice::from_raw_parts(dtb as *const u8, 40) };
            let n = be(header, 4).unwrap_or(0);
            if be(header, 0) == Some(0xd00dfeed) && (40..=0x8800_0000 - dtb).contains(&n) {
                let bytes = unsafe { core::slice::from_raw_parts(dtb as *const u8, n) };
                if let Some(board) = Self::parse(bytes) {
                    return board;
                }
            }
        }
        Self {
            cpus: alloc::vec![boot],
            buses: (1..=8).map(|n| 0x1000_0000 + n * 4096).collect(),
            timebase: 10_000_000,
        }
    }
    fn parse(data: &[u8]) -> Option<Self> {
        #[derive(Default)]
        struct Node {
            cpu: bool,
            bus: bool,
            reg: Option<usize>,
            disabled: bool,
        }
        let strings = data.get(be(data, 12)?..)?;
        let mut i = be(data, 8)?;
        let mut board = Self {
            cpus: Vec::new(),
            buses: Vec::new(),
            timebase: 10_000_000,
        };
        let mut stack = Vec::<Node>::new();
        loop {
            let kind = be(data, i)?;
            i += 4;
            match kind {
                1 => {
                    let n = name(data.get(i..)?)?;
                    i = (i + n.len() + 1).next_multiple_of(4);
                    stack.push(Node::default());
                }
                2 => {
                    let n = stack.pop()?;
                    if let Some(addr) = n.reg.filter(|_| !n.disabled) {
                        if n.cpu && addr < crate::smp::MAX {
                            board.cpus.push(addr)
                        }
                        if n.bus && (0x1000_1000..0x1000_9000).contains(&addr) && addr % 4096 == 0 {
                            board.buses.push(addr)
                        }
                    }
                }
                3 => {
                    let len = be(data, i)?;
                    let key = name(strings.get(be(data, i + 4)?..)?)?;
                    i += 8;
                    let val = data.get(i..i + len)?;
                    i = (i + len).next_multiple_of(4);
                    let n = stack.last_mut()?;
                    match key {
                        b"device_type" => n.cpu = name(val) == Some(&b"cpu"[..]),
                        b"compatible" => {
                            n.bus = val.split(|b| *b == 0).any(|s| s == b"virtio,mmio")
                        }
                        b"status" => n.disabled = name(val) == Some(&b"disabled"[..]),
                        b"reg" if len == 4 => n.reg = be(val, 0),
                        b"reg" if len >= 16 && be(val, 0) == Some(0) => n.reg = be(val, 4),
                        b"timebase-frequency" => board.timebase = be(val, 0)? as u32,
                        _ => {}
                    }
                }
                4 => {}
                9 => break,
                _ => return None,
            }
        }
        board.cpus.sort_unstable();
        board.cpus.dedup();
        board.buses.sort_unstable();
        board.buses.dedup();
        (!board.cpus.is_empty() && !board.buses.is_empty()).then_some(board)
    }
}
