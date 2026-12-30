# OS-Lab 实机演示站

[在线演示](https://nilesthump.github.io/OS-Lab/) 默认显示电梯调度。侧栏提供项目切换和视频章节，窄屏下项目菜单收起，章节移动到播放器下方。

[交通仿真](https://nilesthump.github.io/OS-Lab/TrafficSim/) 默认显示复杂环岛。[文件资源管理器](https://nilesthump.github.io/OS-Lab/FileExplorer/) 默认显示常用操作，点击「多窗口协作」可查看两个窗口之间的文件操作。点击标题旁的选项时，视频、下载链接和章节会一起切换。下表中的演示链接可以单独分享。

| 演示 | 实机录制内容 | 画面 |
| --- | --- | --- |
| [电梯调度](https://nilesthump.github.io/OS-Lab/ElevatorSchedule/) | 楼层外呼、轿内选层、急停恢复、模拟客流与调度统计 | 1340 × 860 |
| [交通仿真 · 复杂环岛](https://nilesthump.github.io/OS-Lab/TrafficSim/Roundabout/) | 四向车流、9 个过街区域、29 条信号控制横道、掉头与行人优先 | 1380 × 880 |
| [交通仿真 · 十字路口](https://nilesthump.github.io/OS-Lab/TrafficSim/Crossroads/) | 车流编辑、俯视与四向观察、单步和全部通过 | 1380 × 880 |
| [文件资源管理器 · 常用操作](https://nilesthump.github.io/OS-Lab/FileExplorer/) | 单分区容量、文本预览与编辑、文件归档和回收站恢复 | 1380 × 880 |
| [文件资源管理器 · 多窗口协作](https://nilesthump.github.io/OS-Lab/FileExplorer/MultiWindow/) | 跨窗口拖动单个或多选项目、复制粘贴、回收站与分区用量同步 | 2400 × 880 |
| [RustOS](https://nilesthump.github.io/OS-Lab/RustOS/) | QEMU 多核、写时复制与换页、文件描述符、动态链接、IPv6 | 1380 × 880 |

RustOS 演示来自 QEMU 的串口输入和输出，其余视频录制自 Linux 上运行的 Rust + Tauri 桌面窗口。MP4 使用 H.264，无音轨。播放器倍速会改变视频播放速度，画面中的倍速操作只改变程序内部的仿真时钟。

## 本地预览

在仓库根目录执行以下命令，浏览器打开 http://localhost:8000/ 。

```sh
python3 site/build.py
python3 -m http.server 8000 --directory site/_site
```

## 更新演示

素材分别保存在 [ElevatorSchedule](./ElevatorSchedule/)、[TrafficSim/Roundabout](./TrafficSim/Roundabout/)、[TrafficSim](./TrafficSim/)、[FileExplorer](./FileExplorer/)、[FileExplorer/MultiWindow](./FileExplorer/MultiWindow/) 和 [RustOS](./RustOS/) 目录。十字路口与文件管理器常用操作保留原有视频和封面地址。各目录均包含同名 MP4、原画面封面 `poster.jpg`、侧栏插图 `city.svg` 和章节数据 `project.json`。换片后同步修改分辨率、总时长和章节。章节三项依次为起点秒数、标题和操作说明，可精确到小数秒。

在 [build.py](./build.py) 的 `PROJECTS` 中登记项目及其演示。键为网址中的子目录名，值指定显示名称和相对项目目录的素材子目录。第一个项目同时生成站点首页，各项目的首个演示同时生成项目首页。若首个演示只需使用项目网址，可像「常用操作」一样使用空键，此时按钮复用项目图标。同一项目有多个演示时才会显示切换按钮。

在 [page.html](./page.html) 中为新项目和场景提供同名 SVG 图标。公共样式和播放器在 [shared](./shared/) 下，所有资源随站点发布。

推送到 master 后，[发布工作流](../.github/workflows/pages.yml) 只部署 `site/_site`。源码、构建脚本和仓库其他目录不进入站点。
