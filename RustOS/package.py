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
    bundle.writestr('README.txt', """RustOS · OS-Lab
RV64 / QEMU virt · 128 MiB · 1 hart

完整解压。主机需要 Python 3 和带 OpenSBI 的 qemu-system-riscv64。
已包含编译好的 RISC-V 内核，不需要安装 Rust。请勿直接双击 rustos.elf。
Linux 或 macOS 在此目录运行 sh start.sh
Windows 将 QEMU 加入 PATH 后运行 start.cmd
也可运行 python3 run.py --kernel rustos.elf

默认用 disk.img 保存数据。首次启动自动创建这个专用镜像。
--ram 使用临时内存盘，--offline 关闭虚拟网卡。
输入 help 查看分类，commands 列出全部命令，man ls 显示用法。
可以试试 hello、forktest、vmtest、ls -la /、ip addr、nettest。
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
