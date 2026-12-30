#!/usr/bin/env python3
"""Check persistent and volatile storage across independent QEMU lifetimes."""
import argparse
from contextlib import contextmanager
from pathlib import Path
import queue
import subprocess
import sys
import tempfile
import threading
import time

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from run import BINARY, machine


ROOT = "root@rustos:/# "
STUDENT = "student@rustos:/home/student$ "
MISSING = "no such file or directory"


@contextmanager
def boot(kernel, disk, expected):
    """Read a full serial prompt before sending each command, including after su."""
    cmd = machine(kernel, disk, net=False)
    with subprocess.Popen(cmd, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                          stderr=subprocess.STDOUT, bufsize=0) as proc:
        output = queue.Queue()

        def read_serial():
            while True:
                data = proc.stdout.read(4096)
                output.put(data)
                if not data:
                    return

        reader = threading.Thread(target=read_serial, daemon=True)
        reader.start()

        def check(line, *wanted, prompt=ROOT, absent=()):
            if line:
                proc.stdin.write((line + "\r").encode())
            deadline = time.monotonic() + 25
            response = bytearray()
            while not response.endswith(prompt.encode()):
                try:
                    chunk = output.get(timeout=max(0, deadline - time.monotonic()))
                except queue.Empty:
                    raise AssertionError(("prompt timeout", line, response[-1024:])) from None
                if not chunk:
                    raise AssertionError(("QEMU exited early", line, response[-1024:]))
                response.extend(chunk)
            text = response.decode(errors="replace").replace("\r", "")
            for marker in wanted:
                if marker not in text:
                    raise AssertionError((line, "missing", marker, text))
            for marker in absent:
                if marker in text:
                    raise AssertionError((line, "unexpected", marker, text))
            print("PASS", line or expected)
            return text

        try:
            check("", expected)
            yield check
            proc.stdin.write(b"poweroff\r")
            if proc.wait(timeout=15) != 0:
                raise AssertionError("poweroff failed")
        finally:
            if proc.poll() is None:
                proc.kill()
            reader.join(timeout=5)


def persistent(kernel, path):
    with boot(kernel, path, "initialized rustfs on /dev/vda") as check:
        check("mount", "/dev/vda on / type rustfs")
        check("mkdir /tmp/data && echo retained > /tmp/data/keep && cat /tmp/data/keep",
              "\nretained\n")
        check("echo gone > /tmp/data/remove && cat /tmp/data/remove", "\ngone\n")
        check("echo restricted > /tmp/owner && chmod 600 /tmp/owner && stat /tmp/owner",
              "Mode: 0600", "Uid: 0 (root)")
        check("sync && echo synced", "\nsynced\n")

    with boot(kernel, path, "mounted rustfs on /dev/vda") as check:
        check("cat /tmp/data/keep /tmp/data/remove", "\nretained\ngone\n")
        check("su student", prompt=STUDENT)
        check("id", "uid=1000(student)", prompt=STUDENT)
        check("cat /tmp/data/keep", "\nretained\n", prompt=STUDENT)
        check("cat /tmp/owner", "permission denied", prompt=STUDENT, absent=("restricted",))
        check("echo changed > /tmp/owner", "permission denied", prompt=STUDENT)
        check("echo student-file > note && cat note", "\nstudent-file\n", prompt=STUDENT)
        check("exit")
        check("whoami", "\nroot\n")
        check("cat /tmp/owner", "\nrestricted\n")
        check("rm /tmp/data/remove && cat /tmp/data/remove", MISSING, absent=("\ngone\n",))

    with boot(kernel, path, "mounted rustfs on /dev/vda") as check:
        check("cat /tmp/data/remove", MISSING, absent=("\ngone\n",))
        check("cat /tmp/data/keep /home/student/note", "\nretained\nstudent-file\n")
        check("stat /home/student/note", "Uid: 1000 (student)")
        check("cat /tmp/owner", "\nrestricted\n")


def unfamiliar_disk(kernel, path):
    # Both filesystem header sectors are blank. Unknown data only at the end
    # of a disk must still prevent automatic initialization of that disk.
    marker = b"preserve-unrecognized-volume"
    snapshot = bytes(16 * 1024 * 1024 - len(marker)) + marker
    path.write_bytes(snapshot)
    with boot(kernel, path, "unrecognized nonempty device, using volatile ramfs") as check:
        check("mount", "ramfs on / type ramfs (rw,volatile)")
        check("echo temporary > /tmp/test && sync && cat /tmp/test", "\ntemporary\n")
    if path.read_bytes() != snapshot:
        raise AssertionError("unknown disk was modified")
    print("PASS unknown image unchanged byte-for-byte")


def ram_only(kernel):
    notice = "no block device, using volatile ramfs"
    with boot(kernel, None, notice) as check:
        check("mount", "ramfs on / type ramfs (rw,volatile)")
        check("echo ephemeral > /tmp/volatile && cat /tmp/volatile", "\nephemeral\n")
    with boot(kernel, None, notice) as check:
        check("cat /tmp/volatile", MISSING, absent=("\nephemeral\n",))


def run(kernel):
    with tempfile.TemporaryDirectory() as tmp:
        persistent(kernel, Path(tmp) / "persistent.img")
        unfamiliar_disk(kernel, Path(tmp) / "foreign.img")
        ram_only(kernel)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--kernel", type=Path, default=BINARY)
    run(parser.parse_args().kernel)
