#!/usr/bin/env python3
"""Run the real shell and guest VFS on a disposable, offline VirtIO disk."""
import argparse
from pathlib import Path

from network import BINARY, guest


def run(kernel):
    with guest(kernel, False) as check:
        # Match complete output lines, not the serial console's input echo.
        check("mkdir -p /tmp/src /tmp/out && pwd", "\n/\n")
        check(r"printf 'cpu 3\nram 4\n' > /tmp/src/a && wc -l < /tmp/src/a", "\n2\n")
        check("echo cpu 2 >> /tmp/src/a && cat /tmp/src/a", "\ncpu 3\nram 4\ncpu 2\n")
        check("head -n2 /tmp/src/a | tail -n1", "\nram 4\n")
        check("grep '^cpu' /tmp/src/a | awk '{ sum += $2 } END { print sum }'", "\n5\n")
        check("cut -d ' ' -f1 /tmp/src/a | sort | uniq -c", "\n      2 cpu\n      1 ram\n")
        check("sed 's/cpu/core/g' /tmp/src/a | tee /tmp/src/b | wc -c", "\n20\n")
        check("sort -nr -k2 /tmp/src/b | head -n2", "\nram 4\ncore 3\n")
        check("seq 1 8 | tail -n3 | paste -sd,", "\n6,7,8\n")
        check("echo 'a b 你好' | tr 'a-z' 'A-Z' | rev", "\n好你 B A\n")
        check("expr 2 + 4 '*' 3", "\n14\n")
        check("printf abc | cksum", "\n1219131554 3\n")
        check("printf abc | xxd -p | xxd -rp", "\nabc\n")
        check("base64 /tmp/src/b | base64 -d | cmp - /tmp/src/b && echo intact", "\nintact\n")
        check("grep -q absent /tmp/src/a || echo missing", "\nmissing\n")
        check("cp /tmp/src/a /tmp/copy && mv /tmp/copy /tmp/moved && cat /tmp/moved | wc -w", "\n6\n")
        check("ln -s /tmp/moved /tmp/link && readlink /tmp/link", "\n/tmp/moved\n")
        check("rm /tmp/moved && cat /tmp/link || echo dangling", "\ndangling\n")
        check("tar -cf /tmp/files.tar -C /tmp src && tar -tf /tmp/files.tar", "\nsrc/\nsrc/a\nsrc/b\n")
        check("tar -xf /tmp/files.tar -C /tmp/out && cat /tmp/out/src/b", "\ncore 3\nram 4\ncore 2\n")
        check("cmp /tmp/src/a /tmp/out/src/a && echo equal", "\nequal\n")
        # An existing member aborts the entire restore. The earlier absent
        # member must stay absent, and the conflicting copy must not change.
        check("rm /tmp/out/src/a && echo mine > /tmp/out/src/b && cat /tmp/out/src/b", "\nmine\n")
        check("tar -xf /tmp/files.tar -C /tmp/out", "file exists")
        check("cat /tmp/out/src/a || cat /tmp/out/src/b", "\nmine\n")
        check("cat /tmp/src/* | wc -l", "\n6\n")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--kernel", type=Path, default=BINARY)
    run(parser.parse_args().kernel)
