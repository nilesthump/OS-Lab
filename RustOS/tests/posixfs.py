#!/usr/bin/env python3
"""Exercise the RV64 user-mode file ABI and shell against one disposable disk."""
import argparse
from pathlib import Path
import tempfile

from storage import BINARY, MISSING, STUDENT, boot

POSTEST = (
    "PASS openat dup seek pread pwrite fstat",
    "PASS link rename unlink truncate",
    "PASS mkdirat getdents64 symlink readlinkat",
)


def run(kernel):
    with tempfile.TemporaryDirectory() as temp:
        image = Path(temp) / "posix.img"
        with boot(kernel, image, "initialized rustfs on /dev/vda") as check:
            check("postest", *POSTEST, absent=("FAIL",))
            check("stat /tmp/rustos-posix-lab", MISSING)
            check("mkdir -p -m 751 /tmp/fd/lab && stat /tmp/fd/lab", "Mode: 0751")
            check("echo original > /tmp/fd/lab/one && ln /tmp/fd/lab/one /tmp/fd/two")
            check("echo newer > /tmp/fd/other && mv -n /tmp/fd/other /tmp/fd/two")
            check("cp -n /tmp/fd/other /tmp/fd/lab/one && cat /tmp/fd/two", "\noriginal\n")
            check("stat /tmp/fd/two", "Links: 2")
            check("ln -s lab/one /tmp/fd/link && echo extra >> /tmp/fd/link")
            check("touch -c /tmp/fd/missing && stat /tmp/fd/missing", MISSING)
            check("sync && echo committed", "\ncommitted\n")

        with boot(kernel, image, "mounted rustfs on /dev/vda") as check:
            check("cat /tmp/fd/two /tmp/fd/other", "\noriginal\nextra\nnewer\n")
            check("readlink /tmp/fd/link", "\nlab/one\n")
            check("stat -L /tmp/fd/link", "Links: 2")
            check("su student", prompt=STUDENT)
            check("postest", *POSTEST, prompt=STUDENT, absent=("FAIL",))
            check("echo blocked > /tmp/fd/link", "permission denied", prompt=STUDENT)
            check("exit")
            check("rm /tmp/fd/lab/one && stat /tmp/fd/two", "Links: 1")
            check("cat /tmp/fd/link", MISSING)
            check("cat /tmp/fd/two", "\noriginal\nextra\n")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--kernel", type=Path, default=BINARY)
    run(parser.parse_args().kernel)
