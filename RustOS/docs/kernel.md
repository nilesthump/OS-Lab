# 内核能力与验收

## 功能调研

以 [Linux 内核子系统索引](https://docs.kernel.org/subsystem-apis.html) 划分功能，结合 [用户空间接口](https://docs.kernel.org/userspace-api/index.html) 和 [系统调用清单](https://man7.org/linux/man-pages/man2/syscalls.2.html) 区分内核机制与应用程序。[GNU Coreutils](https://www.gnu.org/software/coreutils/manual/coreutils.html) 和 [Shell 命令语言](https://pubs.opengroup.org/onlinepubs/9799919799/utilities/V3_chap02.html) 用于选择终端操作。这里使用自定义系统调用 ABI，没有经过 POSIX 一致性认证。

实现基于 [Rust 裸机目标说明](https://doc.rust-lang.org/rustc/platform-support/riscv64-unknown-none-elf.html)、[RISC-V 监督者规范](https://docs.riscv.org/reference/isa/priv/supervisor.html) 和 [QEMU virt 板级说明](https://www.qemu.org/docs/master/system/riscv/virt.html)。内核自行实现了启动后的调度、内存、系统调用、虚拟文件系统和命令解释器。OpenSBI 提供机器态固件，virtio-drivers 操作设备队列，smoltcp 提供网络协议栈，linked_list_allocator 管理内核堆。版本由 Cargo.lock 固定。

| 功能 | 实现机制 | 验收方式与边界 |
| --- | --- | --- |
| 启动、异常与电源 | [入口汇编](../src/entry.S)、[平台层](../src/arch.rs)，SBI 定时器和复位，RTC、UART | `uname -a`、`date`、`reboot`。固定 RV64 virt 板，仅一个 hart |
| 进程和线程 | [就绪队列](../src/process.rs)，定时器抢占、寄存器保存、fork、exec、共享地址空间的线程、等待和孤儿重新托管 | `busy &` 后多次 `ps`，观察 IRQ 递增。上限 64 个用户任务，退出记录需 wait 回收 |
| 同步、IPC 与信号 | 共享管道端点、私有 futex 等待与唤醒、STOP/CONT/INT/KILL/TERM/TSTP | `forktest` 验证子进程退出码、管道数据、线程共享写和唤醒。管道缓冲 64 KiB，满或暂时无数据时返回错误 |
| 地址空间 | [Sv39 页表](../src/memory.rs)，4 KiB 页帧位图，内核和用户分权，W^X，匿名映射、brk 按需分配、栈保护 | `vmtest`、`vmstat`、`fault`。每地址空间至多 1024 个已映射用户页。fork 立即深复制，没有交换区 |
| 可执行文件 | [用户程序](../user/main.rs) 由 [构建脚本](../build.rs) 单独链接，加载静态 ELF64 的 PT_LOAD 段 | `cp /bin/hello /tmp/app && /tmp/app` 从磁盘副本执行。拒绝动态链接、跨界和可写可执行段 |
| 文件与存储 | [RustFS](filesystem.md)，inode 目录树、硬链接、符号链接、CRC 和双槽快照、设备节点及伪文件 | `mount` 查看挂载状态，`sync` 回读验证。仅单盘，没有 ext4 或可插拔挂载 |
| 设备与 I/O | [VirtIO MMIO](../src/devices.rs)，块设备和以太网卡使用 DMA，串口和设备队列轮询 | `lsdev`、`lsblk`、`ip addr`。时钟中断可抢占用户态，内核调用同步执行 |
| 网络 | [以太网与回环](network.md)，ARP、IPv4、ICMP、UDP、TCP、DHCP、DNS 和明文 HTTP | `nettest`、`dhclient eth0`、`ping -c 1 10.0.2.2`。本地 HTTP 和 UDP 集成测试无需公网 |
| 访问控制 | [用户身份](../src/identity.rs)，UID/GID、mode 位、sticky、umask、进程所有者检查 | `su student` 后尝试读取 root 私有文件。两个固定实验身份，控制台由可信操作者使用 |
| 可观测性 | [实时伪文件](../src/system.rs) 与任务统计 | `cat /proc/meminfo`、`cat /proc/stat`、`top`。CPU 时间按用户态运行区间统计，top 为单次快照 |
| CLI 和数据工具 | [Shell](../src/shell/)、[文本与归档](tools.md)，命令历史、重定向、变量、脚本、编辑器 | `commands` 列出入口。只支持用户 ELF 后台运行。文本管道按顺序传递内存缓冲，不支持任意二进制流或完整 Bash 语法 |

## 执行路径

1. OpenSBI 把控制权交给 `0x80200000`。入口建立栈、清零 BSS 并设置异常向量。内核打开 Sv39，初始化 VirtIO、网络、文件系统与串口。
2. Shell 内建命令直接调用相应内核模块。用户程序由调度器解析 ELF 文件，分配页表和用户栈，初始化 PC、SP 及入口参数后进入队列。
3. 每次进入 U 态前，内核设置时钟比较值。汇编切换 satp、刷新 TLB、载入用户寄存器，通过 sret 交给用户。系统调用、异常和定时器都会通过 stvec 返回。
4. 发生陷入时使用 sscratch 找到可信上下文，保存通用寄存器、浮点寄存器、FCSR 和 PC。内核切回自己的页表和栈。只有 ecall 会前移 PC。缺页分配后重试原指令，违规访问则终止当前任务。
5. 就绪任务依次轮转。普通时间片为 5 ms，nice 取值 −20 到 19，对应 9 到 2 ms。睡眠、等待、暂停的任务不会获得时间片。没有就绪任务时使用 WFI 等待定时器。内核执行长时间文件和网络操作时，用户任务也会等待。

## 地址布局

| 虚拟区间（末端不含） | 用途 |
| --- | --- |
| 0x00000000–0x40000000 | 监督态 MMIO 恒等映射，用户不可访问 |
| 0x40000000–0x50000000 | 用户 ELF 段，按段授予执行或写权限 |
| 0x50000000–0x60000000 | 匿名映射，包括用户线程栈 |
| 0x60000000 起 | brk 管理的堆，首次访问触发缺页分配 |
| 0x7fff0000–0x80000000 | 初始用户栈 64 KiB |
| 0x80200000–0x81000000 | 内核代码、常量、数据、保护页和内核栈 |
| 0x81000000–0x84c00000 | 60 MiB 内核堆 |
| 0x85000000–0x87e00000 | 46 MiB 页帧池，按位分配，包含页表 |

## 用户态 ABI

程序入口 a0 指向 UTF-8 命令行，a1 给出字节数。系统调用使用 ecall，a7 是编号，a0 到 a5 顺序传参。成功结果经 a0 返回，失败返回 −1。长度均按字节计，用户缓冲区经页表逐页检查，普通单次 I/O 上限 65536 字节。下表中 `ptr`、`buf` 和 `addr` 都是用户虚拟地址。

| 编号 | 接口 | 语义 |
| --- | --- | --- |
| 56、57、62 | open(ptr,len,flags)、close(fd)、seek(fd,off) | 0 只读、1 创建或截断、2 追加。seek 使用绝对偏移。普通文件描述符按路径重新解析，不保证重命名或删除后继续访问原 inode |
| 59 | pipe(ptr) | 写回两个 64 位 fd，依次是读端和写端。fork 共享端点及文件偏移 |
| 63、64 | read(fd,buf,len)、write(fd,buf,len) | 0 为传入字节，1 和 2 为控制台输出，也支持管道和文件 |
| 93、101、124 | exit(code)、sleep(ms)、yield() | 结束、定时睡眠、主动交还时间片 |
| 98 | futex(addr,op,value) | op 0 比较 32 位字并等待，op 1 最多唤醒 value 个共享同地址空间的等待者 |
| 129 | kill(pid,sig) | 限任务所有者或 root，信号 0 探测存活 |
| 169、172、173、174 | millis()、getpid()、getppid()、getuid() | 单调时钟和身份 |
| 214、215、222 | brk(end)、munmap(addr,len)、mmap(len) | brk(0) 查询当前堆顶。mmap 分配零填充可读写页 |
| 220、221、260 | fork()、exec(ptr,len)、wait(pid,status) | 子进程 fork 返回 0。wait 的 pid 0 表示任一子任务，status 可为空 |
| 400 | exchange(host,len,port,buf,send,cap) | 端口低 16 位为端口号，位 16 置位表示 UDP，清零表示 TCP。就地写回响应，最多 cap 字节 |
| 401 | clone(pc,sp,arg) | 新任务共享地址空间，独立寄存器和栈，SP 对齐 16 字节，入口参数在 a0 |

内核保留同一个串口 Shell。PID 1 是控制台和孤儿任务的逻辑父进程。用户态测试程序通过同一份多调用 ELF 的不同名字进入，`execdemo` 展示保留 PID 并替换进程映像。参照 [用户链接脚本](../user/user.ld) 和 [用户态源码](../user/main.rs) 可以添加新入口。
