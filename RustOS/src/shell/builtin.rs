use super::*;
use crate::manual;
macro_rules! commands {
    ($($cmd:literal => $info:literal),+ $(,)?) => {
        pub const BUILTINS:&[&str]=&[$($cmd),+];
        fn info(cmd:&str)->Option<&'static str>{
            match cmd {$($cmd=>Some($info),)+_=>manual::usage(cmd)}
        }
    }
}
commands! {
    "help"=>"help [proc|fs|text|net|shell|NAME]   Show command groups or usage.",
    "commands"=>"commands   One command per line, including aliases built into the system.",
    "man"=>"man NAME   Show the implemented syntax for a command.",
    "which"=>"which NAME...   Locate user programs and built-ins.",
    "type"=>"type NAME...   Describe how the name resolves.",
    "version"=>"version   Kernel version, architecture and board.",
    "uname"=>"uname [-a|-r|-m|-n|-s]   Kernel identity.",
    "uptime"=>"uptime   Monotonic time since boot.",
    "date"=>"date [-u|+%s]   Read the Goldfish RTC in UTC.",
    "hostname"=>"hostname   Print the local host name.",
    "dmesg"=>"dmesg   Boot configuration and hardware report.",
    "nproc"=>"nproc   Number of online application processors.",
    "lscpu"=>"lscpu   CPU and MMU details.",
    "lsdev"=>"lsdev   Discovered devices.",
    "free"=>"free [-h|-k|-m]   Heap and page-frame usage.",
    "ldd"=>"ldd FILE   List resolved ELF shared libraries.",
    "swapon"=>"swapon [--show|/dev/vdb]   Show paging statistics or enable the private device.",
    "swapoff"=>"swapoff /dev/vdb   Stop paging if no pages remain on disk.",
    "vmstat"=>"vmstat   Memory totals and scheduler counters.",
    "ps"=>"ps [aux|-ef|-e]   PID, parent, owner, state, nice, pages, CPU time and preemptions.",
    "top"=>"top   One live process and memory snapshot.",
    "jobs"=>"jobs   Show the process table including stopped and finished jobs.",
    "pgrep"=>"pgrep TEXT   Print matching process IDs.",
    "pkill"=>"pkill TEXT   Terminate matching processes.",
    "kill"=>"kill [-SIGNAL] PID...   INT, KILL, TERM, STOP, TSTP or CONT.",
    "wait"=>"wait [PID]   Wait for a shell child or reap all finished jobs.",
    "fg"=>"fg [PID]   Continue a job and wait. Ctrl+C interrupts, Ctrl+Z suspends.",
    "bg"=>"bg [PID]   Continue a stopped process in the background.",
    "nice"=>"nice -n N PROGRAM ...   Set initial nice value (-20..19).",
    "renice"=>"renice N PID   Change the time quantum of a process.",
    "run"=>"run PROGRAM [ARGS...] [&]   Load a built-in user ELF or executable file.",
    "exec"=>"exec PROGRAM ...   Run a user ELF in the foreground of this kernel console.",
    "time"=>"time COMMAND ...   Show elapsed microseconds.",
    "timeout"=>"timeout SECONDS PROGRAM ...   Stop a foreground user task on deadline.",
    "id"=>"id [USER]   Print user and group IDs.",
    "whoami"=>"whoami   Effective user name.",
    "who"=>"who   Current serial console user.",
    "groups"=>"groups [USER]   Primary group name.",
    "su"=>"su student   Enter a restricted lab shell from the root console. Use exit to return.",
    "env"=>"env   Current environment.",
    "printenv"=>"printenv [NAME]   Display variables.",
    "export"=>"export NAME=VALUE ...   Set shell variables.",
    "unset"=>"unset NAME ...   Remove shell variables.",
    "alias"=>"alias [NAME=COMMAND]   Define or list simple word aliases.",
    "unalias"=>"unalias NAME   Remove a command alias.",
    "history"=>"history [-c]   List or clear command history.",
    "clear"=>"clear   Clear ANSI terminal.",
    "reset"=>"reset   Reset ANSI terminal and attributes.",
    "true"=>"true   Exit with zero status.",
    "false"=>"false   Exit with nonzero status.",
    "test"=>"test -f|-d|-e|-x|-n|-z VALUE, or test A =|!=|-eq|-ne|-lt|-gt|-le|-ge B",
    "["=>"[ EXPRESSION ]   Same predicates as test.",
    "source"=>"source FILE   Evaluate a multiline script in the current shell.",
    "sh"=>"sh FILE | sh -c 'COMMAND'   Evaluate in the current shell.",
    "."=>". FILE   Execute a text script.",
    "edit"=>"edit FILE   Line editor. p, a, i N, d N, c N, w, q and q!.",
    "ed"=>"ed FILE   Line editor. Type h for instructions.",
    "less"=>"less [FILE]   Display a page at a time. Space, b, q.",
    "more"=>"more [FILE]   Display a page at a time. Space, b, q.",
    "logout"=>"logout   Leave the student session or shut down the root console.",
    "exit"=>"exit   Leave the student session or shut down the root console.",
    "reboot"=>"reboot   Sync and restart via SBI.",
    "poweroff"=>"poweroff   Sync and stop the virtual machine.",
    "halt"=>"halt   Sync and stop the virtual machine.",
    "shutdown"=>"shutdown [-r|-h] [now]   Sync and stop or restart.",
}
const PROC:&str="Processes: ps top jobs pgrep pkill kill wait fg bg nice renice time timeout run exec\nUser ELF:  hello ucat sleep burn busy vmtest filetest forktest execdemo fault\n           smptest cowtest swaptest postest dynhello\nTry: busy &   then ps, kill $!, wait $!\n";
const SHELL:&str="Shell: help man commands which type clear reset history alias unalias\n       export unset env printenv test [ true false source . sh edit ed less more\nSystem: version uname uptime date hostname dmesg lscpu nproc lsdev free vmstat swapon swapoff ldd\n        who whoami id groups su logout exit sync reboot halt shutdown poweroff\nSyntax: 'literal' \"$USER\"  *.txt  < > >> | ; && ||  PROGRAM &\nScript: if/elif/else, for/while/until, break, continue, $(...), $((...))\n";
fn help(topic: &str) -> Result {
    Ok(match topic {
        "" => format!(
            "RustOS | {} commands | man NAME for usage\n{SHELL}{PROC}{}{}{}",
            system::all().len(),
            fs::HELP,
            tools::HELP,
            net::HELP
        ),
        "net" => net::HELP.into(),
        "shell" => SHELL.into(),
        "proc" => PROC.into(),
        "fs" => fs::HELP.into(),
        "text" => tools::HELP.into(),
        name => format!("{}\n", info(name).ok_or("unknown command")?),
    })
}
fn check(args: &[&str]) -> Result<bool> {
    let yes = match args {
        [] => false,
        [s] => !s.is_empty(),
        ["-d", path] => fs::is_dir(path),
        ["-e", path] => fs::is_dir(path) || fs::stat_len(path).is_ok(),
        ["-f", path] => !fs::is_dir(path) && fs::stat_len(path).is_ok(),
        ["-x", path] => fs::executable(path),
        ["-z", s] => s.is_empty(),
        ["-n", s] => !s.is_empty(),
        [a, "=" | "==", b] => a == b,
        [a, "!=", b] => a != b,
        [a, op, b] => {
            let x = a.parse::<i64>().map_err(|_| "expected number")?;
            let y = b.parse::<i64>().map_err(|_| "expected number")?;
            match *op {
                "-eq" => x == y,
                "-ne" => x != y,
                "-lt" => x < y,
                "-gt" => x > y,
                "-le" => x <= y,
                "-ge" => x >= y,
                _ => return Err("invalid predicate".into()),
            }
        }
        _ => return Err("usage: man test".into()),
    };
    Ok(yes)
}
fn number(s: &str) -> Result<usize> {
    s.trim_start_matches('%')
        .parse()
        .map_err(|_| "expected a number".into())
}
fn predicate(value: bool) -> Result {
    if value {
        Ok(String::new())
    } else {
        Err(String::new())
    }
}
pub(super) fn valid_key(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 256
        && !name.as_bytes()[0].is_ascii_digit()
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}
impl Shell {
    pub(super) fn builtin(&mut self, a: &[&str], input: &str) -> Result {
        let mut out = String::new();
        let pid = |s: Option<&&str>, default| -> Result<usize> {
            if let Some(p) = s {
                number(p)
            } else {
                Ok(default)
            }
        };
        match a {
            ["help"] => return help(""),
            ["help" | "man", name] => return help(name),
            ["commands"] => return Ok(system::all().join("\n") + "\n"),
            ["version" | "uname", "-a"] | ["version"] => {
                return Ok(format!("{}\n", system::VERSION))
            }
            ["uname"] | ["uname", "-s"] => return Ok("RustOS\n".into()),
            ["uname", "-r"] => return Ok(format!("{}\n", env!("CARGO_PKG_VERSION"))),
            ["uname", "-m"] => return Ok("riscv64\n".into()),
            ["hostname"] | ["uname", "-n"] => return Ok("rustos\n".into()),
            ["uptime"] => {
                let ms = arch::millis();
                return Ok(format!("up {}.{:03} seconds\n", ms / 1000, ms % 1000));
            }
            ["date"] | ["date", "-u"] => return Ok(system::date(arch::epoch())),
            ["date", "+%s"] => return Ok(format!("{}\n", arch::epoch())),
            ["dmesg"] => return Ok(system::boot_log() + &system::devices_text()),
            ["lsdev"] => return Ok(system::devices_text()),
            ["nproc"] => return Ok(format!("{}\n", crate::smp::count())),
            ["lscpu"] => return Ok(crate::smp::info()),
            ["free"] | ["free", "-h" | "-k"] => return Ok(system::mem()),
            ["free", "-m"] => {
                let (used, total) = crate::memory::usage();
                let free = crate::HEAP.lock().free();
                return Ok(format!(
                    "total: 128 MiB, available: {} MiB\n",
                    (free + (total - used) * 4096) >> 20
                ));
            }
            ["ldd", path] => return Ok(crate::dynamic::ldd(&fs::read(path)?)?),
            ["swapon"] | ["swapon", "--show"] => return Ok(crate::swap::status()),
            [op @ ("swapon" | "swapoff"), "/dev/vdb"] => {
                return crate::swap::enable(*op == "swapon")
            }
            ["vmstat"] => return Ok(system::mem() + &system::stats()),
            ["ps" | "jobs"] | ["ps", "aux" | "-ef" | "-e" | "-a"] => {
                return Ok(self.jobs.status(None))
            }
            ["top"] => return Ok(system::mem() + &self.jobs.status(None)),
            [op @ ("pgrep" | "pkill"), q] => {
                let ids = self.jobs.pids(Some(q));
                if ids.is_empty() {
                    return Err(String::new());
                }
                for id in ids {
                    if *op == "pgrep" {
                        writeln!(out, "{id}").unwrap()
                    } else {
                        self.jobs.signal(id, 15)?;
                    }
                }
            }
            ["kill", rest @ ..] => {
                let mut ids = rest;
                let mut sig = 15;
                if let Some(first) = rest.first().and_then(|s| s.strip_prefix('-')) {
                    ids = &rest[1..];
                    sig = match first.trim_start_matches("SIG") {
                        "INT" => 2,
                        "KILL" => 9,
                        "TERM" => 15,
                        "CONT" => 18,
                        "STOP" => 19,
                        "TSTP" => 20,
                        _ => number(first)?,
                    };
                }
                if ids.is_empty() {
                    return Err("kill: expected PID".into());
                }
                for id in ids {
                    self.jobs.signal(number(id)?, sig)?;
                }
            }
            ["renice", n, id] => self.jobs.renice(number(id)?, priority(n)?)?,
            ["fg" | "bg", rest @ ..] if rest.len() <= 1 => {
                let id = pid(rest.first(), self.last_pid)?;
                self.jobs.signal(id, 18)?;
                if a[0] == "fg" {
                    return self.wait(id, None);
                }
            }
            ["wait", id] => return self.wait(number(id)?, None),
            ["wait"] => {
                for id in self.jobs.shell_children() {
                    match self.wait(id, None) {
                        Ok(s) => out += &s,
                        Err(e) => {
                            let _ = writeln!(out, "{e}");
                        }
                    }
                }
            }
            ["whoami"] => return Ok(identity::name(identity::uid()) + "\n"),
            ["who"] => return Ok(identity::name(identity::uid()) + " ttyS0\n"),
            ["id" | "groups", extra @ ..] if extra.len() <= 1 => {
                let id = if let Some(name) = extra.first() {
                    identity::lookup(name).ok_or("unknown user")?
                } else {
                    identity::uid()
                };
                let name = identity::name(id);
                if a[0] == "groups" {
                    return Ok(name + "\n");
                }
                return Ok(format!(
                    "uid={id}({name}) gid={id}({name}) groups={id}({name})\n"
                ));
            }
            ["su", "student"] if identity::uid() == 0 => {
                if self.depth != 1 {
                    return Err("su only at console".into());
                }
                identity::change(1000);
                self.environment();
                self.history.clear();
                fs::command(&["cd"], "").unwrap()?;
            }
            ["su", ..] => return Err("su: only root may start a student session".into()),
            ["printenv", key] => return Ok(self.env.get(*key).ok_or("")?.clone() + "\n"),
            ["env" | "printenv"] => {
                for (k, v) in &self.env {
                    let _ = writeln!(out, "{k}={v}");
                }
                let _ = writeln!(out, "PWD={}", fs::cwd());
            }
            ["alias"] => {
                for (k, v) in &self.aliases {
                    let _ = writeln!(out, "alias {k}='{v}'");
                }
            }
            ["export" | "alias", bindings @ ..] if !bindings.is_empty() => {
                let map = if a[0] == "export" {
                    &mut self.env
                } else {
                    &mut self.aliases
                };
                for item in bindings {
                    let (k, v) = item.split_once('=').ok_or("expected NAME=VALUE")?;
                    if !valid_key(k) || v.len() > 4096 || map.len() >= 128 && !map.contains_key(k) {
                        return Err("invalid name or variable limit".into());
                    }
                    map.insert(k.into(), v.into());
                }
            }
            ["unset" | "unalias", names @ ..] => {
                for name in names {
                    if a[0] == "unset" {
                        self.env.remove(*name);
                    } else {
                        self.aliases.remove(*name);
                    }
                }
            }
            ["type" | "which", names @ ..] if !names.is_empty() => {
                for name in names {
                    if let Some(s) = self.aliases.get(*name) {
                        let _ = writeln!(out, "{name}: alias {s}");
                    } else if let Some(s) = system::find(name) {
                        let _ = writeln!(out, "{s}");
                    } else if system::all().contains(name) {
                        let _ = writeln!(out, "{name}: shell built-in");
                    } else {
                        return Err(format!("{name}: not found"));
                    }
                }
            }
            ["history"] => {
                for (i, line) in self.history.iter().enumerate() {
                    let _ = writeln!(out, "{:4}  {line}", i + 1);
                }
            }
            ["history", "-c"] => self.history.clear(),
            ["clear"] => print!("\x1b[2J\x1b[H"),
            ["reset"] => print!("\x1bc"),
            ["true"] => {}
            ["false"] => return predicate(false),
            ["test", args @ ..] | ["[", args @ .., "]"] => return predicate(check(args)?),
            ["sh", "-c", line] => return self.eval(line),
            ["source" | "sh" | ".", path] => {
                if fs::stat_len(path)? > 65536 {
                    return Err("script size limit".into());
                }
                let text =
                    String::from_utf8(fs::read(path)?).map_err(|_| "invalid UTF-8 script")?;
                return self.eval(&text);
            }
            ["edit" | "ed", path] => return self.edit(path),
            ["less" | "more", paths @ ..] if paths.len() <= 1 => {
                let text = if let Some(path) = paths.first() {
                    String::from_utf8(fs::read(path)?).map_err(|_| "not UTF-8")?
                } else {
                    input.into()
                };
                if text.len() > 256 * 1024 {
                    return Err("pager input exceeds 256 KiB".into());
                }
                let lines: Vec<_> = text.lines().collect();
                let mut n: usize = 0;
                loop {
                    let end = (n + 22).min(lines.len());
                    println!("{}", lines[n..end].join("\n"));
                    if end >= lines.len() {
                        break;
                    }
                    print!("--More--");
                    let key = console::get(&mut self.jobs);
                    print!("\r\x1b[2K");
                    match key {
                        b'q' | 3 => break,
                        b'b' => n = n.saturating_sub(22),
                        _ => n = end,
                    }
                }
            }
            ["exit" | "logout"] if identity::uid() != 0 => {
                if self.depth != 1 {
                    return Err("logout only at console".into());
                }
                identity::change(0);
                self.environment();
                self.history.clear();
                fs::command(&["cd", "/"], "").unwrap()?;
            }
            ["exit" | "logout" | "reboot" | "poweroff" | "halt" | "shutdown"]
            | ["shutdown", "-h" | "-r" | "now"]
            | ["shutdown", "-h" | "-r", "now"] => {
                if identity::uid() != 0 {
                    return Err("requires root".into());
                }
                if let Err(error) = fs::sync() {
                    println!("sync: {error}");
                }
                println!("RustOS stopped.");
                arch::shutdown(a[0] == "reboot" || a.contains(&"-r"))
            }
            [name, ..] if info(name).is_some() => return Err(help(name)?.trim_end().into()),
            [name, ..] => {
                self.status = 127;
                return Err(format!("{name}: command not found"));
            }
            _ => {}
        }
        Ok(out)
    }
    fn edit(&mut self, path: &str) -> Result {
        let data = match fs::stat_len(path) {
            Ok(n) if n > 128 * 1024 => return Err("editor file limit".into()),
            Ok(_) => fs::read(path)?,
            Err(_) => Vec::new(),
        };
        let mut text = String::from_utf8(data).map_err(|_| "not a text file")?;
        let mut dirty = false;
        println!("{path}, {} bytes. h for help.", text.len());
        loop {
            let cmd = match console::readline(&mut self.jobs, "ed> ", &VecDeque::new()) {
                Line::Text(s) => s,
                Line::Cancel => continue,
                Line::End => "q".into(),
            };
            let (op, num) = cmd.split_once(' ').unwrap_or((&cmd, ""));
            match op{
                "h"=>println!("p print | a append | i N insert | c N change | d N delete | w save | q quit | q! discard"),
                "p"=>for (i,l) in text.lines().enumerate(){println!("{}\t{l}",i+1)},
                "d"|"c"|"i"|"a"=>{
                    let mut lines:Vec<_>=text.lines().map(String::from).collect();
                    let idx=if op=="a"{lines.len()}else if let Some(i)=num.parse::<usize>().ok().and_then(|n|n.checked_sub(1)).filter(|n|*n<lines.len()){
                        i
                    }else{println!("invalid line");continue};
                    if op!="d"{
                        let Line::Text(s)=console::readline(&mut self.jobs,"> ",&VecDeque::new())else{continue};
                        if text.len()+s.len()+1>128*1024{println!("size limit");continue}
                        if op=="c"{lines[idx]=s;}else{lines.insert(idx,s);}
                    }else{lines.remove(idx);}
                    text=lines.join("\n");if !lines.is_empty(){text.push('\n')}dirty=true;
                }
                "w"=>match fs::write(path,text.as_bytes(),false){
                    Ok(())=>{dirty=false;println!("{} bytes saved",text.len());}Err(e)=>println!("{e}")
                }
                "q" if dirty=>println!("unsaved changes, use w or q!"),
                "q"|"q!"=>break,_=>println!("h for help")
            }
        }
        Ok(String::new())
    }
}
