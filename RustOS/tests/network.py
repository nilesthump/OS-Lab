#!/usr/bin/env python3
"""Exercise the RV64 guest via its serial console, with no external servers."""
import argparse
import contextlib
import http.server
from ipaddress import IPv6Address
import os
from pathlib import Path
import queue
import socket
import socketserver
from struct import pack, unpack
import subprocess
import sys
import tempfile
import threading
import time

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from run import BINARY, machine


class Http(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        if self.path != "/rustos":
            return self.send_error(404)
        self.send_response(200)
        self.end_headers()
        self.wfile.write(b"HTTP guest test passed\n")

    def log_message(self, *_):
        pass


class Datagram(socketserver.BaseRequestHandler):
    def handle(self):
        data, sock = self.request
        sock.sendto(b"received UDP: " + data, self.client_address)


class Http6(http.server.HTTPServer):
    address_family = socket.AF_INET6


class Udp6(socketserver.UDPServer):
    address_family = socket.AF_INET6


@contextlib.contextmanager
def server(kind, handler):
    host = "::1" if kind.address_family == socket.AF_INET6 else "127.0.0.1"
    with kind((host, 0), handler) as service:
        thread = threading.Thread(target=service.serve_forever, daemon=True)
        thread.start()
        try:
            yield service.server_address[1]
        finally:
            service.shutdown()
            thread.join()


@contextlib.contextmanager
def guest(kernel, connected, *, dns_fd=None):
    # No stdin script is queued before a prompt. The UART is not a host TTY.
    with tempfile.TemporaryDirectory() as tmp:
        cmd = machine(kernel, Path(tmp) / "test.img", connected)
        extra = {}
        if dns_fd is not None:
            cmd[cmd.index("-netdev") + 1] = f"socket,id=n0,fd={dns_fd}"
            extra["pass_fds"] = (dns_fd,)
        with subprocess.Popen(cmd, **extra, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                              stderr=subprocess.STDOUT, bufsize=0) as proc:
            events = queue.Queue()

            def read_output():
                while True:
                    data = proc.stdout.read(1024)
                    events.put(data)
                    if not data:
                        break

            threading.Thread(target=read_output, daemon=True).start()

            def check(line="", *markers, absent=()):
                if line:
                    proc.stdin.write((line + "\r").encode())
                end = time.monotonic() + 20
                response = bytearray()
                while b"root@rustos:/# " not in response:
                    remaining = end - time.monotonic()
                    if remaining <= 0:
                        raise AssertionError((line, response[-1024:]))
                    try:
                        chunk = events.get(timeout=remaining)
                    except queue.Empty:
                        raise AssertionError((line, response[-1024:])) from None
                    if not chunk:
                        raise AssertionError(("QEMU exited", line, response[-1024:]))
                    response.extend(chunk)
                output = response.decode(errors="replace").replace("\r", "")
                for marker in markers:
                    if marker not in output:
                        raise AssertionError((line, marker, output))
                for marker in absent:
                    if marker in output:
                        raise AssertionError((line, "unexpected", marker, output))
                print("PASS", line or ("virtio boot" if connected else "offline boot"))

            try:
                check()
                yield check
                proc.stdin.write(b"poweroff\r")
                if proc.wait(timeout=10) != 0:
                    raise AssertionError("poweroff failed")
            finally:
                if proc.poll() is None:
                    proc.kill()


# A private Ethernet segment for DNS tests. No external resolver or privileged
# host port is required. Frames use the QEMU stream backend's 4-byte prefix.
DNS_MAC = bytes.fromhex("02 00 00 00 00 03")
DNS_IP = IPv6Address("fec0::3").packed


def dns_frame(frame):
    if len(frame) < 62 or frame[12:14] != b"\x86\xdd":
        return
    proto, guest, data = frame[20], frame[22:38], frame[54:]
    if proto == 58 and data[0] == 135 and data[8:24] == DNS_IP:
        # ICMPv6 neighbor advertisement with the target's Ethernet address.
        reply = pack("!BBHI16sBB6s", 136, 0, 0, 0x60000000, DNS_IP, 2, 1, DNS_MAC)
        offset = 2
    elif proto == 17 and data[2:4] == pack("!H", 53) and frame[38:54] == DNS_IP:
        query = data[8:]
        if query[12:-4] != b"\x04node\x06rustos\x04test\0":
            return
        kind, = unpack("!H", query[-4:-2])
        value = {1: socket.inet_aton("192.0.2.44"), 28: IPv6Address("2001:db8::44").packed}[kind]
        answer = pack("!HHHIH", 0xc00c, kind, 1, 60, len(value)) + value
        message = query[:2] + pack("!HHHHH", 0x8180, 1, 1, 0, 0) + query[12:] + answer
        reply = pack("!H2sHH", 53, data[:2], 8 + len(message), 0) + message
        offset = 6
    else:
        return

    # Both ICMPv6 and UDP checksums cover the IPv6 pseudo-header.
    pseudo = DNS_IP + guest + pack("!II", len(reply), proto) + reply
    pseudo += b"\0" * (len(pseudo) % 2)
    total = sum(unpack(f"!{len(pseudo) // 2}H", pseudo))
    while total > 0xffff:
        total = (total & 0xffff) + (total >> 16)
    checksum = (~total & 0xffff) or 0xffff
    reply = reply[:offset] + pack("!H", checksum) + reply[offset + 2:]
    ip = pack("!IHBB16s16s", 6 << 28, len(reply), proto, 255, DNS_IP, guest)
    return frame[6:12] + DNS_MAC + b"\x86\xdd" + ip + reply


def dns_peer(peer):
    with peer.makefile("rb") as reader:
        while header := reader.read(4):
            size, = unpack("!I", header)
            answer = dns_frame(reader.read(size))
            if answer:
                peer.sendall(pack("!I", len(answer)) + answer)


def test_dns(kernel):
    peer, backend = socket.socketpair()
    with peer, backend:
        thread = threading.Thread(target=dns_peer, args=(peer,), daemon=True)
        thread.start()
        try:
            with guest(kernel, True, dns_fd=backend.fileno()) as check:
                check("dns fec0::3")
                check("dig node.rustos.test AAAA", "node.rustos.test AAAA 2001:db8::44")
                check("nslookup node.rustos.test", "node.rustos.test A 192.0.2.44")
                check("ip -6 neigh", "fec0::3 dev eth0 lladdr")
        finally:
            backend.close()
            thread.join(timeout=2)


def run(kernel, gateway_only):
    with guest(kernel, False) as check:
        check("nettest", "PASS ICMP TCP UDP")
        check("ip addr", "127.0.0.1/8", "inet6 ::1/128")
        check("ip -4 addr", "127.0.0.1/8", absent=("inet6",))
        check("ip -6 addr", "inet6 ::1/128", absent=("inet ",))
        check("nettest -6", "PASS ICMPv6 TCP UDP")
        check("ping6 -c 2 localhost", "2 transmitted, 2 received")
        check("ping ::1", "32 bytes from ::1")
        check("ping -6 127.0.0.1", "expected IPv6 address")
        check("ping -4 ::1", "expected IPv4 address")
        check("ping -6 ::", "expected unicast IPv6 address")
        check("ping6 fec0::2", "no VirtIO NIC")
        check("dig +short localhost AAAA", "\n::1\n")
        check("nslookup -type=AAAA localhost", "localhost AAAA ::1")
        check("curl -6 http://[::1/rustos", "unclosed IPv6")
        check("curl http://::1/rustos", "enclose IPv6")
        check("ping 10.0.2.2", "no VirtIO NIC")
        check("listen tcp 7788", "listening")
        check("listen udp 7788", "listening")
        check("ss", "lo:7788 LISTEN", "lo:7788 UNCONN")
        check("ss -ltn", "lo:7788 LISTEN")
        check("netstat -uln", "lo:7788 UNCONN")
        check("dig +short localhost", "127.0.0.1")
        check("nc localhost 7788 first", "\nfirst\n")
        check("nc localhost 7788 second", "\nsecond\n")
        check("nc -u localhost 7788 datagram", "\ndatagram\n")
        check("printf guest-stream | ucat tcp://localhost:7788", "\nguest-stream\n")
        check("printf guest-packet | ucat udp://localhost:7788", "\nguest-packet\n")
        check("nc -6 localhost 7788 stream6", "\nstream6\n")
        check("nc -u ::1 7788 packet6", "\npacket6\n")
        check("printf user6 | ucat tcp://[::1]:7788", "\nuser6\n")
        check("printf data6 | ucat udp://[::1]:7788", "\ndata6\n")
        check("listen stop tcp 7788", "stopped")
        check("listen stop udp 7788", "stopped")
        check("nc localhost 7788 closed", "refused")
    with guest(kernel, True) as check:
        check("ip addr", "eth0: UP", "10.0.2.15/24")
        check("ip -6 addr show dev eth0", "inet6 fec0::15/64", absent=("inet ",))
        check("ip -6 route", "fec0::/64 dev eth0", "default via fec0::2", absent=("10.0.2.",))
        check("ping -6 -c 2 fec0::2", "2 transmitted, 2 received")
        check("ip -6 neigh", "fec0::2 dev eth0 lladdr")
        check("ip -6 route del default")
        check("ip -4 route", "default via 10.0.2.2", absent=("fec0::",))
        check("ping6 2001:db8::1", "network unreachable")
        check("ip -6 route add default via 2001:db8::1", "not on the local subnet")
        check("ip -6 route replace default via 10.0.2.2", "family mismatch")
        check("ip -6 route add default via fec0::2")
        check("ip -6 addr replace ::1/128 dev eth0", "invalid interface address")
        check("ip -6 addr replace ff02::1/64 dev eth0", "invalid interface address")
        check("ip -6 addr replace fec0::9/129 dev eth0", "expected IPv6/prefix")
        check("ip addr del fec0::15/64 dev eth0")
        check("ping6 fec0::2", "eth0 has no IPv6 address")
        check("ip -6 addr add fec0::20/64 dev eth0")
        check("ip -6 addr replace fec0::15/64 dev eth0")
        check("ip -6 route add default via fec0::2")
        check("dns fec0::3")
        check("dns", "nameserver fec0::3")
        check("dns 10.0.2.3")
        check("ip addr del 10.0.2.15/24 dev eth0")
        check("ping 10.0.2.2", "eth0 has no address")
        check("ping6 fec0::2", "1 received")
        check("ip addr add 10.0.2.15/24 dev eth0")
        check("ip addr show eth0", "10.0.2.15/24")
        check("ip route add default via 10.0.2.2")
        check("ip link set eth0 down")
        check("ping 10.0.2.2", "eth0 is down")
        check("ping6 fec0::2", "eth0 is down")
        check("ping6 localhost", "1 received")
        check("ping localhost", "1 received")
        check("ip link set eth0 up")
        check("ip route del default")
        check("ping 192.0.2.1", "network unreachable")
        check("ip route add default via 10.0.2.2")
        check("ping -c 2 10.0.2.2", "2 transmitted, 2 received")
        check("arp", "10.0.2.2 dev eth0 lladdr")
        check("dhclient eth0", "DHCP bound 10.0.2.15/24")
        check("route", "default via 10.0.2.2 dev eth0", "default via fec0::2 dev eth0")
        check("ping6 fec0::2", "1 received")
        check("ping fec0::15", "1 received")
        check("dns", "nameserver 10.0.2.3")
        check("ping 10.0.2.15", "1 received")
        check("listen tcp 8888 eth0", "listening")
        check("nc 10.0.2.15 8888 loop", "\nloop\n")
        check("nc -6 fec0::15 8888 loop6", "\nloop6\n")
        check("listen stop tcp 8888 eth0", "stopped")
        if not gateway_only:
            with server(http.server.HTTPServer, Http) as port:
                check(f"curl http://10.0.2.2:{port}/rustos", "HTTP guest test passed")
            with server(socketserver.UDPServer, Datagram) as port:
                check(f"nc -u 10.0.2.2 {port} hello", "received UDP: hello")
            with server(Http6, Http) as port:
                check(f"curl -6 http://[fec0::2]:{port}/rustos", "HTTP guest test passed")
            with server(Udp6, Datagram) as port:
                check(f"nc -6u fec0::2 {port} hello6", "received UDP: hello6")
    if not gateway_only and os.name == "posix":
        test_dns(kernel)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--kernel", default=BINARY, type=Path)
    parser.add_argument("--gateway-only", action="store_true",
                        help="skip host sockets and the isolated DNS peer")
    options = parser.parse_args()
    run(options.kernel, options.gateway_only)
