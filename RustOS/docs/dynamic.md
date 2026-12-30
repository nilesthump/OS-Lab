# RV64 动态链接实验

在 RustOS 终端运行下列命令。`dynhello` 接受两个 1 至 9 位的无符号十进制整数，缺省时计算 6 × 7。复制程序后可以从新位置运行，依赖仍从系统库目录加载。

```sh
ldd /bin/hello
ldd /bin/dynhello
dynhello
/bin/dynhello 19 137
install /bin/dynhello /tmp/calc
/tmp/calc 8 13
```

第二条命令输出 `liblesson.so => /lib/liblesson.so (0x41000000)`。第四条输出 `dynhello: 19 * 137 = 2603`。`ldd` 使用与执行程序相同的解析和重定位逻辑，检查动态依赖时不会跳转到用户入口。

## 运行流程

1. `build.rs` 调用当前 Rust 工具链的 `rustc` 和 `rust-lld`。`user/dynamic_lib.rs` 链成带 SONAME 的独立共享库，`user/dynamic_main.rs` 链成依赖该库的 PIE。两者都是 RV64 小端 ELF64 `ET_DYN` 文件，使用 RustOS 的用户入口和系统调用约定。
2. `src/dynamic.rs` 从 `PT_LOAD` 构建进程私有映像，补零 BSS。通过 `PT_DYNAMIC` 查找字符串表、符号表、SysV 哈希表和 RELA 重定位表，无需节表。程序从 `0x40000000` 开始，每个对象预留 16 MiB 虚拟地址范围。
3. 内核按广度优先次序解析 `DT_NEEDED`，仅接受 `/lib` 下的单级库名。符号绑定在进入用户态前完成。只有可写段内的合法槽位可被修补，入口必须位于可执行段。映射前将完整覆盖的 GNU RELRO 段设为只读。
4. 用户程序读库的 ABI 版本，调用库里的乘法函数，再经系统调用输出结果并退出。每个进程拥有独立映像，未实现跨进程物理页共享。

| 示例中的重定位 | 用途 |
| --- | --- |
| `R_RISCV_RELATIVE` | 给库内部的函数指针加上加载基址 |
| `R_RISCV_64` | 获取导出数据 `LESSON_ABI` 的地址 |
| `R_RISCV_JUMP_SLOT` | 为 `lesson_mul` 填入实际调用地址 |

## 检查与测试

在宿主机的 RustOS 目录运行以下命令。`--host` 附加检查真实 ELF 的导入和重定位，构造损坏的表、缺失的符号、非法库名和不可写重定位等负例。QEMU 部分使用临时盘，另测复制执行、无入口的库和截断文件。

```sh
cargo build --release --locked
python3 tests/dynamic.py --host
```

安装了 GNU readelf 时也可以直接核对构建产物。

```sh
find target/riscv64gc-unknown-none-elf/release/build -path '*/out/dynhello' -exec readelf -h -d -r -W {} \;
find target/riscv64gc-unknown-none-elf/release/build -path '*/out/liblesson.so' -exec readelf -h -d -r -W {} \;
```

## 实现范围

每个进程最多装载 16 个对象，合计至多 1008 个 4 KiB 映像页。每个对象最多 512 个动态符号和 2048 条重定位。重叠的加载页、可写可执行段以及未实现的动态格式会被拒绝。当前不支持 Linux 用户态解释器、glibc、TLS、延迟绑定、符号版本、构造器及 `dlopen`。

格式参考 [ELF 动态链接规范](https://gabi.xinuos.com/elf/08-dynamic.html) 和 [RISC-V ELF psABI](https://riscv-non-isa.github.io/riscv-elf-psabi-doc/)。
