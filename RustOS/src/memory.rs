//! Sv39. Supervisor identity maps are shared. Each process owns its lower
//! user page tables and frames, and dropping a Space reclaims them all.
use crate::swap;
use alloc::{collections::BTreeMap, rc::Rc, vec, vec::Vec};
use core::{
    arch::asm,
    ptr,
    sync::atomic::{AtomicUsize, Ordering},
};
use spin::Mutex;
pub const PAGE: usize = 4096;
const FIRST: usize = 0x8500_0000;
const WORDS: usize = (0x87e0_0000 - FIRST) / PAGE / 64;
const USER: usize = 0x4000_0000;
const HEAP: usize = 0x6000_0000;
const END: usize = 0x8000_0000;
const MAX_PAGES: usize = 1024;
const V: usize = 1;
const R: usize = 2;
const W: usize = 4;
const X: usize = 8;
const U: usize = 16;
const AD: usize = 192;
static BITS: Mutex<[u64; WORDS]> = Mutex::new([0; WORDS]);
static KERNEL: AtomicUsize = AtomicUsize::new(0);
type Res<T> = Result<T, &'static str>;
pub fn usage() -> (usize, usize) {
    (
        BITS.lock().iter().map(|w| w.count_ones() as usize).sum(),
        WORDS * 64,
    )
}
struct Frame(usize);
impl Frame {
    fn new() -> Res<Self> {
        let mut bits = BITS.lock();
        let (i, word) = bits
            .iter_mut()
            .enumerate()
            .find(|(_, n)| **n != u64::MAX)
            .ok_or("out of frames")?;
        let bit = word.trailing_ones() as usize;
        *word |= 1 << bit;
        let address = FIRST + (64 * i + bit) * PAGE;
        // SAFETY: the bit grants exclusive ownership, and the entire frame
        // pool is mapped RW for the supervisor in every address space.
        unsafe {
            ptr::write_bytes(address as *mut u8, 0, PAGE);
        }
        Ok(Frame(address))
    }
}
impl Drop for Frame {
    fn drop(&mut self) {
        let n = (self.0 - FIRST) / PAGE;
        BITS.lock()[n / 64] &= !(1 << (n % 64));
    }
}
fn pte(pa: usize, flags: usize) -> usize {
    (pa >> 2) | flags | V
}
fn satp(root: usize) -> usize {
    (8 << 60) | (root >> 12)
}
fn page(x: usize) -> usize {
    x & !(PAGE - 1)
}
// Only page-table frames are passed to these accessors. Walks never follow
// addresses from userspace and no reference to a table survives a mutation.
fn entry(table: usize, index: usize) -> usize {
    unsafe { *((table as *const usize).add(index)) }
}
fn set(table: usize, index: usize, val: usize) {
    unsafe {
        *((table as *mut usize).add(index)) = val;
    }
}
fn permanent() -> usize {
    let frame = Frame::new().unwrap();
    let pa = frame.0;
    core::mem::forget(frame);
    pa
}
pub fn init() {
    extern "C" {
        static __ro_start: u8;
        static __rw_start: u8;
        static __guard: u8;
    }
    let (ro, rw, guard) = (
        ptr::addr_of!(__ro_start) as usize,
        ptr::addr_of!(__rw_start) as usize,
        ptr::addr_of!(__guard) as usize,
    );
    let root = permanent();
    // QEMU MMIO. Only the supervisor can access device registers.
    set(root, 0, pte(0, AD | R | W));
    let ram = permanent();
    set(root, 2, pte(ram, 0));
    for n in 1..64 {
        let addr = 0x8000_0000 + (n << 21);
        if addr >= 0x8100_0000 {
            set(ram, n, pte(addr, AD | R | W));
            continue;
        }
        let table = permanent();
        set(ram, n, pte(table, 0));
        for i in 0..512 {
            let va = addr + i * PAGE;
            if va == guard {
                continue;
            }
            let flags = if va < ro {
                R | X
            } else if va < rw {
                R
            } else {
                R | W
            };
            set(table, i, pte(va, flags | AD));
        }
    }
    KERNEL.store(root, Ordering::Release);
    activate();
}
pub fn activate() {
    let root = KERNEL.load(Ordering::Acquire);
    unsafe {
        asm!("csrw satp, {}", "sfence.vma",in(reg)satp(root));
    }
}
pub static COW: AtomicUsize = AtomicUsize::new(0);
pub static COPIES: AtomicUsize = AtomicUsize::new(0);
pub static SHARED: AtomicUsize = AtomicUsize::new(0);
// Keep image and stack pages pinned. Charge an address space only for
// resident anonymous pages, to make pressure reproducible in a small VM.
const ANON: usize = 0x5000_0000;
const TOP: usize = HEAP + MAX_PAGES * PAGE;
const RESIDENT: usize = 256;
#[derive(Clone)]
enum Backing {
    Ram(Rc<Frame>),
    Swap(Rc<swap::Slot>),
}
pub struct Space {
    root: Frame,
    brk: usize,
    tables: Vec<Frame>,
    pages: BTreeMap<usize, (Backing, usize)>,
    resident: usize,
    cursor: usize,
}
impl Space {
    fn new() -> Res<Self> {
        let root = Frame::new()?;
        let k = KERNEL.load(Ordering::Acquire);
        for i in [0, 2] {
            set(root.0, i, entry(k, i));
        }
        Ok(Self {
            root,
            brk: HEAP,
            tables: Vec::new(),
            pages: BTreeMap::new(),
            resident: 0,
            cursor: ANON,
        })
    }
    pub fn satp(&self) -> usize {
        satp(self.root.0)
    }
    pub fn pages(&self) -> usize {
        self.pages.len()
    }
    fn leaf(&mut self, va: usize) -> Res<(usize, usize)> {
        let mut table = self.root.0;
        for shift in [30, 21] {
            let slot = (va >> shift) & 511;
            let p = entry(table, slot);
            if p == 0 {
                let f = Frame::new()?;
                set(table, slot, pte(f.0, 0));
                table = f.0;
                self.tables.push(f);
            } else {
                table = (p >> 10) << 12;
            }
        }
        Ok((table, (va >> 12) & 511))
    }
    fn evict(&mut self) -> Res<()> {
        let live = self
            .pages
            .range(self.cursor..TOP)
            .chain(self.pages.range(ANON..self.cursor));
        let (&va, (Backing::Ram(f), _)) = live
            .into_iter()
            .find(|(_, (v, _))| matches!(v, Backing::Ram(_)))
            .ok_or("no page to evict")?
        else {
            unreachable!()
        };
        // All harts have left user mode. Only remove the PTE after the
        // device acknowledged the entire page.
        let slot =
            swap::Slot::save(unsafe { core::slice::from_raw_parts(f.0 as *const u8, PAGE) })?;
        let (table, idx) = self.leaf(va)?;
        set(table, idx, 0);
        self.pages.get_mut(&va).unwrap().0 = Backing::Swap(Rc::new(slot));
        self.cursor = va + PAGE;
        self.resident -= 1;
        Ok(())
    }
    fn allocate(&mut self, va: usize) -> Res<Frame> {
        let anon = (ANON..TOP).contains(&va);
        if anon && swap::active() && self.resident >= RESIDENT {
            // If the disk is full, permit a temporary overcommit in RAM.
            if let Err(e) = self.evict() {
                if e != "swap full" {
                    return Err(e);
                }
            }
        }
        let f = Frame::new().or_else(|e| {
            if !swap::active() || self.resident == 0 {
                return Err(e);
            }
            self.evict()?;
            Frame::new()
        })?;
        if anon {
            self.resident += 1;
        }
        Ok(f)
    }
    fn remove(&mut self, va: usize) -> Res<()> {
        let (table, idx) = self.leaf(va)?;
        set(table, idx, 0);
        if matches!(self.pages.remove(&va), Some((Backing::Ram(_), _))) && (ANON..TOP).contains(&va)
        {
            self.resident -= 1
        }
        Ok(())
    }
    // Common path for faults and supervisor copies. Writable permission in
    // pages is the logical permission, whereas the PTE may be COW-protected.
    fn resolve(&mut self, va: usize, mask: usize) -> Res<usize> {
        if !self.pages.contains_key(&va) && (HEAP..self.brk).contains(&va) && mask & X == 0 {
            let addr = self.map(va, R | W)?;
            crate::process::FAULTS.fetch_add(1, Ordering::Relaxed);
            return Ok(addr);
        }
        let (back, perms) = self.pages.get(&va).ok_or("unmapped")?;
        let perms = *perms;
        if mask & perms != mask {
            return Err("permission denied");
        }
        let addr = match back {
            Backing::Swap(slot) => {
                let slot = slot.clone();
                let frame = self.allocate(va)?;
                let data = unsafe { core::slice::from_raw_parts_mut(frame.0 as *mut u8, PAGE) };
                if let Err(e) = slot.read(data) {
                    self.resident -= 1;
                    return Err(e);
                }
                let addr = frame.0;
                self.pages.insert(va, (Backing::Ram(Rc::new(frame)), perms));
                addr
            }
            Backing::Ram(f) => {
                let pa = f.0;
                if mask & W == 0 {
                    return Ok(pa);
                }
                let shared = Rc::strong_count(f) > 1;
                let (table, idx) = self.leaf(va)?;
                if entry(table, idx) & W != 0 {
                    return Ok(pa);
                }
                COW.fetch_add(1, Ordering::Relaxed);
                if shared {
                    let frame = Frame::new()?;
                    unsafe { ptr::copy_nonoverlapping(pa as *const u8, frame.0 as *mut u8, PAGE) }
                    COPIES.fetch_add(1, Ordering::Relaxed);
                    let addr = frame.0;
                    self.pages.insert(va, (Backing::Ram(Rc::new(frame)), perms));
                    addr
                } else {
                    pa
                }
            }
        };
        let (table, idx) = self.leaf(va)?;
        set(table, idx, pte(addr, perms | AD | U));
        Ok(addr)
    }
    fn map(&mut self, va: usize, perms: usize) -> Res<usize> {
        if !(USER..END).contains(&va)
            || page(va) != va
            || self.pages.contains_key(&va)
            || self.pages.len() >= MAX_PAGES
        {
            return Err("invalid mapping or process page limit");
        }
        let (table, idx) = self.leaf(va)?;
        let frame = self.allocate(va)?;
        let pa = frame.0;
        set(table, idx, pte(pa, perms | AD | U));
        self.pages.insert(va, (Backing::Ram(Rc::new(frame)), perms));
        Ok(pa)
    }
    pub fn fork(&mut self) -> Res<Self> {
        let mut child = Self::new()?;
        child.brk = self.brk;
        // Allocate the child's page tables before write-protecting the parent.
        for (&va, (back, bits)) in &self.pages {
            let (table, idx) = child.leaf(va)?;
            if let Backing::Ram(frame) = back {
                set(table, idx, pte(frame.0, (*bits & !W) | AD | U));
            }
            child.pages.insert(va, (back.clone(), *bits));
        }
        child.resident = self.resident;
        child.cursor = self.cursor;
        for (&va, (back, bits)) in &child.pages {
            if let Backing::Ram(frame) = back {
                let (table, idx) = self.leaf(va)?;
                set(table, idx, pte(frame.0, (*bits & !W) | AD | U));
                SHARED.fetch_add(1, Ordering::Relaxed);
            }
        }
        Ok(child)
    }
    pub fn executable(&self, addr: usize) -> bool {
        addr & 1 == 0
            && self
                .pages
                .get(&page(addr))
                .is_some_and(|(_, bits)| bits & X != 0)
    }
    // brk reserves address space. A user load/store fault allocates a zero
    // page on first touch. Heap shrink synchronously releases whole pages.
    pub fn brk(&mut self, new: usize) -> Res<usize> {
        if new == 0 {
            return Ok(self.brk);
        }
        if !(HEAP..=HEAP + MAX_PAGES * PAGE).contains(&new) {
            return Err("invalid program break");
        }
        let start = new.next_multiple_of(PAGE);
        for va in (start..self.brk).step_by(PAGE) {
            if self.pages.contains_key(&va) {
                self.remove(va)?;
            }
        }
        self.brk = new;
        Ok(new)
    }
    pub fn fault(&mut self, addr: usize, store: bool) -> bool {
        self.resolve(page(addr), if store { W } else { R }).is_ok()
    }
    pub fn mmap(&mut self, len: usize) -> Res<usize> {
        let count = len.div_ceil(PAGE);
        if count == 0 || count > MAX_PAGES - self.pages() {
            return Err("invalid length");
        }
        let mut va = 0x5000_0000;
        for &addr in self.pages.range(va..0x6000_0000).map(|(addr, _)| addr) {
            if addr >= va + count * PAGE {
                break;
            }
            va = addr + PAGE;
        }
        for i in 0..count {
            if let Err(e) = self.map(va + i * PAGE, R | W) {
                let _ = self.unmap(va, i * PAGE);
                return Err(e);
            }
        }
        Ok(va)
    }
    pub fn unmap(&mut self, va: usize, len: usize) -> Res<()> {
        let n = len.div_ceil(PAGE);
        if page(va) != va
            || n == 0
            || n > MAX_PAGES
            || !(0x5000_0000..0x6000_0000).contains(&va)
            || (0..n).any(|i| !self.pages.contains_key(&(va + i * PAGE)))
        {
            return Err("unmapped page");
        }
        for i in 0..n {
            let a = va + i * PAGE;
            self.remove(a)?;
        }
        Ok(())
    }
    fn segments(
        &mut self,
        addr: usize,
        len: usize,
        mask: usize,
        mut f: impl FnMut(usize, usize, usize),
    ) -> Res<()> {
        if len == 0 {
            return Ok(());
        }
        if addr.checked_add(len).is_none_or(|end| end > END) || addr < USER {
            return Err("bad user pointer");
        }
        let mut i = 0;
        while i < len {
            let address = addr + i;
            let pa = self.resolve(page(address), mask)?;
            let off = address % PAGE;
            let n = (PAGE - off).min(len - i);
            f(pa + off, i, n);
            i += n;
        }
        Ok(())
    }
    pub fn read(&mut self, addr: usize, len: usize) -> Res<Vec<u8>> {
        if len > 65536 {
            return Err("buffer too large");
        }
        let mut out = vec![0u8; len];
        self.segments(addr, len, R, |pa, i, n| unsafe {
            ptr::copy_nonoverlapping(pa as *const u8, out.as_mut_ptr().add(i), n)
        })?;
        Ok(out)
    }
    pub fn writable(&mut self, addr: usize, len: usize) -> bool {
        self.segments(addr, len, W, |_, _, _| {}).is_ok()
    }
    pub fn write(&mut self, addr: usize, buf: &[u8]) -> Res<()> {
        self.copy(addr, buf, W)
    }
    fn copy(&mut self, addr: usize, buf: &[u8], perms: usize) -> Res<()> {
        self.segments(addr, buf.len(), perms, |pa, i, n| unsafe {
            ptr::copy_nonoverlapping(buf.as_ptr().add(i), pa as *mut u8, n)
        })
    }
    // Static little-endian RV64 ELF. Refuse dynamic linkers, overlapping
    // segments, writable executable mappings and entries outside executable code.
    pub fn load(elf: &[u8]) -> Res<(Self, usize, usize)> {
        const BAD: &str = "invalid or unsupported ELF";
        if elf.get(16..18) == Some(&[3, 0]) {
            let (entry, segments) = crate::dynamic::prepare(elf)?;
            let mut space = Self::new()?;
            for seg in segments {
                if seg.va < USER
                    || seg
                        .va
                        .checked_add(seg.data.len())
                        .is_none_or(|end| end > ANON)
                    || seg.flags & 3 == 3
                {
                    return Err(BAD);
                }
                let perms = R | if seg.flags & 1 != 0 {
                    X
                } else if seg.flags & 2 != 0 {
                    W
                } else {
                    0
                };
                for a in (page(seg.va)..seg.va + seg.data.len()).step_by(PAGE) {
                    space.map(a, perms)?;
                }
                space.copy(seg.va, &seg.data, 0)?;
            }
            return space.complete(entry);
        }
        if elf.len() < 64
            || !elf.starts_with(b"\x7fELF\x02\x01\x01")
            || elf[16..20] != [2, 0, 243, 0]
        {
            return Err(BAD);
        }
        let u16at = |i| u16::from_le_bytes([elf[i], elf[i + 1]]) as usize;
        let word = |i| usize::from_le_bytes(elf[i..i + 8].try_into().unwrap());
        let pc = word(24);
        let start = word(32);
        let size = u16at(54);
        let count = u16at(56);
        if size != 56
            || count > 64
            || start
                .checked_add(size * count)
                .is_none_or(|end| end > elf.len())
        {
            return Err(BAD);
        }
        let mut space = Self::new()?;
        for i in 0..count {
            let h = start + i * size;
            let ty = u32::from_le_bytes(elf[h..h + 4].try_into().unwrap());
            if ty == 3 || ty == 2 {
                return Err(BAD);
            }
            if ty != 1 {
                continue;
            }
            let flags = elf[h + 4];
            let (off, va, filesz, memsz) = (word(h + 8), word(h + 16), word(h + 32), word(h + 40));
            if memsz == 0 {
                continue;
            }
            if filesz > memsz
                || off.checked_add(filesz).is_none_or(|n| n > elf.len())
                || va < USER
                || va.checked_add(memsz).is_none_or(|n| n > 0x5000_0000)
                || flags & 3 == 3
            {
                return Err(BAD);
            }
            let perm = R | if flags & 1 != 0 {
                X
            } else if flags & 2 != 0 {
                W
            } else {
                0
            };
            for a in (page(va)..va + memsz).step_by(PAGE) {
                space.map(a, perm)?;
            }
            space.copy(va, &elf[off..off + filesz], 0)?;
        }
        space.complete(pc)
    }
    fn complete(mut self, pc: usize) -> Res<(Self, usize, usize)> {
        if !self.executable(pc) {
            return Err("invalid or unsupported ELF");
        }
        for i in 1..=16 {
            self.map(END - i * PAGE, R | W)?;
        }
        Ok((self, pc, END - 16))
    }
}
