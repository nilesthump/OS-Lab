#!/usr/bin/env python3
"""Create a portable RV64 ELF bundle without a toolchain or a guest disk."""
import json
import subprocess
from pathlib import Path
from zipfile import ZipFile, ZIP_DEFLATED

from run import BINARY, ROOT

destination = ROOT / 'target' / 'RustOS-RV64.zip'
metadata = json.loads(subprocess.check_output(
    ['cargo', 'metadata', '--format-version=1', '--locked', '--offline'],cwd=ROOT))
with ZipFile(destination, 'w', compression=ZIP_DEFLATED, compresslevel=9, strict_timestamps=False) as bundle:
    bundle.write(BINARY, 'rustos.elf')
    bundle.write(ROOT/'run.py', 'run.py')
    bundle.write(ROOT.parent/'LICENSE.txt','LICENSE.txt')
    bundle.writestr('start.cmd', '@echo off\r\ncd /d "%~dp0"\r\npython run.py --kernel rustos.elf %*\r\nif errorlevel 1 pause\r\n')
    bundle.writestr('start.sh', '#!/bin/sh\ncd "$(dirname "$0")" || exit 1\nexec python3 run.py --kernel rustos.elf "$@"\n')
    bundle.writestr('README.txt', """RustOS v0.2.0 · OS-Lab
RV64 / QEMU virt · 128 MiB · 2 harts by default

完整解压。主机需要 Python 3.10 或以上版本和带 OpenSBI 的 qemu-system-riscv64。
已包含编译好的 RISC-V 内核，不需要安装 Rust。请勿直接双击 rustos.elf。
Linux 或 macOS 在此目录运行 sh start.sh
Windows 将 QEMU 加入 PATH 后运行 start.cmd
也可运行 python3 run.py --kernel rustos.elf

默认用 disk.img 保存数据。首次启动自动创建这个专用镜像。
交换盘使用单独的临时文件。--no-swap 关闭换页，--ram 使用临时内存盘并关闭换页。
--cpus 1 至 --cpus 4 可选核心数，--offline 关闭虚拟网卡。
--console-log FILE 同时输出到新的控制台日志。
输入 help 查看分类，commands 列出全部命令，man ls 显示用法。
试试 lscpu、smptest、cowtest、swaptest、swapon --show、postest、forktest。
用 ldd /bin/dynhello 查看依赖，运行 dynhello 6 7，用 nettest -6 测试 IPv6。
使用 poweroff 关机。运行中的镜像不应被其他程序同时打开。

https://github.com/nilesthump/OS-Lab/tree/master/RustOS
https://nilesthump.github.io/OS-Lab/RustOS/
""".encode('utf-8-sig'))
    for package in metadata['packages']:
        directory = Path(package['manifest_path']).parent
        for notice in directory.glob('LICENSE*'):
            if notice.is_file():
                bundle.write(notice, f"licenses/{package['name']}-{package['version']}/{notice.name}")
print(destination)
