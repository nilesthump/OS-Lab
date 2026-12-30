# RustOS

[返回 OS-Lab](../) · [串口实机演示](https://nilesthump.github.io/OS-Lab/RustOS/) · [内核设计与系统调用](docs/kernel.md) · [自动验收](../.github/workflows/rustos.yml)

这是一个运行在 QEMU `virt` 板上的单核 RV64 教学操作系统。OpenSBI 启动 Rust 编写的 S 态内核，内核建立 Sv39 页表、探测设备并进入串口控制台。用户程序是单独链接的静态 ELF，运行在 U 态。内核和用户程序都用 `#![no_std]`，入口和陷入返回用了少量汇编。宿主机启动器只负责构建、准备数据盘和启动 QEMU。

![RustOS 的 QEMU 串口会话](../site/RustOS/poster.jpg)

## 启动

### 预编译包

从 [RustOS 工作流](https://github.com/nilesthump/OS-Lab/actions/workflows/rustos.yml) 的成功构建获取产物并解压到可写目录。若外层是 Actions 下载包，再解开其中的 `RustOS-RV64.zip`。需要 Python 3.10 或以上版本，以及带 OpenSBI 的 `qemu-system-riscv64`。在 Linux 或 macOS 上执行以下命令。

```sh
sh start.sh
```

Windows 安装 Python 和含 RISC-V 系统模拟器的 QEMU，把两者加入 PATH，然后运行 `start.cmd`。可用环境变量 `QEMU` 指定模拟器路径，`RUSTOS_BIOS` 指定 OpenSBI 的 `fw_dynamic.bin` 路径。也可以直接在解压目录执行 `python3 run.py --kernel rustos.elf`。

### 从源码启动

以下命令适用于 Ubuntu 24.04 和已安装 rustup 的开发环境。请在本项目目录内构建，Cargo 需要读取这里的目标配置。

```sh
sudo apt-get update
sudo apt-get install -y python3 qemu-system-misc opensbi
cd RustOS
rustup target add riscv64gc-unknown-none-elf
python3 run.py
```

也可以用 `cargo run --release --locked`。Debian 13 可单独安装 `qemu-system-riscv`。硬件参数固定为一个 hart 和 128 MiB RAM。在串口看到 `root@rustos:/#` 后可直接输入命令。执行 `poweroff` 退出，`reboot` 重新启动。

| 选项 | 用途 |
| --- | --- |
| `--disk lesson.img` | 使用独立的 16 MiB 数据镜像。默认在启动器旁创建 `disk.img` |
| `--ram` | 不连接数据盘，关机后临时文件消失 |
| `--offline` | 不连接虚拟以太网卡，仍然提供回环网络 |
| `--kernel PATH` | 启动已经链接的内核，无需 Cargo |

数据盘只用于 RustOS，不能把宿主机分区或其他有效数据文件交给它。一次仅启动一个访问同一数据盘的实例。初次启动会检查空盘，无法识别的非空盘会保留原内容并降级到内存文件系统。持久化采用双槽快照，16 MiB 数据盘的有效容量约为 8 MiB。

## 一次可复现的实验

逐行执行。第一次 `ps` 可观察后台进程，数秒后再次执行可看到 CPU 时间和抢占次数增加。进程不主动让出 CPU，串口仍能响应。

```sh
help
commands | wc -l
man ls
hello
busy &
ps
ps
kill $!
wait $!
forktest
vmtest
vmstat
fault
hello still-running
```

`wait` 会报告终止状态 143。故意访问内核地址的 `fault` 会触发异常 13，单个进程退出 139。随后 `hello` 应仍可运行。

```sh
mkdir -p /tmp/lab
printf 'alice 7\nbob 9\nalice 3\n' > /tmp/lab/scores
grep '^alice' /tmp/lab/scores | awk '{ sum += $2 } END { print sum }'
tar -cf /tmp/lab.tar -C /tmp lab
ls -lh /tmp
df -h
sync
ip addr
ping -c 1 10.0.2.2
nettest
listen tcp 7788
printf hello | ucat tcp://localhost:7788
listen stop tcp 7788
poweroff
```

用同一数据盘重启后执行 `cat /tmp/lab/scores`。数据应与关机前一致。网络测试中的 `10.0.2.2` 是 QEMU 用户网络的网关。离线启动时请跳过该地址的测试。

## 命令范围

`commands` 给出当前版本的 **155 个命令入口**，包括别名、同一工具的不同入口和实验程序。输入 `man 名称` 查看本系统实际支持的参数。使用方向键编辑或查历史，Tab 补全，Ctrl+C 中断前台用户任务，Ctrl+Z 暂停，Ctrl+D 在空行退出。界面为英文，文本和文件名可用 UTF-8。

| 入口 | 功能 |
| --- | --- |
| `help proc` | 任务、信号、作业控制、用户态测试程序 |
| `help fs` | [30 个文件与目录命令](docs/filesystem.md)，包括权限、链接和空间统计 |
| `help text` | [38 个文本、比较和归档入口](docs/tools.md)，包括 grep、sed、awk、tar |
| `help net` | [15 个网络入口](docs/network.md)，包括 DHCP、DNS、TCP、UDP 和 HTTP |
| `help shell` | 环境变量、别名、脚本、权限切换、系统信息和电源管理 |

Shell 支持单双引号、转义、变量展开、末级文件名通配、管道、输入输出重定向、命令序列、条件执行和用户程序后台运行。编辑文件用 `edit 文件名`，输入 `h` 查看用法。用 `su student` 进入受限实验会话，用 `exit` 返回原控制台。该功能用于本地权限实验，没有密码认证。请只执行可信脚本和 ELF。

## 覆盖边界

当前版本适合内核机制实验。系统调用使用本项目 ABI，普通 Linux 可执行文件、软件包和 Bash 脚本不能直接照搬。Shell 及多数工具在内核控制台中运行。Shell 管道逐段缓冲，有独立的用户态管道系统调用。部分参数和语法只支持常用子集。

尚未覆盖 SMP、多架构启动、动态链接、写时复制、交换分区、动态挂载第三方文件系统、通用硬件驱动、图形桌面、IPv6、TLS 和完整 POSIX 兼容。已实现的机制、测试入口和限制见[功能对照表](docs/kernel.md)。

## 自动验证

在 RustOS 目录运行。测试会使用独立的临时盘，不改动默认数据盘。完整网络用例只需要访问宿主机回环服务和 QEMU 网关。若环境不允许监听本地端口，可使用 `python3 tests/network.py --gateway-only`。

```sh
rustup component add rustfmt clippy
cargo fmt --all -- --check
cargo clippy --release --locked -- -D warnings
cargo build --release --locked
rustc --edition 2021 --test src/fs/host.rs -o target/fs-tests && target/fs-tests
rustc --edition 2021 --test src/tools/check.rs -o target/cli-tests && target/cli-tests
python3 tests/kernel.py
python3 tests/shell.py
python3 tests/storage.py
python3 tests/network.py
python3 package.py
```

预编译包输出到 `target/RustOS-RV64.zip`。如需调试内核，保留带符号的 `target/riscv64gc-unknown-none-elf/release/rustos`。
