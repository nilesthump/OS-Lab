#!/usr/bin/env python3
"""Assertions against actual user instructions, traps, syscalls and task state."""
import argparse
import re
from pathlib import Path

from storage import BINARY, boot


def run(kernel):
    with boot(kernel, None, "using volatile ramfs") as check:
        names = check("commands").splitlines()[1:-1]
        assert len(names) == len(set(names)) >= 150
        docs = check("man forktest && man ping && man chmod && man cat && man sh")
        assert "unknown command" not in docs
        before = int(re.search(r"FramesUsed: (\d+)", check("free"))[1])
        check("hello", "hello from U-mode pid=2 ppid=1 uid=0")
        check("execdemo", "pid=3 ppid=1 uid=0 exec-ok")
        check("forktest", "PASS fork pipe wait", "status=17", "PASS clone shared memory futex")
        check("vmtest", "PASS mmap munmap pointer-check")
        check("vmstat", "demand_faults 1")
        check("filetest", "PASS open write close read")
        check("ucat /tmp/rustos-fd-test | tr a-z A-Z", "\nUSERSPACE\n")
        check("printf 'pipe to userspace' | ucat", "\npipe to userspace\n")
        check("cp /bin/hello /tmp/copy && /tmp/copy loaded", "user ELF pid=", "/tmp/copy loaded")
        check("fault", "cause=13", "addr=0x80200000", "exit 139")
        check("echo $?", "\n139\n")
        check("hello alive", "uid=0 alive")
        check("echo 'not ELF' > /tmp/bad && chmod 755 /tmp/bad && /tmp/bad", "unsupported ELF")
        a = int(re.search(r"\[(\d+)\] busy", check("busy &"))[1])
        b = int(re.search(r"\[(\d+)\] busy", check("nice -n 10 busy &"))[1])
        check("sleep 1")
        table = check("ps")
        for pid in [a, b]:
            # Neither spin loop ever voluntarily yields.
            row = next(r.split() for r in table.splitlines() if r.startswith(str(pid) + " "))
            assert row[3] == "ready" and int(row[7]) > 0, row
        check(f"kill -STOP {a} && jobs", "stop ")
        check(f"bg {a} && renice 5 {a} && ps", "ready")
        check("kill -9 $! && wait $!", "exit 137")
        check(f"kill {a} && wait {a}", "exit 143")
        check("timeout 1 busy", "timed out")
        check("free", f"FramesUsed: {before}\n")
        check("export ITEM='two words' && echo \"$ITEM\"", "\ntwo words\n")
        check("false && echo wrong || echo right", "\nright\n", absent=("\nwrong\n",))
        check("alias ll='ls -l' && ll /proc", "meminfo", "cpuinfo")
        check(r"printf 'echo first\necho second\n' > /tmp/script && sh /tmp/script", "\nfirst\nsecond\n")
        check("test -f /tmp/script && echo found", "\nfound\n")
        check("ed /tmp/edited", prompt="ed> ")
        check("a", prompt="> ")
        check("hello editor", prompt="ed> ")
        check("w", "bytes saved", prompt="ed> ")
        check("q")
        check("cat /tmp/edited", "\nhello editor\n")
        check("notacommand", "command not found")
        check("echo $?", "\n127\n")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--kernel", type=Path, default=BINARY)
    run(parser.parse_args().kernel)
