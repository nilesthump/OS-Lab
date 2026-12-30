# RustOS 网络管理

默认启动时，`lo` 通过内核队列收发 IPv4 数据包，`eth0` 使用 VirtIO MMIO 网卡。
`python3 run.py --offline` 不添加虚拟网卡，仍可在回环接口上使用 ICMP、UDP 和 TCP。
网卡驱动使用 [virtio-drivers](https://docs.rs/virtio-drivers/0.7.5/virtio_drivers/device/net/)，
协议栈使用 [smoltcp](https://docs.rs/smoltcp/0.12.0/smoltcp/)。
协议处理、套接字、回显服务和命令都运行在客户机内。

## 查看和修改配置

在 RustOS 串口输入以下命令。修改网络配置、启动和停止回显服务需要 root。
默认 `eth0` 的静态地址是 `10.0.2.15/24`，网关是 `10.0.2.2`，DNS 服务器是 `10.0.2.3`。
网络配置仅在本次启动有效。

| 操作 | 命令 |
| --- | --- |
| 查看接口、地址、MTU、流量和错误计数 | `ip addr`、`ip link show eth0`、`ifconfig` |
| 启停网卡 | `ip link set eth0 down`、`ifconfig eth0 up` |
| 更改地址 | `ip addr replace 10.0.2.15/24 dev eth0` 或 `ifconfig eth0 10.0.2.15/24` |
| 取消地址后重新添加 | `ip addr del 10.0.2.15/24 dev eth0`、`ip addr add 10.0.2.15/24 dev eth0` |
| 查看直连和默认路由 | `ip route`、`route -n` |
| 调整默认路由 | `ip route del default`、`ip route add default via 10.0.2.2`、`ip route replace default via 10.0.2.2` |
| 申请 DHCP 租约 | `dhclient eth0` |
| 查看最近观察到的 16 个 ARP 源地址、MAC 和时间 | `arp -a`、`ip neigh` |
| 查看或设置 DNS 服务器 | `dns`、`dns 10.0.2.3` |
| 查询首个 IPv4 A 记录 | `nslookup example.org`、`dig +short example.org` |
| ICMP 回显 | `ping -c 2 10.0.2.2`、`ping localhost` |
| 查看监听端口、连接状态和队列 | `ss`、`ss -ltn`、`netstat -uln` |
| 取回 HTTP 文本 | `curl -i http://10.0.2.2:8000/` |

`dhclient` 会用收到的配置更新接口、默认路由和 DNS，之后自动续租。再次执行会显示当前租约。
首次获取超时会保留原先的静态配置，手动更改接口地址会停止 DHCP 客户端。
`localhost` 在内核中解析到 `127.0.0.1`。外部域名的解析结果取决于宿主机网络。
[QEMU 用户模式网络](https://www.qemu.org/docs/master/system/devices/net.html) 通常允许对虚拟网关发起 ping，
公网 ICMP 可能不可用。测试远端网络前，先检查 `ping 10.0.2.2` 和 `arp`。

## 本地 TCP 和 UDP 回显

`nettest` 在回环接口上发出 ICMP 请求，再用临时监听套接字分别收发 TCP 流与 UDP 数据报，
逐字节核对含零字节的负载，成功后输出 `lo: PASS ICMP TCP UDP`。
也可以手动验证监听服务，观察端口列表随命令变化。

```sh
listen tcp 7788
listen udp 7788
ss
nc localhost 7788 hello
nc -u localhost 7788 hello
listen stop tcp 7788
listen stop udp 7788
ss
```

`listen` 默认只在 `lo` 上提供回显。指定最后一个参数 `eth0` 时会在虚拟网卡上监听。
每个接口最多 8 个监听端点，一个 TCP 端口同时处理一个连接。QEMU 默认不转发宿主机的入站连接。
`nc` 接受命令参数中的文本或管道输入，默认 TCP，`-u` 选择 UDP。
TCP 发送完毕会半关闭写端并等待对方关闭，UDP 只读取来自指定端点的一份响应。
上限为单个 UDP 数据报 1472 字节、单次 TCP 响应 64 KiB。
`curl` 支持 HTTP/1.0 明文 GET 和可选响应头显示，不支持 HTTPS、重定向跟随、分块解码或二进制下载。
CLI 响应按 UTF-8 显示并移除终端控制字符，内核 `net::exchange` 接口保留原始字节。

## 专项验收

在项目目录执行以下两行命令。

```sh
cargo build --locked --release
python3 tests/network.py
```

脚本先在无网卡环境验证回环、重复连接和端口关闭，再启动带网卡的 QEMU 验证接口启停、
默认路由、网关 ICMP、ARP 和 DHCP，最后让客户机通过 VirtIO 访问宿主机临时 HTTP、UDP 服务。
两台测试客户机都使用临时磁盘，宿主机仅监听 `127.0.0.1` 上的动态端口，全程无需公网。
已有内核可传 `--kernel FILE`。无法监听本机端口时可用 `--gateway-only` 跳过最后两项。

## 实现边界

- [设备层](../src/net/device.rs) 连接 VirtIO 或回环队列，记录收发统计和 ARP 观测结果。ARP 解析和邻居缓存由协议栈管理。
- [接口层](../src/net.rs) 在每轮轮询中限制单接口接收帧数，维护 DHCP、直连路由与一个默认网关。仅支持 IPv4，每个接口一个地址。
- [传输层](../src/net/socket.rs) 在限定时间内等待 DNS、ICMP、TCP、UDP 操作完成，之后回收临时套接字。等待期间占用当前内核调用，不支持异步 I/O 多路复用。
- [命令层](../src/net/cli.rs) 实现上表所列语法子集。网络命令没有完整复刻 Linux 的参数集。
