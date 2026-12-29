# 文件资源管理器

[返回 OS-Lab](../) · [观看实机演示](https://nilesthump.github.io/OS-Lab/FileExplorer/)

Rust + Tauri 2 桌面实验。在一个 256 MB 的本地虚拟分区里管理 UTF-8 文本文件、文件夹、ZIP 压缩包和快捷方式。左侧浏览目录和回收站，中间进行选择和文件操作，右侧在预览与原文编辑之间切换。

![资源管理器首页和右侧 Markdown 预览](docs/home.png)

## 运行

在本项目目录中使用稳定版 Rust。Windows 开发环境需要 MSVC 构建工具、Windows SDK 和 WebView2。Linux 使用 GTK 3 和 WebKitGTK 4.1，Ubuntu 依赖见[工作流](../.github/workflows/file-explorer.yml)。界面随程序编译，无需安装 Node.js。

```sh
cargo run --locked -p file-explorer
cargo build --release --locked -p file-explorer
```

Windows 可执行程序位于 `target/release/file-explorer.exe`。使用 GNU 工具链交叉编译时，请将 `WebView2Loader.dll` 放在程序旁边。

## 操作

- 单击文件夹或 ZIP，在右侧查看直接子项和大小。双击进入目录。地址栏用 `/` 表示根目录，输入 `/课程资料/操作系统` 可直接定位。搜索按名称查找当前普通目录及子目录，跳过压缩包内部和回收站。
- 单击文本文件，右侧按后缀渲染 Markdown、CSV、TSV、JSON、安全过滤的 HTML、代码或纯文本。双击文件进入原文编辑。按 Ctrl+S 保存。预览对超长内容和表格限制显示量，编辑器使用完整原文。切换文件或关闭窗口前，未保存的修改会提示保存、放弃或取消。
- 使用复选框、Ctrl 多选、Shift 连选或 Ctrl+A 全选。右键菜单和工具栏支持新建、复制、剪切、粘贴、重命名、创建快捷方式、删除、压缩及解压。快捷方式跟随目标的移动和改名。目标进回收站后暂时失效，恢复目标即可继续使用。
- 同一目录中的完整名称不区分大小写。`笔记.md` 与 `笔记.txt` 可以共存。重名时可确认保留两者，例如 `笔记 (1).md`。文件夹和压缩包采用相同规则。取消确认不会写入任何一个冲突批次中的项目。
- 压缩或解压时，可输入分区内已有普通目录的绝对路径，或点击「浏览」在独立的资源管理器窗口中选择。解压直接保留包内相对层级和空目录。带扩展名的文本文件必须使用[支持的文本类型](engine/src/model.rs)，未指定后缀时默认补上 `.txt`。

### ZIP 是只读目录

压缩包内部允许查看目录清单，选中一个或多个文件、子文件夹后可复制到普通目录。粘贴后生成独立副本，编辑副本不会改变原包。包内禁用文件正文预览、搜索、新建、编辑、删除、重命名、剪切和粘贴。内嵌 ZIP 可先复制出来再进入。压缩包本身在外部目录中可以移动、重命名、复制或回收。

### 空间和回收站

容量为 256 × 1024 × 1024 字节。普通文件按 UTF-8 字节数计，快捷方式按 8 字节目标编号计，ZIP 按实际压缩包字节数计。文件夹大小是子树中各项大小之和，ZIP 内的项目不会重复计费。目录索引和应用自身文件不计入虚拟分区。副本独立计费，即使在修改前共用同一份磁盘内容。

整个分区共用一个回收站。删除时保留原目录和子树，空间仍被占用。恢复时优先返回原目录，原目录也在回收站时，可一并选中恢复，否则恢复到根目录。清空回收站需确认，之后无法通过应用恢复。

## 持久化

应用不使用数据库。每次成功的修改都保存到当前用户的本地应用数据目录。第一次运行会放入少量课程文件，手动清空后不会重新生成。

| 系统 | 默认分区位置 |
| --- | --- |
| Windows | `%LOCALAPPDATA%\com.nilesthump.fileexplorer\volume` |
| Linux | `$XDG_DATA_HOME/com.nilesthump.fileexplorer/volume`，未设置时位于 `~/.local/share` 下 |

关闭程序后，复制整个 `volume` 目录即可备份。还原时应将索引和对象文件一起还原。

- [磁盘存储](engine/src/storage.rs)使用进程锁避免两个进程同时写入。修改先写入新的不可变内容文件，再将临时 JSON 索引改名为 `catalog.json`。索引提交失败时保留之前的内容，成功后清理已无引用的对象。
- [目录模型](engine/src/model.rs)用稳定编号维护父子关系和快捷方式。虚拟路径不会直接作为宿主操作系统路径使用。
- [文件操作](engine/src/operations.rs)在目录副本上检查冲突、循环和总容量，整批提交。包内项目只有只读的临时编号，不能作为修改目标。
- [ZIP 模块](engine/src/archive.rs)使用 Deflate 或 Stored 写入标准 ZIP32，支持本应用生成的格式。解压时校验路径、文件头、大小和 CRC。
- [桌面进程](src-tauri/src/main.rs)共享一个分区并为耗时磁盘操作使用工作线程。选择目录的新窗口与主窗口读取同一份数据。

## 验证

```sh
cargo test --locked -p explorer-engine
cargo test --locked --workspace
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
```

测试包括关闭重开、容量边界、写入失败、同名冲突、循环目录、回收站、快捷方式、ZIP 只读与复制、压缩解压和损坏数据处理。
