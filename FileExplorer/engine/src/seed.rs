use crate::{storage::Transaction, Id, Kind, Operation, Result};
fn text(tx: &mut Transaction, parent: Id, name: &str, value: &str) -> Result<Id> {
    let id = tx.create(parent, Kind::File, name)?;
    tx.store(id, value.as_bytes().to_owned());
    Ok(id)
}
pub(super) fn initial_files(tx: &mut Transaction) -> Result<()> {
    let course = tx.create(0, Kind::Folder, "课程资料")?;
    let lab = tx.create(0, Kind::Folder, "实验报告")?;
    let personal = tx.create(0, Kind::Folder, "个人笔记")?;
    let notes = text(
        tx,
        0,
        "进程调度笔记.md",
        r#"# 进程调度笔记

操作系统 · 第三章

## 调度策略

调度器从就绪队列中选择下一个占用 CPU 的进程。不同策略对响应时间和吞吐量的影响不同。

| 算法 | 选择依据 | 抢占 |
| --- | --- | --- |
| FCFS | 到达顺序 | 否 |
| SJF | 预计运行时间 | 否 |
| RR | 时间片轮转 | 是 |

## 复习清单

- [x] 画出进程状态转换图
- [x] 比较三种调度算法
- [ ] 计算平均周转时间

> 周转时间 = 完成时间 − 到达时间

## 例题

A 和 B 同时到达，运行时间分别为 5 ms 和 3 ms。若 A 先运行，使用 FCFS 时平均周转时间为 **6.5 ms**。
"#,
    )?;
    text(tx,0,"课程安排.csv","星期,时间,课程,地点\n周一,08:00,操作系统,教学楼 A103\n周二,10:00,计算机网络,教学楼 B201\n周三,13:30,数据库原理,教学楼 A104\n周四,10:00,软件工程,教学楼 B302\n周五,15:30,操作系统实验,机房 301\n")?;
    text(tx,0,"本周计划.txt","本周计划\n\n周一  整理调度算法笔记\n周三  小组讨论文件系统的目录结构\n周五  交实验报告，核对实验数据\n周日  图书馆还书\n")?;
    text(tx,0,"实验参数.json","{\n  \"algorithm\": \"RR\",\n  \"quantum_ms\": 4,\n  \"processes\": [\n    {\"name\": \"A\", \"arrival\": 0, \"burst\": 5},\n    {\"name\": \"B\", \"arrival\": 2, \"burst\": 3}\n  ]\n}\n")?;
    let os = tx.create(course, Kind::Folder, "操作系统")?;
    text(tx,os,"同步与互斥.md","# 同步与互斥\n\n互斥用于保护临界资源，同步用于约束进程执行的先后顺序。\n\n## 思考题\n\n- 如何避免循环等待？\n- 生产者与消费者需要几个信号量？\n")?;
    text(
        tx,
        course,
        "参考书目.txt",
        "《现代操作系统》\n《计算机系统要素》\n",
    )?;
    text(
        tx,
        personal,
        "阅读清单.md",
        "# 阅读清单\n\n- [x] 进程与线程\n- [ ] 内存管理\n- [ ] 文件系统\n",
    )?;
    let report = text(
        tx,
        lab,
        "实验一.md",
        "# 电梯调度\n\n## 实验目标\n\n比较不同派梯策略下乘客的平均等待时间。\n",
    )?;
    tx.compress(vec![os, report], 0, "复习资料.zip")?;
    tx.apply(Operation::Shortcut {
        ids: vec![notes],
        parent: 0,
    })?;
    Ok(())
}
