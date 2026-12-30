# RustOS 双栈网络

`lo` 通过内核队列传输 IPv4 和 IPv6 数据包，`eth0` 使用 VirtIO MMIO 网卡。
驱动基于 [virtio-drivers](https://docs.rs/virtio-drivers/0.7.5/virtio_drivers/device/net/)，
协议栈基于 [smoltcp](https://docs.rs/smoltcp/0.12.0/smoltcp/)。
套接字、ICMP、DNS 查询和回显服务均运行在客户机内。

## 接口与路由

`python3 run.py` 默认使用 QEMU 的用户模式网络。下表列出 RustOS 启动时的静态配置。
`python3 run.py --offline` 只启用回环接口。修改配置和启停监听服务需要 root，改动仅在本次启动有效。

| 接口 | IPv4 | IPv6 | 默认网关 |
| --- | --- | --- | --- |
| lo | `127.0.0.1/8` | `::1/128` | 无 |
| eth0 | `10.0.2.15/24` | `fec0::15/64` | `10.0.2.2` 和 `fec0::2` |

使用 `ip addr` 和 `ip route` 查看两个协议族。给 `ip` 传入 `-4` 或 `-6` 可以筛选输出和限定修改对象。
没有地址参数时，`ip route del default` 默认删除 IPv4 网关。IPv6 网关用 `ip -6 route del default` 删除。
各协议族有独立的地址和路由。删除接口地址也会移除该协议族的默认路由。

| 操作 | 命令 |
| --- | --- |
| 查看地址、MTU、流量和错误计数 | `ip addr`、`ip -6 addr show dev eth0`、`ifconfig` |
| 启停网卡 | `ip link set eth0 down`、`ifconfig eth0 up` |
| 更改地址 | `ip addr replace 10.0.2.15/24 dev eth0`、`ip -6 addr replace fec0::15/64 dev eth0` |
| 取消地址后重新添加 | `ip -6 addr del fec0::15/64 dev eth0`、`ip -6 addr add fec0::15/64 dev eth0` |
| 查看直连和默认路由 | `ip -4 route`、`ip -6 route`、`route -n` |
| 设置默认路由 | `ip route add default via 10.0.2.2`、`ip -6 route replace default via fec0::2` |
| 申请 IPv4 DHCP 租约 | `dhclient eth0` |
| 查看 ARP 和 IPv6 邻居发现记录 | `arp -a`、`ip -6 neigh`、`ip neigh` |
| 检查网关是否响应 | `ping -c 2 10.0.2.2`、`ping -6 -c 2 fec0::2`、`ping6 fec0::2` |
| 查看监听端口、连接状态和队列 | `ss`、`ss -ltn`、`netstat -uln` |

`dhclient` 用收到的配置更新 IPv4 地址、IPv4 默认路由和 DNS 服务器，之后自动续租。
首次获取超时会保留静态配置。手动更改 IPv4 地址会停止 DHCP 客户端，调整 IPv6 地址不会影响 IPv4 租约。
`ip neigh` 展示最近观察到的 16 个 ARP 或 NDP 地址及 MAC 和时间。邻居缓存由协议栈维护。

## DNS 和 HTTP

默认 DNS 服务器是 `10.0.2.3`。使用 `dns` 查看，`dns fec0::3` 或 `dns 10.0.2.3` 切换。
服务器地址的协议族与要查询的记录类型相互独立。下列外部域名查询依赖宿主机联网。

| 操作 | 命令 |
| --- | --- |
| 查询首个 A 记录 | `nslookup example.org`、`dig +short example.org` |
| 查询首个 AAAA 记录 | `nslookup -type=AAAA example.org`、`dig +short example.org AAAA` |
| 强制使用 IPv6 解析名称 | `ping -6 localhost`、`nc -6 localhost 7788 hello` |
| 请求 HTTP 文本 | `curl -i http://10.0.2.2:8000/`、`curl -6 http://[fec0::2]:8000/` |

`localhost` 在内核中解析为 `127.0.0.1` 或 `::1`。命令会识别 IPv4、IPv6 字面量。
未指定协议族时，域名默认查询 A 记录。URL 中的 IPv6 地址用方括号包围。
上表的 HTTP 示例需要宿主机在相应的回环地址和端口上启动服务。
[QEMU 用户模式网络](https://www.qemu.org/docs/master/system/devices/net.html) 支持测试虚拟网关，
访问公网的能力取决于宿主机环境，公网 ICMP 可能不可用。

## 回环通信

`nettest` 和 `nettest -6` 分别向 IPv4、IPv6 回环地址发送 ICMP 回显请求，再通过临时 TCP、UDP
套接字收发并逐字节核对含零字节的负载。可以手动在同一端口交替使用两种协议族。

```sh
listen tcp 7788
listen udp 7788
ss
nc localhost 7788 hello
nc -6 ::1 7788 hello6
nc -u localhost 7788 datagram
nc -6u ::1 7788 datagram6
printf user-stream | ucat tcp://[::1]:7788
printf user-packet | ucat udp://[::1]:7788
listen stop tcp 7788
listen stop udp 7788
ss
```

监听服务默认只绑定 `lo`，指定最后一个参数 `eth0` 时绑定虚拟网卡。
每个接口最多 8 个监听端点，每个 TCP 端口同时处理一个连接。QEMU 默认不转发宿主机的入站连接。
`nc` 使用命令参数中的文本或管道输入，默认 TCP，`-u` 选择 UDP。
`ucat` 通过用户态系统调用传输管道数据，检查用户内存后由内核收发。

## 专项验收

在项目目录执行以下命令。

```sh
cargo build --locked --release
python3 tests/network.py
```

脚本先在无网卡环境验证双栈回环、重复连接、用户态收发和端口关闭，再启动带网卡的 QEMU，
验证接口启停、地址增删、两套默认路由、ICMP、ICMPv6、ARP、NDP 和 DHCP。
客户机还会通过 VirtIO 访问宿主机在 `127.0.0.1` 和 `::1` 临时启动的 HTTP、UDP 服务。
在 POSIX 系统上，第三台客户机连接隔离的虚拟以太网，向测试端点发出真正的 IPv6 DNS 请求，
分别验证 A 和 AAAA 应答。所有磁盘均为临时文件，测试无需公网、特权端口或管理员权限。

已有内核可传 `--kernel FILE`。宿主机无法绑定本机端口或未启用 IPv6 回环时，
可用 `--gateway-only` 跳过宿主机 HTTP、UDP 服务和隔离 DNS 测试。

## 实现边界

- [设备层](../src/net/device.rs) 连接 VirtIO 或回环队列，记录收发统计和 ARP、NDP 观测结果。
- [接口层](../src/net.rs) 限制每轮接收帧数，每个接口各支持一个 IPv4 地址和一个 IPv6 地址。每个协议族支持直连路由和一个默认网关。IPv6 使用静态配置，未实现 SLAAC、DHCPv6 和自动地址冲突检测。
- [传输层](../src/net/socket.rs) 使用有超时的同步操作，结束后回收临时套接字。单次 TCP 响应上限 64 KiB。UDP 只读取来自指定端点的一份应答，单个数据报负载上限为 IPv4 1472 字节、IPv6 1452 字节。
- [命令层](../src/net/cli.rs) 实现上述语法子集。`curl` 支持明文 HTTP/1.0 GET 和可选响应头显示，未实现 TLS、重定向跟随、分块解码或二进制下载。CLI 按 UTF-8 显示响应并移除终端控制字符，内核 `net::exchange` 保留原始字节。
