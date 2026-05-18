# 基于.NET Framework WinForm和LOOK算法的群控电梯调度系统

## 同济大学操作系统进程管理项目

## 技术栈

|项目|说明|
|-----|-----|
|框架|.NET Framework 4.8|
|语言|C#|
|UI|Windows Forms（MDI多文档界面）|
|并发|System.Threading（Thread、AutoResetEvent、CancellationTokenSource、ConcurrentQueue、ConcurrentDictionary）|

## 系统规模

- **电梯数量**：5 台（编号 1~5）
- **楼层数**：20 层（1F~20F）
- **窗体数量**：4 个（MainForm、ElevatorInnerForm、ElevatorOuterForm、SettingsForm）

## 命名空间结构

```
ElevatorSchedule
├── Program.cs                    入口点
├── Forms/
│   ├── MainForm.cs               主窗体（MDI 容器）
│   ├── ElevatorInnerForm.cs      电梯内部监控
│   ├── ElevatorOuterForm.cs      楼道监控
│   └── SettingsForm.cs           设置窗体
├── Controllers/
│   ├── ElevatorController.cs     电梯运行 & 状态控制
│   ├── SystemController.cs       调度器 & 请求分配
│   └── FormController.cs         窗体引用管理
└── Models/
    ├── Elevator.cs               电梯实体
    ├── Floor.cs                  楼层实体
    ├── ExternalRequest.cs        外部请求实体
    └── Status.cs                 枚举定义
```
## 使用方法

项目编译需要安装.NET，建议使用在VS中创建.NET 窗体应用并依次添加文件的方法，也可以使用dotnet项目构建方法进行操作，具体操作此处不做说明（你都来找圣遗物了总得会点基本功吧）。
