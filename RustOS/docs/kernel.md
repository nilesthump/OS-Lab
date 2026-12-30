# 内核能力与验收

## 功能调研

以 [Linux 内核子系统索引](https://docs.kernel.org/subsystem-apis.html) 划分功能，结合 [用户空间接口](https://docs.kernel.org/userspace-api/index.html) 和 [系统调用清单](https://man7.org/linux/man-pages/man2/syscalls.2.html) 区分内核机制与应用程序。[GNU Coreutils](https://www.gnu.org/software/coreutils/manual/coreutils.html) 和 [Shell 命令语言](https://pubs.opengroup.org/onlinepubs/9799919799/utilities/V3_chap02.html) 用于选择终端操作。这里使用自定义系统调用 ABI，没有经过 POSIX 一致性认证。

实现基于 [Rust 裸机目标说明](https://doc.rust-lang.org/rustc/platform-support/riscv64-unknown-none-elf.html)、[RISC-V 监督者规范](https://docs.riscv.org/reference/isa/priv/supervisor.html) 和 [QEMU virt 板级说明](https://www.qemu.org/docs/master/system/riscv/virt.html)。内核自行实现了启动后的调度、内存、系统调用、虚拟文件系统和命令解释器。OpenSBI 提供机器态固件，virtio-drivers 操作设备队列，smoltcp 提供网络协议栈，linked_list_allocator 管理内核堆。版本由 Cargo.lock 固定。

| 功能 | 实现机制 | 验收方式与边界 |
| --- | --- | --- |
| 启动、异常与电源 | [入口汇编](../src/entry.S)、[平台层](../src/arch.rs)，SBI 定时器和复位，RTC、UART | `uname -a`、`date`、`reboot`。固定 RV64 virt 板，由设备树枚举 1 到 4 个 hart |
| 进程和线程 | [就绪队列](../src/process.rs)，[多核并行](../src/smp.rs)、定时器抢占、寄存器保存、fork、exec、共享地址空间的线程、等待和孤儿重新托管 | `busy &` 后多次 `ps`，观察 IRQ 递增。上限 64 个用户任务，退出记录需 wait 回收 |
| 同步、IPC 与信号 | 共享管道端点、私有 futex 等待与唤醒、STOP/CONT/INT/KILL/TERM/TSTP | `forktest` 验证子进程退出码、管道数据、线程共享写和唤醒。用户管道缓冲 64 KiB，暂时不可读写时挂起，读完且写端关闭时返回 EOF |
| 地址空间 | [Sv39 页表](../src/memory.rs)，4 KiB 页帧位图，内核和用户分权，W^X，匿名映射、brk 按需分配、栈保护 | `vmtest`、`vmstat`、`fault`。每地址空间至多 1024 个已映射用户页。fork 采用写时复制，匿名页可换出到独立的 VirtIO 交换盘 |
| 可执行文件 | [用户程序](../user/main.rs) 由 [构建脚本](../build.rs) 单独链接，加载静态 ELF64 及[动态 PIE](dynamic.md) | `cp /bin/hello /tmp/app && /tmp/app` 从磁盘副本执行。拒绝不支持的重定位、越界和可写可执行段 |
| 文件与存储 | [RustFS](filesystem.md)，inode 目录树、硬链接、符号链接、CRC 和双槽快照、设备节点及伪文件 | `mount` 查看挂载状态，`sync` 回读验证。仅单盘，没有 ext4 或可插拔挂载 |
| 设备与 I/O | [VirtIO MMIO](../src/devices.rs)，块设备、网卡、键盘和控制台使用 VirtIO 队列，串口和设备队列轮询 | `lsdev`、`lsblk`、`ip addr`。时钟中断可抢占用户态，内核调用同步执行 |
| 网络 | [以太网与回环](network.md)，ARP、IPv4、IPv6、NDP、ICMPv4/v6、UDP、TCP、DHCP、DNS 和明文 HTTP | `nettest`、`dhclient eth0`、`ping -c 1 10.0.2.2`。本地 HTTP 和 UDP 集成测试无需公网 |
| 访问控制 | [用户身份](../src/identity.rs)，UID/GID、mode 位、sticky、umask、进程所有者检查 | `su student` 后尝试读取 root 私有文件。两个固定实验身份，控制台由可信操作者使用 |
| 可观测性 | [实时伪文件](../src/system.rs) 与任务统计 | `cat /proc/meminfo`、`cat /proc/stat`、`top`。CPU 时间按用户态运行区间统计，top 为单次快照 |
| CLI 和数据工具 | [Shell](../src/shell/)、[文本与归档](tools.md)，命令历史、重定向、变量、[循环和分支](script.md)、编辑器 | `commands` 列出入口。只支持用户 ELF 后台运行。文本管道按顺序传递内存缓冲，不支持任意二进制流或完整 Bash 语法 |

## 执行路径

1. OpenSBI 把控制权交给 `0x80200000`。入口建立栈、清零 BSS 并设置异常向量。内核打开 Sv39，初始化 VirtIO、网络、文件系统与串口。
2. Shell 内建命令直接调用相应内核模块。用户程序由调度器解析 ELF 文件，分配页表和用户栈，初始化 PC、SP 及入口参数后进入队列。
3. 每次进入 U 态前，内核设置时钟比较值。汇编切换 satp、刷新 TLB、载入用户寄存器，通过 sret 交给用户。系统调用、异常和定时器都会通过 stvec 返回。
4. 发生陷入时使用 sscratch 找到可信上下文，保存通用寄存器、浮点寄存器、FCSR 和 PC。内核切回自己的页表和栈。只有 ecall 会前移 PC。缺页分配后重试原指令，违规访问则终止当前任务。
5. 就绪任务依次轮转。普通时间片为 5 ms，nice 取值 −20 到 19，对应 9 到 2 ms。睡眠、等待、暂停的任务不会获得时间片。没有就绪任务时使用 WFI 等待定时器。内核执行长时间文件和网络操作时，用户任务也会等待。

## 多核与内存

[设备树解析](../src/platform.rs)读取 CPU 编号、时钟频率和 VirtIO MMIO 地址。启动核通过 [SBI HSM](https://docs.riscv.org/reference/sbi/ext-hsm.html) 启动其余 hart。每个工作核有独立的栈、定时器和任务槽。启动核先把就绪任务分配给工作核，再在本核执行一个任务。每轮按 PID 去重。工作核陷入后将寄存器和异常原因交回，所有核心都已切回内核页表后，启动核才处理系统调用、回收内存或变更页表。这个同步点省去了并发更改页表时的跨核 TLB 失效协议，代价是较短任务需要等到本轮最慢的任务陷入。进入用户态前各核执行 `sfence.vma` 和 `fence.i`。

`fork` 为子进程建立独立的页表，按引用计数共享页帧和已经换出的页。可写页在父子双方的页表中临时只读。用户态写故障与内核向用户缓冲区复制数据都经同一个解析函数。只有仍被其他进程持有的页需要实际复制，最后一个持有者可直接恢复写权限。共享地址空间的线程看到同一份修改。查看 `vmstat` 的 `fork_shared`、`cow_faults` 和 `cow_copies` 即可区分共享、处理写保护和实际复制次数。

[交换区](../src/swap.rs)使用专用块设备。启动器创建空白临时镜像，内核同时检查序列号、容量和标记，保留第 0 页，其余 4095 页保存换出数据。每个地址空间以 256 个匿名驻留页为目标，超过时按循环地址顺序选择匿名页。写盘成功后才清除原页表项，访问时由缺页处理程序重新装入。交换盘已满且还有空闲页帧时允许超过该目标。程序映像、初始栈与内核内存常驻。这里没有全局内存回收守护进程。存在换出页时 `swapoff /dev/vdb` 会拒绝操作，释放后可停用和重新启用。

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
| 0x84c00000–0x84d00000 | 每个 hart 预留 256 KiB 辅助启动栈 |
| 0x85000000–0x87e00000 | 46 MiB 页帧池，按位分配，包含页表 |

## 用户态 ABI

程序入口 a0 指向 UTF-8 命令行，a1 给出字节数。系统调用使用 ecall，a7 是编号，a0 到 a5 顺序传参。成功结果经 a0 返回，失败返回 −1。长度均按字节计，用户缓冲区经页表逐页检查，普通单次 I/O 上限 65536 字节。下表中 `ptr`、`buf` 和 `addr` 都是用户虚拟地址。

| 编号 | 接口 | 语义 |
| --- | --- | --- |
| 17、49、50 | getcwd、chdir、fchdir | 当前工作目录。相对路径使用调用者的目录或指定目录描述符 |
| 23、24、25 | dup、dup3、fcntl | 复制描述符共享游标，fcntl 支持 F_GETFD 与 F_SETFD，exec 成功时处理 CLOEXEC |
| 34–38、46、48 | mkdirat、unlinkat、symlinkat、linkat、renameat、ftruncate、faccessat | at 系列用以零结尾的 UTF-8 路径和目录 fd，AT_FDCWD 为 −100 |
| 56、57、62 | openat(dirfd,path,flags,mode)、close、lseek(fd,off,whence) | 与旧的 open(ptr,len,flags) 并存。旧模式 0 只读、1 创建或截断、2 追加。普通文件按 inode 持有，改名或删除后旧描述符仍然有效 |
| 61、67、68 | getdents64、pread、pwrite | 目录遍历与按偏移读写。位置读写不会改变共享游标 |
| 78–83 | readlinkat、newfstatat、fstat、sync、fsync、fdatasync | 128 字节 RV64 stat 布局的常用字段，时间精度为秒。同步会验证整盘 |
| 59 | pipe(ptr) | 写回两个 64 位 fd，依次是读端和写端。fork 共享端点及文件偏移 |
| 63、64 | read(fd,buf,len)、write(fd,buf,len) | 0 为传入字节，1 和 2 为控制台输出，也支持管道和文件 |
| 93、101、124 | exit(code)、sleep(ms)、yield() | 结束、定时睡眠、主动交还时间片 |
| 98 | futex(addr,op,value) | op 0 比较 32 位字并等待，op 1 最多唤醒 value 个共享同地址空间的等待者 |
| 129 | kill(pid,sig) | 限任务所有者或 root，信号 0 探测存活 |
| 113、169 | clock_gettime、millis | 实时时钟精确到秒，单调时钟精确到毫秒 |
| 172–178 | getpid、getppid、getuid、geteuid、getgid、getegid、gettid | 每个任务独占一个编号，实验用户的 UID 和 GID 一致 |
| 214、215、222 | brk(end)、munmap(addr,len)、mmap(len) | brk(0) 查询当前堆顶。mmap 分配零填充可读写页 |
| 220、221、260 | fork()、exec(ptr,len)、wait(pid,status) | 子进程 fork 返回 0。wait 的 pid 0 表示任一子任务，status 可为空 |
| 400 | exchange(host,len,port,buf,send,cap) | 端口低 16 位为端口号，位 16 置位表示 UDP，清零表示 TCP。就地写回响应，最多 cap 字节 |
| 401 | clone(pc,sp,arg) | 新任务共享地址空间，独立寄存器和栈，SP 对齐 16 字节，入口参数在 a0 |
| 402、403 | hart、swap_active | 返回刚执行本次调用的 hart 编号，或查询交换盘是否启用 |

内核保留同一个串口 Shell。PID 1 是控制台和孤儿任务的逻辑父进程。静态测试程序通过同一份多调用 ELF 的不同名字进入，dynhello 使用独立的动态 ELF，`execdemo` 展示保留 PID 并替换进程映像。参照 [用户链接脚本](../user/user.ld) 和 [用户态源码](../user/main.rs) 可以添加新入口。
