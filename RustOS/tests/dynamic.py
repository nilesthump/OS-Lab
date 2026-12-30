#!/usr/bin/env python3
"""Exercise a separate PIE and shared object on a disposable RustOS disk."""
import argparse
import os
from pathlib import Path
import subprocess
import tempfile

from network import BINARY, guest


def host(kernel, objects):
    """Run the actual kernel linker against the independently linked objects."""
    if objects is None:
        outputs = [p.parent for p in (kernel.parent / "build").glob("**/out/dynhello")
                   if (p.parent / "liblesson.so").exists()]
        if not outputs:
            raise SystemExit("Build the kernel first or specify --objects OUT_DIR")
        objects = max(outputs, key=lambda p: (p / "dynhello").stat().st_mtime_ns)
    test = Path(__file__).resolve().parents[1] / "user" / "dynamic_check.rs"
    with tempfile.TemporaryDirectory() as tmp:
        binary = Path(tmp) / ("linkcheck.exe" if os.name == "nt" else "linkcheck")
        subprocess.run(["rustc", "--edition=2021", "--test", test, "-o", binary],
                       env=dict(os.environ, OUT_DIR=str(objects.resolve())), check=True)
        subprocess.run([binary], check=True)


def run(kernel):
    with guest(kernel, False) as check:
        check("ldd /bin/hello", "statically linked")
        check("ldd /bin/dynhello", "liblesson.so => /lib/liblesson.so (0x41000000)")
        check("dynhello", "\ndynhello: 6 * 7 = 42\n")
        check("/bin/dynhello 19 137", "\ndynhello: 19 * 137 = 2603\n")
        check("dynhello 999999999 999999999", "999999998000000001")
        check("dynhello invalid 2", "usage: dynhello")
        check("install /bin/dynhello /tmp/copied && /tmp/copied 8 13", "8 * 13 = 104")
        check("ldd /tmp/copied", "liblesson.so => /lib/liblesson.so")
        check("install /lib/liblesson.so /tmp/noentry && /tmp/noentry", "invalid dynamic entry point")
        check("truncate -s 128 /tmp/copied && /tmp/copied", "invalid dynamic ELF")
        check("dynhello 2 3 | grep 6", "\ndynhello: 2 * 3 = 6\n")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--kernel", type=Path, default=BINARY)
    parser.add_argument("--host", action="store_true", help="also run host loader checks using rustc")
    parser.add_argument("--objects", type=Path, help="directory containing dynhello and liblesson.so")
    args = parser.parse_args()
    if args.host:
        host(args.kernel, args.objects)
    run(args.kernel)
