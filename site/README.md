# OS-Lab 实机演示站

[在线演示](https://nilesthump.github.io/OS-Lab/) 默认显示电梯调度。侧栏提供项目切换和视频章节，窄屏下项目菜单收起，章节移动到播放器下方。

| 目录 | 实机录制内容 | 画面 |
| --- | --- | --- |
| [ElevatorSchedule](./ElevatorSchedule/) | 楼层外呼、轿内选层、急停恢复、模拟客流与调度统计 | 1340 × 860，约 35 秒 |
| [TrafficSim](./TrafficSim/) | 十字路口车流编辑、俯视与四向观察、单步和全部通过 | 1380 × 880，约 39 秒 |

两段视频均录制自 Linux 上运行的 Rust + Tauri 桌面窗口，保留实际鼠标操作。MP4 使用 H.264、30 帧/秒，无音轨。播放器倍速会改变视频播放速度，画面中的倍速操作只改变程序内部的仿真时钟。

## 本地预览

在仓库根目录执行以下命令，浏览器打开 http://localhost:8000/ 。

```sh
python3 site/build.py
python3 -m http.server 8000 --directory site/_site
```

## 更新演示

每个项目目录分别存放同名 MP4、原画面封面 `poster.jpg`、侧栏插图 `city.svg` 和章节数据 `project.json`。换片后同步修改分辨率、总时长和章节。章节三项依次为起点秒数、标题和操作说明，可精确到小数秒。

若新增项目，在 [build.py](./build.py) 的 `PROJECTS` 中登记目录名，并在 [page.html](./page.html) 中提供对应名称的 SVG 图标。列表首项也会生成首页。公共样式和播放器在 [shared](./shared/) 下，所有资源随站点发布。

推送到 master 后，[发布工作流](../.github/workflows/pages.yml) 只部署 `site/_site`。源码、构建脚本和仓库其他目录不进入站点。
