#!/usr/bin/env python3
"""Exercise the RV64 guest via its serial console, with no external servers."""
import argparse
import contextlib
import http.server
from pathlib import Path
import queue
import socketserver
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


@contextlib.contextmanager
def server(kind, handler):
    with kind(("127.0.0.1", 0), handler) as service:
        thread = threading.Thread(target=service.serve_forever, daemon=True)
        thread.start()
        try:
            yield service.server_address[1]
        finally:
            service.shutdown()
            thread.join()


@contextlib.contextmanager
def guest(kernel, connected):
    # No stdin script is queued before a prompt. The UART is not a host TTY.
    with tempfile.TemporaryDirectory() as tmp:
        cmd = machine(kernel, Path(tmp) / "test.img", connected)
        with subprocess.Popen(cmd, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                              stderr=subprocess.STDOUT, bufsize=0) as proc:
            events = queue.Queue()

            def read_output():
                while True:
                    data = proc.stdout.read(1024)
                    events.put(data)
                    if not data:
                        break

            threading.Thread(target=read_output, daemon=True).start()

            def check(line="", *markers):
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


def run(kernel, gateway_only):
    with guest(kernel, False) as check:
        check("nettest", "PASS ICMP TCP UDP")
        check("ip addr", "127.0.0.1/8")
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
        check("listen stop tcp 7788", "stopped")
        check("listen stop udp 7788", "stopped")
        check("nc localhost 7788 closed", "refused")
    with guest(kernel, True) as check:
        check("ip addr", "eth0: UP", "10.0.2.15/24")
        check("ip addr del 10.0.2.15/24 dev eth0")
        check("ping 10.0.2.2", "eth0 has no address")
        check("ip addr add 10.0.2.15/24 dev eth0")
        check("ip addr show eth0", "10.0.2.15/24")
        check("ip route add default via 10.0.2.2")
        check("ip link set eth0 down")
        check("ping 10.0.2.2", "eth0 is down")
        check("ping localhost", "1 received")
        check("ip link set eth0 up")
        check("ip route del default")
        check("ping 192.0.2.1", "network unreachable")
        check("ip route add default via 10.0.2.2")
        check("ping -c 2 10.0.2.2", "2 transmitted, 2 received")
        check("arp", "10.0.2.2 dev eth0 lladdr")
        check("dhclient eth0", "DHCP bound 10.0.2.15/24")
        check("route", "default via 10.0.2.2 dev eth0")
        check("dns", "nameserver 10.0.2.3")
        check("ping 10.0.2.15", "1 received")
        check("listen tcp 8888 eth0", "listening")
        check("nc 10.0.2.15 8888 loop", "\nloop\n")
        check("listen stop tcp 8888 eth0", "stopped")
        if not gateway_only:
            with server(http.server.HTTPServer, Http) as port:
                check(f"curl http://10.0.2.2:{port}/rustos", "HTTP guest test passed")
            with server(socketserver.UDPServer, Datagram) as port:
                check(f"nc -u 10.0.2.2 {port} hello", "received UDP: hello")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--kernel", default=BINARY, type=Path)
    parser.add_argument("--gateway-only", action="store_true",
                        help="skip host socket tests where binding a local port is prohibited")
    options = parser.parse_args()
    run(options.kernel, options.gateway_only)
