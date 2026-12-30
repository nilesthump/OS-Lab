//! Single-hart preemptive user tasks. The supervisor services synchronous
//! syscalls with interrupts masked and never holds a spin lock across SRET.
use crate::{arch, fs, identity, memory::Space, net};
use alloc::rc::Rc;
use alloc::{
    collections::{BTreeMap, VecDeque},
    format,
    string::{String, ToString},
    sync::Arc,
    vec::Vec,
};
use core::sync::atomic::{AtomicUsize, Ordering};
use core::{
    cell::{Ref, RefCell},
    fmt::Write,
};
use spin::Mutex;

type Result<T> = core::result::Result<T, String>;
pub const APPS: &[&str] = &[
    "hello", "forktest", "vmtest", "filetest", "ucat", "execdemo", "sleep", "busy", "burn", "fault",
];
pub static ELF: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/user.elf"));
pub static SWITCHES: AtomicUsize = AtomicUsize::new(0);
pub static FAULTS: AtomicUsize = AtomicUsize::new(0);
pub static TICKS: AtomicUsize = AtomicUsize::new(0);
const LIMIT: usize = 64;
const OUTPUT: usize = 256 * 1024;
const TIMER: usize = (1usize << 63) | 5;
#[derive(Clone)]
#[repr(C)]
struct Frame {
    x: [usize; 32],
    pc: usize,
    supervisor_sp: usize,
    f: [usize; 32],
    fcsr: usize,
}
const _: () = assert!(core::mem::size_of::<Frame>() == 536);
#[repr(C)]
struct Trap {
    cause: usize,
    value: usize,
}
extern "C" {
    fn enter(frame: *mut Frame, satp: usize) -> Trap;
}
#[derive(Clone)]
enum Handle {
    File(Arc<Mutex<File>>),
    Rx(Arc<PipeEnd>),
    Tx(Arc<PipeEnd>),
}
// fork duplicates a reference to the same endpoint. Counting queue owners
// instead of descriptors allows EOF when only duplicated readers remain.
struct PipeEnd {
    queue: Arc<Mutex<VecDeque<u8>>>,
}
struct File {
    path: String,
    offset: usize,
    flags: usize,
}
#[derive(Clone, Copy, Debug)]
enum State {
    Ready,
    Sleep(u64),
    Wait(usize, usize),
    Futex(usize),
    Exit(usize),
}
struct Task {
    pid: usize,
    parent: usize,
    group: usize,
    owner: u32,
    state: State,
    stopped: bool,
    name: String,
    frame: Frame,
    vm: Option<Rc<RefCell<Space>>>,
    nice: i32,
    cycles: u64,
    preempts: usize,
    files: BTreeMap<usize, Handle>,
    cwd: String,
    input: Arc<Mutex<VecDeque<u8>>>,
}
fn image(line: &str, cwd: &str) -> Result<(String, Space, Frame)> {
    let name = line.split_whitespace().next().ok_or("empty program")?;
    let cmd = name.strip_prefix("/bin/").unwrap_or(name);
    let (vm, pc, sp) = if APPS.contains(&cmd) {
        Space::load(ELF)?
    } else {
        let path = full(cwd, name);
        if !fs::executable(&path) {
            return Err(format!("{name}: not an executable"));
        }
        Space::load(&fs::read(&path)?)?
    };
    if line.len() > 4095 {
        return Err("argument list too long".into());
    }
    let p = (sp - line.len()) & !15;
    vm.write(p, line.as_bytes())?;
    let mut f = Frame {
        x: [0; 32],
        pc,
        supervisor_sp: 0,
        f: [0; 32],
        fcsr: 0,
    };
    f.x[2] = p;
    f.x[10] = p;
    f.x[11] = line.len();
    Ok((name.into(), vm, f))
}
fn full(cwd: &str, path: &str) -> String {
    if path.starts_with('/') {
        path.into()
    } else {
        format!("{cwd}/{path}")
    }
}
impl Task {
    fn space(&self) -> Ref<'_, Space> {
        self.vm.as_ref().unwrap().borrow()
    }
    fn finish(&mut self, status: usize) {
        self.state = State::Exit(status);
        self.stopped = false;
        self.files.clear();
        self.vm = None;
    }
    fn descriptor(&mut self, h: Handle) -> usize {
        let n = (3..).find(|n| !self.files.contains_key(n)).unwrap();
        self.files.insert(n, h);
        n
    }
    fn text(&self, p: usize, n: usize) -> Result<String> {
        if n > 4096 {
            return Err("argument too long".into());
        }
        String::from_utf8(self.space().read(p, n)?).map_err(|_| "invalid UTF-8".into())
    }
    fn read(&self, fd: usize, ptr: usize, n: usize) -> Result<usize> {
        if n > 65536 || !self.space().writable(ptr, n) {
            return Err("bad buffer".into());
        }
        let data: Vec<u8> = if fd == 0 {
            let mut q = self.input.lock();
            let len = n.min(q.len());
            q.drain(..len).collect()
        } else {
            match self.files.get(&fd) {
                Some(Handle::Rx(pipe)) => {
                    let mut q = pipe.queue.lock();
                    if q.is_empty() && Arc::strong_count(&pipe.queue) > 1 && n > 0 {
                        return Err("would block".into());
                    }
                    let len = n.min(q.len());
                    q.drain(..len).collect()
                }
                Some(Handle::File(f)) => {
                    let mut f = f.lock();
                    let buf = fs::read(&f.path)?;
                    let start = f.offset.min(buf.len());
                    let end = (start + n).min(buf.len());
                    f.offset = end;
                    buf[start..end].to_vec()
                }
                _ => return Err("invalid read descriptor".into()),
            }
        };
        self.space().write(ptr, &data)?;
        Ok(data.len())
    }
    fn write(
        &self,
        fd: usize,
        ptr: usize,
        n: usize,
        output: Option<&mut Vec<u8>>,
    ) -> Result<usize> {
        let data = self.space().read(ptr, n)?;
        if fd == 1 || fd == 2 {
            if let Some(out) = output {
                if out.len() + data.len() > OUTPUT {
                    return Err("output limit".into());
                }
                out.extend(data);
            } else {
                print!("{}", String::from_utf8_lossy(&data));
            }
        } else {
            match self.files.get(&fd) {
                Some(Handle::Tx(pipe)) => {
                    if Arc::strong_count(&pipe.queue) < 2 {
                        return Err("broken pipe".into());
                    }
                    let mut q = pipe.queue.lock();
                    if q.len() + n > 65536 {
                        return Err("pipe full".into());
                    }
                    q.extend(data);
                }
                Some(Handle::File(file)) => {
                    let mut f = file.lock();
                    match f.flags {
                        1 => {
                            let mut contents = fs::read(&f.path)?;
                            if f.offset + n > 8 * 1024 * 1024 {
                                return Err("file too large".into());
                            }
                            contents.resize(contents.len().max(f.offset + n), 0);
                            contents[f.offset..f.offset + n].copy_from_slice(&data);
                            fs::write(&f.path, &contents, false)?;
                        }
                        2 => fs::write(&f.path, &data, true)?,
                        _ => return Err("read-only descriptor".into()),
                    }
                    f.offset += n;
                }
                _ => return Err("invalid write descriptor".into()),
            }
        }
        Ok(n)
    }
}
pub struct Scheduler {
    tasks: VecDeque<Task>,
    next: usize,
    foreground: Option<usize>,
    output: Vec<u8>,
}
impl Scheduler {
    pub fn new() -> Self {
        Self {
            tasks: VecDeque::new(),
            next: 2,
            foreground: None,
            output: Vec::new(),
        }
    }
    pub fn spawn(&mut self, line: &str, input: &str) -> Result<usize> {
        if self.tasks.len() >= LIMIT {
            return Err("process table full, use wait".into());
        }
        if input.len() > OUTPUT {
            return Err("input limit".into());
        }
        let cwd = fs::cwd();
        let (name, vm, frame) = image(line, &cwd)?;
        let pid = self.next;
        self.next += 1;
        self.tasks.push_back(Task {
            pid,
            parent: 1,
            group: pid,
            name,
            vm: Some(Rc::new(RefCell::new(vm))),
            frame,
            owner: identity::uid(),
            state: State::Ready,
            stopped: false,
            nice: 0,
            cycles: 0,
            preempts: 0,
            input: Arc::new(Mutex::new(input.as_bytes().iter().copied().collect())),
            cwd,
            files: BTreeMap::new(),
        });
        Ok(pid)
    }
    fn child(&mut self, t: &Task, thread: Option<(usize, usize, usize)>) -> Result<usize> {
        if self.tasks.len() + 1 >= LIMIT {
            return Err("process limit".into());
        }
        let (vm, frame) = if let Some((pc, stack, arg)) = thread {
            if !t.space().executable(pc)
                || stack < 16
                || stack % 16 != 0
                || !t.space().writable(stack - 16, 16)
            {
                return Err("invalid thread entry or stack".into());
            }
            let mut f = Frame {
                x: [0; 32],
                pc,
                supervisor_sp: 0,
                f: [0; 32],
                fcsr: 0,
            };
            f.x[2] = stack;
            f.x[3] = t.frame.x[3];
            f.x[10] = arg;
            (t.vm.clone(), f)
        } else {
            let mut f = t.frame.clone();
            f.x[10] = 0;
            (Some(Rc::new(RefCell::new(t.space().fork()?))), f)
        };
        let pid = self.next;
        self.next += 1;
        self.tasks.push_back(Task {
            pid,
            parent: t.pid,
            group: t.group,
            owner: t.owner,
            name: t.name.clone(),
            frame,
            vm,
            nice: t.nice,
            cycles: 0,
            preempts: 0,
            state: State::Ready,
            stopped: false,
            files: t.files.clone(),
            input: t.input.clone(),
            cwd: t.cwd.clone(),
        });
        Ok(pid)
    }
    fn syscall(&mut self, t: &mut Task) -> Result<usize> {
        let [a, b, c, d, e, f]: [usize; 6] = t.frame.x[10..16].try_into().unwrap();
        match t.frame.x[17] {
            56 => {
                if t.files.len() >= 64 || c > 2 {
                    return Err("invalid open".into());
                }
                let path = full(&t.cwd, &t.text(a, b)?);
                if c == 0 {
                    fs::read(&path)?;
                } else {
                    fs::write(&path, &[], c == 2)?;
                }
                let offset = if c == 2 { fs::stat_len(&path)? } else { 0 };
                Ok(t.descriptor(Handle::File(Arc::new(Mutex::new(File {
                    path,
                    flags: c,
                    offset,
                })))))
            }
            57 => t.files.remove(&a).map(|_| 0).ok_or("bad fd".into()),
            59 => {
                if !t.space().writable(a, 16) || t.files.len() > 62 {
                    return Err("invalid pipe".into());
                }
                let q = Arc::new(Mutex::new(VecDeque::new()));
                let rd = t.descriptor(Handle::Rx(Arc::new(PipeEnd { queue: q.clone() })));
                let wr = t.descriptor(Handle::Tx(Arc::new(PipeEnd { queue: q })));
                t.space().write(a, &rd.to_le_bytes())?;
                t.space().write(a + 8, &wr.to_le_bytes())?;
                Ok(0)
            }
            62 => match t.files.get(&a) {
                Some(Handle::File(file)) if b <= 8 * 1024 * 1024 => {
                    file.lock().offset = b;
                    Ok(b)
                }
                _ => Err("invalid seek".into()),
            },
            63 => t.read(a, b, c),
            64 => t.write(
                a,
                b,
                c,
                (self.foreground == Some(t.group)).then_some(&mut self.output),
            ),
            93 => {
                t.finish(a & 255);
                Ok(0)
            }
            101 => {
                t.state = State::Sleep(arch::millis().saturating_add(a as u64));
                Ok(0)
            }
            // Private futex: compare and park as one supervisor operation.
            // A virtual address in an unrelated process cannot wake this waiter.
            98 => {
                if !a.is_multiple_of(4) {
                    return Err("unaligned futex".into());
                }
                let bytes = t.space().read(a, 4)?;
                match b {
                    0 if bytes == (c as u32).to_le_bytes() => {
                        t.state = State::Futex(a);
                        Ok(0)
                    }
                    1 => {
                        let mut count = 0;
                        for other in &mut self.tasks {
                            if count == c {
                                break;
                            }
                            if matches!(other.state,State::Futex(addr) if addr==a)
                                && other
                                    .vm
                                    .as_ref()
                                    .is_some_and(|s| Rc::ptr_eq(s, t.vm.as_ref().unwrap()))
                            {
                                other.state = State::Ready;
                                count += 1;
                            }
                        }
                        Ok(count)
                    }
                    _ => Err("futex mismatch".into()),
                }
            }
            124 => Ok(0),
            129 => {
                if a == t.pid {
                    Self::apply_signal(t, b)
                } else {
                    self.signal(a, b)
                }
            }
            169 => Ok(arch::millis() as usize),
            172 => Ok(t.pid),
            173 => Ok(t.parent),
            174 => Ok(t.owner as usize),
            214 => Ok(t.vm.as_ref().unwrap().borrow_mut().brk(a)?),
            215 => {
                t.vm.as_ref().unwrap().borrow_mut().unmap(a, b)?;
                Ok(0)
            }
            220 => self.child(t, None),
            401 => self.child(t, Some((a, b, c))),
            221 => {
                let (name, vm, frame) = image(&t.text(a, b)?, &t.cwd)?;
                t.name = name;
                t.vm = Some(Rc::new(RefCell::new(vm)));
                t.frame = frame;
                Ok(t.frame.x[10])
            }
            222 => Ok(t.vm.as_ref().unwrap().borrow_mut().mmap(a)?),
            260 => {
                if !self
                    .tasks
                    .iter()
                    .any(|x| x.parent == t.pid && (a == 0 || x.pid == a))
                    || (b != 0 && !t.space().writable(b, 8))
                {
                    return Err("invalid wait".into());
                }
                t.state = State::Wait(a, b);
                Ok(0)
            }
            // host, host_len, port|UDP flag, data, send_len, response capacity
            400 => {
                if f > 65536 || !t.space().writable(d, f) {
                    return Err("bad receive buffer".into());
                }
                let response = net::exchange(
                    &t.text(a, b)?,
                    c as u16,
                    c & 65536 != 0,
                    &t.space().read(d, e)?,
                )?;
                let len = response.len().min(f);
                t.space().write(d, &response[..len])?;
                Ok(len)
            }
            _ => Err("unsupported syscall".into()),
        }
    }
    fn wake(&mut self, t: &mut Task) {
        match t.state {
            State::Sleep(until) if arch::millis() >= until => t.state = State::Ready,
            State::Wait(pid, out) => {
                let child = self.tasks.iter().position(|p| {
                    p.parent == t.pid
                        && (pid == 0 || pid == p.pid)
                        && matches!(p.state, State::Exit(_))
                });
                if let Some(idx) = child {
                    let p = self.tasks.remove(idx).unwrap();
                    if let State::Exit(code) = p.state {
                        if out != 0 {
                            let _ = t.space().write(out, &code.to_le_bytes());
                        }
                        t.frame.x[10] = p.pid;
                        t.state = State::Ready;
                    }
                }
            }
            _ => {}
        }
    }
    pub fn step(&mut self) {
        net::poll();
        for _ in 0..self.tasks.len() {
            let Some(mut t) = self.tasks.pop_front() else {
                break;
            };
            self.wake(&mut t);
            if t.stopped || !matches!(t.state, State::Ready) {
                self.tasks.push_back(t);
                continue;
            }
            let previous = identity::change(t.owner);
            let satp = t.space().satp();
            arch::timer((5 - t.nice / 5) as u64);
            let start = arch::time();
            SWITCHES.fetch_add(1, Ordering::Relaxed);
            let event = unsafe { enter(&mut t.frame, satp) };
            t.cycles += arch::time() - start;
            match event.cause {
                TIMER => {
                    TICKS.fetch_add(1, Ordering::Relaxed);
                    t.preempts += 1;
                }
                8 => {
                    t.frame.pc += 4;
                    let value = self.syscall(&mut t);
                    t.frame.x[10] = value.unwrap_or(usize::MAX);
                }
                13 | 15 if t.vm.as_ref().unwrap().borrow_mut().fault(event.value) => {
                    FAULTS.fetch_add(1, Ordering::Relaxed);
                }
                cause => {
                    println!(
                        "trap: pid={} cause={} pc={:#x} addr={:#x}",
                        t.pid, cause, t.frame.pc, event.value
                    );
                    t.finish(if matches!(cause, 12 | 13 | 15) {
                        139
                    } else {
                        132
                    });
                }
            }
            identity::change(previous);
            if matches!(t.state, State::Exit(_)) {
                self.reparent(t.pid);
            }
            self.tasks.push_back(t);
            return;
        }
        arch::park();
    }
    fn reparent(&mut self, pid: usize) {
        for child in &mut self.tasks {
            if child.parent == pid {
                child.parent = 1;
            }
        }
    }
    fn apply_signal(t: &mut Task, sig: usize) -> Result<usize> {
        if matches!(t.state, State::Exit(_)) {
            return Err("already exited".into());
        }
        match sig {
            0 => {}
            2 | 9 | 15 => t.finish(128 + sig),
            19 | 20 => t.stopped = true,
            18 => t.stopped = false,
            _ => return Err("supported signals: 0 2 9 15 18 19 20".into()),
        }
        Ok(0)
    }
    fn task(&mut self, pid: usize) -> Result<&mut Task> {
        self.tasks
            .iter_mut()
            .find(|t| t.pid == pid && (identity::uid() == 0 || identity::uid() == t.owner))
            .ok_or("unknown or inaccessible PID".into())
    }
    pub fn signal(&mut self, pid: usize, sig: usize) -> Result<usize> {
        let t = self.task(pid)?;
        Self::apply_signal(t, sig)?;
        if matches!(t.state, State::Exit(_)) {
            self.reparent(pid);
        }
        Ok(0)
    }
    pub fn renice(&mut self, pid: usize, val: i32) -> Result<()> {
        if !(-20..=19).contains(&val) {
            return Err("nice range: -20..19".into());
        }
        let t = self.task(pid)?;
        if identity::uid() != 0 && val < t.nice {
            return Err("permission denied".into());
        }
        t.nice = val;
        Ok(())
    }
    pub fn status(&self, filter: Option<&str>) -> String {
        let mut s = String::from("PID  PPID USER     STATE    NI  PAGES  CPU-us  IRQ  NAME\n");
        if filter.is_none() {
            s.push_str("1    0    root     shell     0      -       -    -  init/sh\n");
        }
        for t in &self.tasks {
            if filter.is_some_and(|f| !t.name.contains(f)) {
                continue;
            }
            let state = if t.stopped {
                "stop".into()
            } else {
                match t.state {
                    State::Ready => "ready".into(),
                    State::Wait(..) => "wait".into(),
                    State::Futex(_) => "futex".into(),
                    State::Sleep(_) => "sleep".into(),
                    State::Exit(x) => format!("exit:{x}"),
                }
            };
            let _ = writeln!(
                s,
                "{:<4} {:<4} {:<8} {:<8} {:>2} {:>6} {:>7} {:>4}  {}",
                t.pid,
                t.parent,
                identity::name(t.owner),
                state,
                t.nice,
                t.vm.as_ref().map_or(0, |s| s.borrow().pages()),
                t.cycles / 10,
                t.preempts,
                t.name
            );
        }
        s
    }
    pub fn shell_children(&self) -> Vec<usize> {
        self.tasks
            .iter()
            .filter(|p| p.parent == 1 && (identity::uid() == 0 || p.owner == identity::uid()))
            .map(|p| p.pid)
            .collect()
    }
    pub fn pids(&self, filter: Option<&str>) -> Vec<usize> {
        self.tasks
            .iter()
            .filter(|t| {
                filter.is_none_or(|f| t.name.contains(f))
                    && (identity::uid() == 0 || identity::uid() == t.owner)
            })
            .map(|t| t.pid)
            .collect()
    }
    pub fn wait(&mut self, pid: usize, limit: Option<u64>) -> Result<(usize, String)> {
        let group = self.task(pid)?.group;
        if self.task(pid)?.parent != 1 {
            return Err("wait: not a shell child".into());
        }
        self.foreground = Some(group);
        self.output.clear();
        let start = arch::millis();
        let code = loop {
            let Some(pos) = self.tasks.iter().position(|t| t.pid == pid) else {
                break 127;
            };
            if let State::Exit(c) = self.tasks[pos].state {
                self.tasks.remove(pos);
                break c;
            }
            if self.tasks[pos].stopped {
                break 148;
            }
            if limit.is_some_and(|x| arch::millis() - start >= x) {
                let _ = self.signal(pid, 9);
                self.tasks.remove(pos);
                break 124;
            }
            match arch::get() {
                Some(3) => {
                    let _ = self.signal(pid, 2);
                }
                Some(26) => {
                    let _ = self.signal(pid, 20);
                }
                Some(c) => crate::console::queue(c),
                None => {}
            }
            self.step()
        };
        self.foreground = None;
        let s = String::from_utf8_lossy(&self.output).to_string();
        self.output.clear();
        Ok((code, s))
    }
}
