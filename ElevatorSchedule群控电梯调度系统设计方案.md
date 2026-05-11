# 群控电梯调度系统设计方案

---

## 一、项目概述

### 1.1 项目名称

群控电梯调度系统（ElevatorSchedule）

### 1.2 技术栈

| 项目 | 说明 |
|------|------|
| 框架 | .NET Framework 4.7.2 / 4.8 |
| 语言 | C# |
| UI | Windows Forms（MDI 多文档界面） |
| 数据结构 | PriorityQueue（OptimizedPriorityQueue 5.1.0） |
| 并发 | System.Threading（Thread、AutoResetEvent、CancellationTokenSource、ConcurrentQueue、ConcurrentDictionary） |

### 1.3 系统规模

- **电梯数量**：5 台（编号 1~5）
- **楼层数**：20 层（1F~20F）
- **窗体数量**：4 个（MainForm、ElevatorInnerForm、ElevatorOuterForm、SettingsForm）

---

## 二、系统架构

### 2.1 分层架构

```
┌─────────────────────────────────────────────────┐
│                    Forms 层                       │
│  MainForm / ElevatorInnerForm / ElevatorOuterForm │
│                  / SettingsForm                   │
├─────────────────────────────────────────────────┤
│                 Controllers 层                    │
│  ElevatorController / FormController             │
│  / SystemController                              │
├─────────────────────────────────────────────────┤
│                  Models 层                        │
│  Elevator / Floor / ExternalRequest / Status      │
└─────────────────────────────────────────────────┘
```

### 2.2 命名空间结构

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

---

## 三、数据模型设计

### 3.1 Status 枚举

```csharp
public enum Status { Idle, Up, Down, UpAndDown }
public enum DoorStatus { Open, Closed }
```

| 值 | 含义 |
|----|------|
| `Idle` | 空闲 / 无请求 |
| `Up` | 上行方向 |
| `Down` | 下行方向 |
| `UpAndDown` | 同一楼层同时存在上、下行请求 |

### 3.2 Floor 类

| 属性 | 类型 | 说明 |
|------|------|------|
| `Id` | int | 楼层号（1~20） |
| `FloorStatus` | Status | 当前楼层方向状态 |

### 3.3 Elevator 类

| 属性 | 类型 | 说明 |
|------|------|------|
| `Id` | int | 电梯编号 |
| `CurrentFloor` | int | 当前所在楼层 |
| `ElevatorStatus` | Status | 当前运行方向 |
| `ElevatorDoorStatus` | DoorStatus | 门状态 |
| `LockObj` | object | 线程同步锁 |
| `IsFatal` | volatile bool | 致命停止标记 |
| `InternalUpStairs` | SortedSet\<int\> | 内部上行请求集合 |
| `InternalDownStairs` | SortedSet\<int\> | 内部下行请求集合 |
| `InternalStatusMap` | Dictionary\<int,Status\> | 内部请求 → 方向映射 |
| `ExternalUpStairs` | HashSet\<int\> | 外部上行请求集合 |
| `ExternalDownStairs` | HashSet\<int\> | 外部下行请求集合 |
| `ExternalStatusMap` | Dictionary\<int,HashSet\<Status\>\> | 外部请求 → 多方向映射 |
| `ExternalRequestIds` | HashSet\<Guid\> | 外部请求ID集合 |
| `UpStairs` | SortedSet\<int\> | 综合上行停靠点 |
| `DownStairs` | SortedSet\<int\> | 综合下行停靠点 |
| `LastStatusSetTime` | DateTime | 上次状态变更时间 |

设计要点：
- `UpStairs` / `DownStairs` 是请求合并视图 = `InternalXxxStairs ∪ ExternalXxxStairs`
- `ExternalStatusMap` 使用 `HashSet<Status>` 支持同一楼层同时存在 Up 和 Down 两个方向的外部请求
- `LockObj` 是电梯级别的锁，保证状态读写的原子性和开门期间电梯不移动

### 3.4 ExternalRequest 类

| 属性 | 类型 | 说明 |
|------|------|------|
| `Id` | Guid | 全局唯一标识 |
| `RequestFloor` | Floor | 请求来源楼层 |

---

## 四、调度算法设计

### 4.1 LOOK 算法

电梯采用 **LOOK（单向扫描 + 折返）** 调度策略，核心逻辑位于 `ElevatorController.RunAsync`：

```
while (未取消):
    1. 锁内决策 nextFloor 和 moveStatus：
       a) 当前楼层有同方向停靠点 → 到达
       b) 同方向前方有停靠点 → 继续同向
       c) 同方向耗尽，前方无停靠点 → 反转方向
       d) 反方向也无前方停靠点但有任意停靠点 → 强制反向并取最近停靠点
       e) 无任何停靠点 → Idle，200ms休眠

    2. 方向反转时触发 TriggerReassignment（重分配部分外部请求）

    3. 若 Idle → Sleep(200ms) → continue

    4. 若 currentFloor == nextFloor（到达层）：
       - 处理内部/外部请求（移除集合、标记完成）
       - 开门 → Sleep(delayTime) → 关门
       - 更新楼层状态

    5. 否则移动一层（每层耗时 delayTime）：
       - 到达时同步骤4处理
```

### 4.2 外部请求调度（Dispatch）

```
Dispatch(request):
    遍历所有电梯（跳过 IsFatal）：
        计算 EstimateCost(楼层, 方向)
        选最小代价电梯
    分配请求到该电梯
```

### 4.3 代价估算（EstimateCost）

| 场景 | 代价 |
|------|------|
| 电梯 Idle | `\|当前层-目标层\| × delayTime + delayTime` |
| 同方向且顺路 | 沿途停靠点数 × delayTime |
| 同方向但需延伸 | `(延伸距离 + 停靠点数) × delayTime` |
| 反方向需折返 | `(到最远点 + 折返距离 + 总停靠数) × delayTime` |

### 4.4 请求重分配（ReleaseUnservedRequests）

当电梯方向反转或需要释放请求时：
- 遍历所有未服务的外部请求
- 计算各电梯代价，若其他电梯代价显著更低则转移
- 移除已不在集合中的请求（已服务完成）

---

## 五、并发模型设计

### 5.1 线程架构

```
┌───────────────────────────────────────┐
│   UI Thread (MainForm)                │
│   ├── 窗体事件处理                     │
│   └── 用户交互响应                     │
├───────────────────────────────────────┤
│   Worker Thread × 5 (每电梯一个)       │
│   ├── RunAsync 循环                    │
│   ├── lock(elevator.LockObj) 状态读写  │
│   └── Thread.Sleep(delayTime) 延时     │
├───────────────────────────────────────┤
│   Task Thread (调度器)                  │
│   └── ProcessElevatorRequestsAsync    │
│       ├── ConcurrentQueue 消费请求     │
│       └── Dispatch 分配请求            │
├───────────────────────────────────────┤
│   Task Thread × N (UI更新)            │
│   ├── ElevatorInnerForm.UpdateWhenChange │
│   └── ElevatorOuterForm.UpdateWhenChange │
│       ├── WaitHandle.WaitAny(ARE, token)│
│       └── LoadFromElevator 刷新UI      │
└───────────────────────────────────────┘
```

### 5.2 同步机制

| 机制 | 用途 |
|------|------|
| `lock(elevator.LockObj)` | 电梯状态读写互斥，开门期间阻止电梯移动 |
| `AutoResetEvent autoResetEventIn` | 通知电梯监控窗体刷新 |
| `AutoResetEvent autoResetEventOut` | 通知楼道监控窗体刷新 |
| `CancellationTokenSource` | 控制电梯线程启停 |
| `ConcurrentQueue<ExternalRequest>` | 线程安全的外部请求入队 |
| `ConcurrentDictionary<Guid,...>` | 线程安全的请求索引 |

### 5.3 致命停止（Fatal）机制

```
buttonFatal_Click:
    1. IsFatal = true              → Dispatch 排除该电梯
    2. CTS.Cancel()                → RunAsync 完成当前操作后退出 while
    3. ReleaseAllExternalRequests  → 全部外部请求释放并重分配

buttonRestart_Click:
    1. IsFatal = false
    2. 新建 CTS
    3. 新建 WorkThread 并 Start
    4. 恢复按钮状态
```

---

## 六、UI 设计

### 6.1 窗体职责

| 窗体 | 职责 |
|------|------|
| **MainForm** | MDI 容器，启动电梯线程，菜单打开子窗体，LayoutMdi 布局 |
| **ElevatorInnerForm** | 电梯内部视角：楼层按钮、开关门按钮、警报/重启按钮、电梯选择器 |
| **ElevatorOuterForm** | 楼道视角：上下行请求按钮、5台电梯位置显示、楼层选择菜单 |
| **SettingsForm** | 延迟时间滑块（1~10秒） |

### 6.2 MDI 布局

MainForm 构造函数中：
```csharp
IsMdiContainer = true;
// 默认创建电梯监控（左）和楼道监控（右）
elevatorInnerForm.Show();
elevatorOuterForm.Show();
LayoutMdi(MdiLayout.TileVertical);
```

### 6.3 ElevatorInnerForm 控制面板

```
┌──────────┬──────────────────────┬──────────┐
│  ?? 开门  │                      │ 20F-1F  │
│  ?? 关门  │   电梯内部图片         │  楼层   │
│  ? 警报   │   (Open/Close)       │  按钮   │
│  ? 重启   │                      │          │
├──────────┴──────────────────────┴──────────┤
│  [1号电梯] [2号电梯] [3号电梯] [4号电梯] [5号] │
└─────────────────────────────────────────────┘
```

### 6.4 电梯内部监控图片切换

- 电梯门开 → `ElevatorInnerOpen.jpg`
- 电梯门关 → `ElevatorInnerClose.jpg`
- 通过 `autoResetEventIn` 信号触发 `LoadFromElevator()` 刷新

### 6.5 楼道监控图片切换

- 某电梯在当前监控楼层且门开 → `ElevatorOuterOpen.jpg`
- 否则 → `ElevatorOuterClose.jpg`
- 通过 `autoResetEventOut` 信号触发刷新

### 6.6 延时设置

SettingsForm 中 TrackBar（1-10）映射到 `delayTime × 1000ms`，嵌入 label 实时显示当前值。

---

## 七、数据流

### 7.1 外部请求生命周期

```
用户点击 [▲上]/[▼下]
    → ElevatorOuterForm.SendRequest()
        → 更新 Floor.FloorStatus
        → incomingQueue.Enqueue(ExternalRequest)
            → ProcessElevatorRequestsAsync 消费
                → Dispatch(request) 选最佳电梯
                    → elevator.AddExternalRequest()
                        → ExternalStatusMap[floor].Add(status)
                        → ExternalXxxStairs.Add(floor)
                        → XxxStairs.Add(floor)
```

### 7.2 外部请求完成生命周期

```
电梯到达楼层 → RunAsync 处理
    → ExternalXxxStairs.Remove(floor)
    → ExternalStatusMap[floor].Remove(servedStatus)
        → 若有剩余 → ElevatorStatus = 剩余方向
        → 若无剩余 → ExternalStatusMap.Remove(floor)
    → 门操作 (Open → Sleep → Close)
    → SystemController.ServiceCompleted()
        → 恢复 Floor.FloorStatus
        → 从 activeRequests 移除
```

### 7.3 内部请求生命周期

```
用户点击楼层按钮
    → buttonFloorX_Click
        → currentElevator.ChangeInternalRequest(floorId)
            → lock 内：
                → 若已存在 → 移除（取消请求）
                → 若不存在 → InternalStatusMap[floor]=newStatus
                           → InternalXxxStairs.Add
                           → XxxStairs.Add
                           → 若取消 → TriggerReassignment
    → 按钮变色（白?橙）
```

---

## 八、关键设计要点

### 8.1 AutoResetEvent 与窗体生命周期

- 每个 `ElevatorInnerForm` / `ElevatorOuterForm` 构造函数中启动 `UpdateWhenChange()` 后台任务
- 任务通过 `WaitHandle.WaitAny(ARE, token)` 同时等待信号和取消
- 窗体关闭时 `CancellationTokenSource.Cancel()` 确保任务优雅退出，避免旧窗体争抢信号

### 8.2 电梯门安全

- 开门期间 `lock(elevator.LockObj)` 全程持有，RunAsync 的 `lock` 被阻塞，电梯不可移动
- 关门按钮可中断开门等待（`closeDoorTokenSource.Cancel()`），在 100ms 轮询内响应

### 8.3 致命停止保持请求完整性

- 不释放内部请求（保留用户意图）
- 无条件释放全部外部请求并重分配给其他电梯
- `Dispatch` 跳过 `IsFatal` 电梯

### 8.4 外部请求方向不覆盖

- `ExternalStatusMap` 使用 `HashSet<Status>` 支持同一楼层多个方向
- 处理一个方向后仅移除该方向，保留剩余方向信息继续设置电梯状态

---

## 九、文件清单

| 路径 | 说明 |
|------|------|
| `Program.cs` | 应用程序入口 |
| `Forms/MainForm.cs` | 主窗体 |
| `Forms/ElevatorInnerForm.cs` | 电梯内部监控 |
| `Forms/ElevatorOuterForm.cs` | 楼道监控 |
| `Forms/SettingsForm.cs` | 设置窗体 |
| `Controllers/ElevatorController.cs` | 电梯运行逻辑 |
| `Controllers/SystemController.cs` | 调度器 |
| `Controllers/FormController.cs` | 窗体引用 |
| `Models/Elevator.cs` | 电梯实体 |
| `Models/Floor.cs` | 楼层实体 |
| `Models/ExternalRequest.cs` | 外部请求 |
| `Models/Status.cs` | 枚举 |
| `Resources/*.jpg` | 电梯门状态图片 |
| `packages.config` | NuGet 依赖 |
| `App.config` | 应用配置 |
