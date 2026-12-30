# RustOS 文本与归档工具

这 38 个命令入口在内核中运行，直接访问 RustOS 文件系统。命令不会调用宿主机的 shell。输入和输出按 UTF-8 文本在管道中传递，二进制文件可直接交给 `xxd`、`od`、`hexdump`、`cksum`、`base64` 和 `tar` 等处理。

## 快速试用

在 RustOS 提示符下执行。建议在空目录中试验。

```sh
mkdir /tmp/tools
cd /tmp/tools
printf 'cpu 3\nram 4\ncpu 2\n' > sample
awk '{ print $1 }' sample | sort | uniq -c
grep '^cpu' sample | awk '{ sum += $2 } END { print sum }'
sed 's/cpu/core/g' sample | tee normalized
sort -k2 -nr normalized
seq 1 8 | tail -n 3 | paste -sd,
base64 sample | base64 -d
tar -cf demo.tar sample normalized
tar -tvf demo.tar
mkdir restored
tar -xf demo.tar -C restored
cmp sample restored/sample
```

第一条统计管道得到 `cpu` 两次、`ram` 一次。第二条管道得到 `5`。`paste` 返回 `6,7,8`。最后一条 `cmp` 在内容相同时不打印文字。

## 支持范围

短选项放在操作数前，支持组合写法和 `--`。有参数的短选项可以连写，如 `-n3`。多数读取文本的命令省略文件时读取管道输入，`-` 显式引用同一份输入数据。

| 命令 | 已实现的用法 |
| --- | --- |
| `cat`、`nl` | `cat -n` 编号，`-b` 只给非空行编号，`-s` 合并相邻空行，`-E` 标注行尾，`-T` 显示制表符。`nl` 默认给非空行编号 |
| `head`、`tail` | 默认十行，支持 `-n N`、`-N`、`-c N`、`-q`、`-v`。`tail -n +N` 从第 N 行开始。字节截断若拆开 UTF-8 字符会报错 |
| `wc` | `-l` 换行数、`-w` 空白分词数、`-m` 字符数、`-c` 字节数、`-L` 最长行的字符数 |
| `tac`、`rev`、`fold`、`expand` | 逆序输出各行、按字符反转行、`fold -w N` 定宽折行、`expand -t N` 设置制表位。宽度按 Unicode 标量值计数 |
| `cut` | `-f LIST` 配合 `-d SEP`、`-s` 选择字段，`-c LIST` 按字符选择，`-b LIST` 按字节选择。列表从 1 开始，支持 `1,3-5,8-` |
| `column`、`paste` | `column -t [-s SEP]` 对齐列，默认空白分词。`paste [-s] [-d LIST]` 按行合并文件或串联单个文件中的各行 |
| `tr` | 字符替换、`-s` 压缩重复字符、`-d` 删除字符。支持 `a-z` 一类范围以及 ASCII 的 `[:upper:]`、`[:lower:]`、`[:digit:]`、`[:alpha:]`、`[:alnum:]`、`[:space:]` |
| `sort`、`uniq`、`comm` | `sort -nruf` 支持十进制数值、逆序、去重、忽略 ASCII 大小写，可用 `-t SEP -k N` 选择单字段。`uniq -icdu` 忽略 ASCII 大小写、统计、只留重复或唯一行。`comm -123` 比较两个已排序文件，可隐藏对应列 |
| `grep`、`egrep`、`fgrep` | `-E` 扩展模式、`-F` 字面量、`-i` 忽略 ASCII 大小写、`-v` 反选、`-n` 行号、`-c` 计数、`-l` 文件名、`-hH` 文件名前缀、`-w` 单词、`-x` 整行、`-q` 静默、`-m N` 限行、`-e PATTERN` 多模式、`-o` 仅输出单个模式命中的非空片段。`egrep` 与 `fgrep` 分别启用 `-E` 与 `-F` |
| `sed` | `-n` 关闭默认打印，`-E` 扩展模式，`-e` 指定单条脚本。支持行号、`2,4`、`2,$`、`$`、`/pattern/` 地址，命令 `p`、`d`、`q`、`=` 和 `s/pattern/replacement/gi`，替换中 `&` 代表整段匹配 |
| `awk` | 按空白或 `-F SEP` 指定的字面量分隔符划分字段。支持 `$0`、`$1`、`$NF`、`NF`、`NR`、逗号分隔的 `print`、单条件比较、正则筛选、`END {print NR}` 和整数累加模板。示例见上方 |
| `echo`、`printf` | `echo -n` 省略换行，`-e` 开启转义，`-E` 禁用转义。`printf` 支持 `%%`、`%s`、`%b`、`%c`、`%d`、`%i`、`%u`、`%o`、`%x`、`%X`、字段宽度、左对齐和补零 |
| `seq`、`expr`、`yes` | `seq [-s SEP] [FIRST [STEP]] LAST` 生成整数序列。`expr` 支持整数四则和取余、比较、逻辑运算、括号、`length`、`index`、`substr`。操作数与运算符之间留空格，shell 元字符用引号保护。`yes [-n N] [TEXT]` 默认输出十行 |
| `basename`、`dirname`、`tee` | `basename PATH [SUFFIX]` 或 `basename -a [-s SUFFIX] PATH ...`，`dirname PATH ...`，`tee [-a] FILE ...` 同时写文件和传出文本 |
| `cmp`、`diff` | `cmp [-s]` 找到首个不同字节，可静默比较。`diff [-qs]` 返回覆盖修改范围的一个连续差异块，支持仅报告文件是否不同和报告相同文件 |
| `od`、`xxd`、`hexdump` | `od -A o\|d\|x\|n -t o1\|o2\|x1\|x2\|c -N N`，支持 `-x`、`-b`、`-c`。`xxd -p` 纯十六进制，`-r -p` 还原 UTF-8，`-l N` 限长，`-c N` 列宽，`-g N` 分组。`hexdump -C [-n N]` 标准十六进制和可打印字符布局 |
| `base64`、`cksum`、`strings` | `base64 -w N` 编码并换行，`-w0` 连续输出，`-d` 解码为 UTF-8 文本。`cksum` 计算 POSIX CRC 和长度。`strings -n N` 提取可打印的 ASCII 片段，默认最少四字节 |
| `tar` | `-cf` 创建、`-tf` 列目录、`-xf` 解档，`-v` 显示处理项，`-C DIR` 选择输入基目录或已有解档目录。也接受 `tar cf` 等省略短横线的写法 |

## 实现边界

- 单个工具按 256 KiB 限制输入和输出，按 UTF-8 返回结果。大于此限制的文件仍可以由文件系统操作。每个阶段使用内存缓冲。持续跟踪文件增长的 `tail -f` 和无限输出的 `yes` 不在支持范围内。
- 模式支持行首尾锚点、点号、字符组、反向字符组、范围和 `*`。扩展模式增加 `+`、`?` 和 `|`。不支持捕获组、反向引用或计数重复。每个模式最多 1024 字节，匹配工作量受预算限制。`sed` 和 `awk` 仅实现表中列出的语法。
- `tar` 使用未压缩的 [POSIX ustar 格式](https://manpages.debian.org/unstable/libarchive-dev/tar.5.en.html)。归档体积含文件头和填充，最多 256 KiB。普通文件按原始字节写入，目录递归处理，硬链接按各自路径保存。归档中的所有者取执行命令的用户。解档先校验文件头校验和、长度、相对路径及结尾块，再统一提交。拒绝设备、符号链接、越界路径、重复成员和已有文件覆盖。新建项属于当前用户，权限应用 `umask`。不还原原所有者与修改时间。

## 独立测试

在 RustOS 项目目录运行。测试直接编译实际工具模块，使用内存文件系统替身隔离读写。

```sh
rustc --edition=2021 --test src/tools/check.rs -D warnings -o /tmp/rv-tools
/tmp/rv-tools
```
