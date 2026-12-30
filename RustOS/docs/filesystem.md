# RustOS 文件系统

RustOS 在客户机内维护 inode 表。Shell、重定向、文本工具和用户态程序的文件系统调用共用一棵目录树。默认数据盘是启动器在项目目录下创建的 `disk.img`。可以用 `python3 run.py --disk experiment.img` 启动另一份独立分区，也可用 `python3 run.py --ram` 做无盘测试。

## 试用

在一个全新的专用镜像中执行以下命令。

```sh
lsblk
mount
df -h
mkdir -p /tmp/demo/sub
cd /tmp/demo
echo first > notes
ln notes sub/second
ln -s ../notes sub/link
echo second >> sub/second
cat sub/link
stat notes
ls -laR
sync
```

`notes` 与 `sub/second` 是同一 inode 的两个名字，`stat notes` 会显示两个硬链接。通过任一名字写入都会改变同一份数据。`sub/link` 保存相对路径，解析从它所在目录开始。

正常关机并用相同镜像重新启动后执行以下命令。

```sh
cd /tmp/demo
cat notes
rm notes
cat sub/second
readlink sub/link
cat sub/link
```

`sub/second` 仍能读出两行文本。`readlink` 可读出原目标 `../notes`，但最后一次 `cat` 会报告路径不存在。删除最后一个硬链接后，如果仍有程序打开这个文件，文件内容会一直保留到最后一个打开它的描述符关闭。

## 用户态文件描述符

运行 `postest` 可在用户态检查打开、复制描述符、定位、硬链接、重命名、删除、截断、目录遍历和符号链接。测试使用 `/tmp/rustos-posix-lab`，在新的测试盘上运行最方便。

[文件描述实现](../src/fs/handles.rs)在打开时记录挂载实例、inode、访问标志和当前位置。路径只在打开时解析，因此 `rename` 即使替换了另一个打开的文件，已有描述符仍然指向各自原来的 inode。重新打开同一路径会得到独立的偏移量，`dup` 得到的描述符则共享同一位置。

| 行为 | 语义 |
| --- | --- |
| 打开文件 | 逐级检查目录搜索权限，按读、写、读写模式检查目标。创建时应用 `umask`。支持 `O_CREAT`、`O_EXCL`、`O_TRUNC`、`O_APPEND`、`O_DIRECTORY`、`O_NOFOLLOW` |
| 定位和改写 | `lseek` 接受文件开头、当前位置、文件结尾三种基准。越过结尾定位不会立即扩大文件，后续写入会把空隙填零。截断不会移动当前位置 |
| 追加和指定位置读写 | 普通追加写在同一把锁内确定文件末尾并写入。与 POSIX 一致，`pread`、`pwrite` 不移动当前位置，`pwrite` 在追加模式下也采用调用方给出的偏移量 |
| 删除打开的文件 | 最后一个名字消失后，`fstat` 返回零个硬链接。文件正文仅在内存中保留，仍计入 `df` 已用空间。关闭最后一个打开描述或重启后释放，不会写回下一代快照 |
| 遍历目录 | `getdents64` 返回按 8 字节对齐的 RV64 目录项，以 `.`、`..` 开头，随后按文件名排序。位置是下一项的序号，目录在遍历过程中发生变化时需要重新定位到开头以完整列出新内容 |

## 命令范围

可用 `man 命令名` 查看每条命令在 RustOS 中支持的语法。下表只列出文件管理层，读取与内容处理还有 `cat`、`grep`、`tee` 等独立工具。

| 操作 | 例子 |
| --- | --- |
| 定位、返回和列出目录 | `pwd`、`cd /home/student`、`cd -`、`ls -lai`、`dir -R` |
| 递归查找 | `tree -a /tmp`、`find /tmp -type f -name '*.txt'` |
| 创建或删除目录 | `mkdir -p a/b`、`mkdir -p -m 750 work/private`、`rmdir a/b` |
| 创建和修改文件 | `touch README`、`touch -c README`、`write README hello`、`append README '!'`、`truncate -s 12 README` |
| 移动、复制和移除 | `mv a b`、`cp -rn b c`、`mv -n a backup`、`rm -r c`、`unlink README` |
| 链接与元数据 | `ln target other`、`ln -s target shortcut`、`readlink shortcut`、`realpath shortcut`、`stat target`、`file /bin/hello` |
| 权限和属主 | `chmod 640 notes`、`chmod u+x run`、`chown student:student notes`、`chgrp student notes`、`umask 027` |
| 安装可执行文件 | `install -m 755 /bin/hello /tmp/hello` |
| 统计与校验 | `du -sh /tmp`、`df -h`、`lsblk`、`mount`、`sync` |

- `mkdir -m` 指定末级新目录的八进制权限，已存在的目录保持原权限。`touch -c` 跳过缺失路径。`cp -n` 和 `mv -n` 遇到已有文件时保留目标文件。
- `write` 和 `append` 保留输入，不自动补换行。未给文字参数时使用管道输入。`truncate` 增长部分用零字节填充。
- 普通文件和目录记录所有者、组、权限和 RTC 修改时间。`ls -l` 和 `stat` 的时间单位是 Unix 秒。检查目录搜索和写权限，`/tmp` 设置粘滞位，普通用户不能删除其他用户在其中创建的条目。
- `lsblk` 显示设备原始容量，`df` 显示可用于单个快照的逻辑容量，包含持久化元数据。`du` 统计实际文件字节与符号链接长度，同一 inode 只计一次。未带 `-h` 时容量以字节显示。
- `mount` 仅列出启动时的挂载结果。设备和伪文件由内核注册，不能在这些目录中增删条目。`/dev/null` 丢弃写入，`/dev/zero` 每次完整读取提供 4 KiB 的零字节，`/dev/full` 写入时报告空间不足。`/proc` 在读取时产生系统信息。`/bin` 的内置程序以只读、可执行的 ELF 映像提供。内核在启动时注册 `/lib` 下的内置共享库，旧镜像无需转换。
- `tar` 解包先检查完整路径。归档内绝对路径、上级目录跳转、路径中的符号链接以及已有的同名文件均不能覆盖。解包整批提交。已有真实目录保留原属性，新建条目应用当前权限掩码。

## 写入与恢复

[目录模型](../src/fs/mod.rs)以稳定 inode 编号表示文件。更新时暂存目录和元数据副本，未改动的正文通过引用计数共享。一次文件操作内的多个对象一起验证并提交，包含目录环、权限、重名及容量检查。多条 Shell 命令分别提交。

[磁盘格式](../src/fs/disk.rs)为 RustOS 自有的 RustFS。默认 16 MiB 镜像被等分为两个槽，各自包含一个 512 字节提交头和最多 8,388,096 字节的有效数据。每个槽均能独立恢复根目录。

1. 先把完整的新快照写入非活动槽，并请求设备刷写。
2. 再写入含格式标识、代数、有效长度、数据 CRC32 和头部 CRC32 的提交头，并再次请求刷写。
3. 设备返回成功后切换内存中的活动版本。下一次启动优先验证代数较大的槽，头或有效数据校验失败时尝试另一槽。校验还会检查目录引用、文件名、父目录和节点可达性。
4. `sync` 再次请求设备刷写，回读已提交的快照，将其编码结果与活动目录比较。RAM 模式只检查目录结构。

两个头均为空时，系统分批检查整个镜像。只有全零盘才会自动初始化。没有可读快照的陌生非空盘、过大或过小的盘和无盘启动都会提示改用临时 RAM 文件系统。RAM 中的数据在关机后消失。请仅使用 RustOS 专用镜像，关机后整文件复制即可备份。

## 实验边界和测试

- 所有目录和正文常驻内存，每次持久化修改重写一个完整快照，适合小型课程镜像。写入时间与整个快照大小有关。提交记录的可靠性依赖底层设备的写入及刷写语义，在最后一次设备刷写期间断电时应以重启后的有效快照为准。
- 目录树最多 4,096 个节点、8,192 个目录项和 96 层深度。文件名最多 255 字节，路径最多 4,096 字节，单次查找最多展开 32 个符号链接。管理命令限制输出大小，避免终端输出耗尽内核堆。
- 这是 POSIX 接口的一个子集。路径必须是合法 UTF-8，硬链接仅支持普通文件。空隙实际占用空间，没有稀疏文件分配。目录长度按子项数报告。
- 文件系统不实现 ACL、扩展属性、通用多卷挂载或 Linux 磁盘格式。删除文件时不擦除旧快照中的字节，磁盘校验只用于发现数据损坏。

在 `RustOS` 目录运行[宿主测试](../src/fs/host.rs)。测试复用内核文件系统代码，使用内存块设备模拟磁盘、重启、写入故障和数据损坏。

```sh
rustc --edition=2021 --test src/fs/host.rs -o /tmp/oslab-fs
/tmp/oslab-fs
```


先执行 `cargo build --release --locked`，再运行 `python3 tests/posixfs.py`。这组[虚拟机测试](../tests/posixfs.py)使用独立临时镜像，分别以 root 和 student 身份运行用户态测试，并通过两次 QEMU 启动验证重启后的目录、模式和链接关系。
