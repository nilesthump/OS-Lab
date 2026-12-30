#!/usr/bin/env python3
"""Build and boot RustOS. No shell commands are emulated by this launcher."""
import argparse
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parent
TARGET = 'riscv64gc-unknown-none-elf'
BINARY = ROOT / 'target' / TARGET / 'release' / 'rustos'

def machine(kernel, disk, net=True, cpus=2, swap=None, keyboard=False, console=None):
    qemu = os.getenv('QEMU', 'qemu-system-riscv64')
    if not shutil.which(qemu):
        raise SystemExit('Missing qemu-system-riscv64. See RustOS/README.md for prerequisites.')
    cmd = [qemu, '-machine', 'virt', '-cpu', 'rv64', '-m', '128M', '-smp', str(cpus),
           '-bios', os.getenv('RUSTOS_BIOS', 'default'), '-kernel', str(kernel),
           '-display', 'none', '-monitor', 'none', '-chardev', 'stdio,id=uart,signal=off', '-serial', 'chardev:uart',
           '-global', 'virtio-mmio.force-legacy=false']
    if disk:
        disk = Path(disk).resolve()
        if not disk.exists():
            with disk.open('xb') as img:
                img.truncate(16 * 1024 * 1024)
        if not disk.is_file() or disk.stat().st_size != 16 * 1024 * 1024:
            raise SystemExit('Expected a dedicated 16 MiB file. Existing file left untouched.')
        cmd += ['-drive', 'if=none,id=hd0,format=raw,file=' + str(disk).replace(',', ',,'),
                '-device', 'virtio-blk-device,drive=hd0']
    if swap is not None:
        # Always create a new file. Never format a pre-existing path.
        with Path(swap).open('xb') as area:
            area.write(b'RUSTOS-SWAP-1\n')
            area.truncate(16 * 1024 * 1024)
        cmd += ['-drive','if=none,id=sw0,format=raw,file='+str(Path(swap).resolve()).replace(',',',,'),
                '-device','virtio-blk-device,drive=sw0,serial=rustos-swap']
    if keyboard:
        cmd += ['-device','virtio-keyboard-device']
    if console:
        cmd += ['-device','virtio-serial-device','-chardev','file,id=log,path='+str(console).replace(',',',,'),
                '-device','virtconsole,chardev=log']
    if net:
        cmd += ['-netdev', 'user,id=n0', '-device', 'virtio-net-device,netdev=n0,mac=52:54:00:12:34:56']
    else:
        cmd += ['-nic','none']
    return cmd

def build():
    subprocess.run(['cargo','build','--release','--locked'],cwd=ROOT,check=True)

if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('--kernel',type=Path,help='use a prebuilt ELF instead of compiling')
    cli.add_argument('--cpus', type=int,choices=range(1,5),default=2,help='number of RV64 harts')
    cli.add_argument('--disk',type=Path,default=ROOT/'disk.img',help='dedicated RustOS data image')
    cli.add_argument('--ram',action='store_true',help='boot without a disk')
    cli.add_argument('--offline',action='store_true',help='omit the network adapter')
    cli.add_argument('--no-swap', action='store_true',help='disable private swap device')
    cli.add_argument('--keyboard', action='store_true',help='attach a VirtIO keyboard for monitor key input')
    cli.add_argument('--console-log', type=Path, help='mirror guest output to a new VirtIO console log')
    args = cli.parse_args()
    if not args.kernel:
        build()
    with tempfile.TemporaryDirectory(prefix='rustos-') as tmp:
        if args.console_log:
            # Do not overwrite existing files or the disk/kernel.
            args.console_log.touch(exist_ok=False)
        swap = None if args.ram or args.no_swap else Path(tmp)/'swap.img'
        cmd = machine(args.kernel or BINARY, None if args.ram else args.disk, not args.offline,
                      args.cpus, swap, args.keyboard, args.console_log)
        try:
            result = subprocess.call(cmd)
        except KeyboardInterrupt:
            result = 130
    sys.exit(result)
