# Shell 脚本

在 RustOS 串口终端输入整条命令，或用 `edit /tmp/demo.sh` 保存多行文本后执行 `source /tmp/demo.sh`。脚本内容可以直接写成下面的形式。

```sh
# 累加 1 到 5，跳过偶数
sum=0
for n in $(seq 1 5)
do
    if [ $((n % 2)) -eq 0 ]; then
        continue
    fi
    sum=$((sum+n))
done

if [ "$sum" -eq 9 ]; then
    echo "sum=$sum"
elif [ "$sum" -gt 9 ]; then
    echo high
else
    echo low
fi
```

运行结果为 `sum=9`。下一条命令仍可读取 `$sum`。当前的 `sh FILE`、`source FILE`、`. FILE` 和 `sh -c '...'` 都在同一个 Shell 会话中执行。

## 交互示例

每行是一次独立输入，行内用分号分隔语句。

```sh
a=4 b=$((a*3)); echo "$a $b"
result=$(seq 8 | tail -n2 | paste -sd,); echo "last=$result"
for item in "two words" three; do echo "[$item]"; done
n=3; while [ "$n" -gt 0 ]; do echo "$n"; n=$((n-1)); done
n=0; until [ "$n" -eq 5 ]; do n=$((n+1)); if [ "$n" = 3 ]; then break; fi; echo "$n"; done
echo "$(echo "user=$USER") in $PWD"
```

## 语义与边界

- 先解析控制结构，再执行选中的分支。循环每次重新展开条件与主体，`for` 的值列表只展开一次。`break` 和 `continue` 作用于最内层循环，`:` 可作空语句。
- 支持独立的 `NAME=value` 赋值语句，同一行的多个赋值按从左至右生效。变量名由字母、数字和下划线组成，首字符不能是数字。没有实现临时环境前缀 `NAME=value command`。
- 单引号保留美元符号，双引号允许变量、命令与算术展开。`$(...)` 捕获命令返回的标准输出，去掉末尾换行，保留内部换行。替换完成后恢复外层的变量、别名、工作目录和 umask。文件修改和启动的任务仍然保留，直接写串口的诊断信息不进入捕获结果。
- 展开结果中的操作符不会触发二次命令解析。普通命令中一次展开保持为一个参数。仅在 `for ... in` 列表中，以未引用美元符号起始的词会按 ASCII 空白拆分。需要保留空格时写 `"$var"`。
- `$((...))` 支持 64 位有符号十进制整数、变量、括号、正负号、四则运算、余数、移位、按位运算和比较。比较结果为 0 或 1。未设置的裸变量按 0 读取。非法整数、除零、越界移位和四则运算溢出会报错。
- 脚本最大 64 KiB，复合结构最多嵌套 16 层。一次交互输入及其调用的脚本、命令替换共享 8192 步预算。单次 `for` 最多展开 4096 项，单个变量值最多 4096 字节，脚本输出最多 1 MiB。
- 这是 POSIX Shell 的教学子集。暂不支持交互式续行提示、位置参数、函数、`case`、here-document 或复合语句整体重定向。可以用 `sh 文件名 | 命令` 处理整段脚本的输出。

## 回归测试

先在宿主机构建，再执行下列命令。测试通过离线 QEMU 串口运行，使用独立临时磁盘，覆盖分支、嵌套循环、带引号的替换、错误输入和循环预算耗尽后的恢复。

```sh
cargo build --release --locked
python3 tests/script.py
python3 tests/shell.py
```
