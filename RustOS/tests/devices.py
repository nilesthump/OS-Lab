#!/usr/bin/env python3
"""Type commands through a VirtIO keyboard and verify their UART and hvc0 output."""
import argparse
from contextlib import ExitStack
import json
import os
from pathlib import Path
import select
import socket
import subprocess
import tempfile
import time

from storage import BINARY, ROOT, machine


def receive(stream, pending, kind):
    """QMP may deliver asynchronous events before the matching reply."""
    deadline = time.monotonic() + 10
    while True:
        while b"\n" not in pending:
            left = deadline - time.monotonic()
            if left <= 0 or not select.select([stream], [], [], left)[0]:
                raise TimeoutError(f"QMP timed out waiting for {kind}")
            chunk = os.read(stream.fileno(), 4096)
            if not chunk:
                raise AssertionError(f"QMP disconnected while waiting for {kind}")
            pending.extend(chunk)
            if len(pending) > 65536:
                raise AssertionError("unexpectedly large QMP packet")
        end = pending.index(b"\n") + 1
        packet = json.loads(pending[:end])
        del pending[:end]
        if "event" in packet:
            continue
        if kind not in packet:
            raise AssertionError(f"unexpected QMP response: {packet}")
        return


def uart_until(proc, marker, deadline):
    data = bytearray()
    while not data.endswith(marker):
        left = deadline - time.monotonic()
        if left <= 0 or not select.select([proc.stdout], [], [], left)[0]:
            raise TimeoutError(f"UART waiting for {marker!r}, got {data[-512:]!r}")
        chunk = proc.stdout.read(4096)
        if not chunk:
            raise AssertionError(f"UART closed before {marker!r}, got {data[-512:]!r}")
        data.extend(chunk)
        if len(data) > 1024 * 1024:
            raise AssertionError(f"unexpected UART output: {data[-512:]!r}")
    return bytes(data)


def exercise(proc, qmp, stream):
    pending = bytearray()

    def execute(name, arguments=None, wait=True):
        request = {"execute": name}
        if arguments:
            request["arguments"] = arguments
        packet = json.dumps(request).encode() + b"\r\n"
        if not select.select([], [qmp], [], 10)[1] or os.write(qmp.fileno(), packet) != len(packet):
            raise AssertionError("QMP command not sent")
        if wait:
            receive(stream, pending, "return")

    def event(code, down):
        return {"type": "key", "data": {"down": down, "key": {"type": "qcode", "data": code}}}

    def command(text, *expected, shutdown=False):
        # Wait for each echoed character instead of racing the input ring.
        deadline = time.monotonic() + 20
        uart = bytearray()
        for char in text:
            code = "spc" if char == " " else char.lower()
            events = [event(code, True), event(code, False)]
            if char.isupper():
                events = [event("shift", True), *events, event("shift", False)]
            execute("input-send-event", {"events": events})
            uart.extend(uart_until(proc, char.encode(), deadline))
        enter = [event("ret", True), event("ret", False)]
        execute("input-send-event", {"events": enter}, wait=not shutdown)
        if shutdown:
            return
        uart.extend(uart_until(proc, ROOT.encode(), deadline))
        output = uart.replace(b"\r", b"")
        if not output.startswith(text.encode() + b"\n") or any(item not in output for item in expected):
            raise AssertionError(f"incorrect keyboard command or result: {output!r}")
        print("PASS keyboard", text)
        return bytes(uart)

    receive(stream, pending, "QMP")
    execute("qmp_capabilities")
    transcript = command("lsdev", b"VirtIO keyboard", b"VirtIO console")
    transcript += command("nproc", b"\n2\n")
    transcript += command("echo Key42", b"\nKey42\n")
    command("poweroff", shutdown=True)
    return transcript


def run(kernel):
    if os.name != "posix" or not hasattr(socket, "AF_UNIX"):
        print("SKIP VirtIO devices test requires POSIX I/O and AF_UNIX for QMP")
        return
    with tempfile.TemporaryDirectory() as tmp, ExitStack() as stack:
        log = Path(tmp) / "console.log"
        endpoint = str(Path(tmp) / "qmp.sock")
        args = machine(kernel, None, False, cpus=2, keyboard=True, console=log)
        try:
            channel = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
        except PermissionError:
            # Some Linux executors prohibit creating any socket. Use local
            # FIFOs there, keeping the QMP protocol and physical events identical.
            print("AF_UNIX denied, using QMP over private named pipes")
            channel = None
            for suffix in [".in", ".out"]:
                os.mkfifo(endpoint + suffix, 0o600)
            writer = stack.enter_context(open(endpoint + ".in", "r+b", buffering=0))
            reader = stack.enter_context(open(endpoint + ".out", "r+b", buffering=0))
            args += ["-qmp", "pipe:" + endpoint.replace(",", ",,")]
        else:
            reader = writer = stack.enter_context(channel)
            args += ["-qmp", "unix:" + endpoint.replace(",", ",,") + ",server=on,wait=off"]
        # The serial backend has no input. Only QMP keyboard events can type.
        with subprocess.Popen(args, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE,
                              stderr=subprocess.STDOUT, bufsize=0) as proc:
            try:
                uart_until(proc, ROOT.encode(), time.monotonic() + 30)
                if channel is not None:
                    channel.settimeout(10)
                    channel.connect(endpoint)
                transcript = exercise(proc, writer, reader)
                tail, _ = proc.communicate(timeout=15)
                if proc.returncode != 0:
                    raise AssertionError(f"QEMU exit {proc.returncode}: {tail[-512:]!r}")
                mirrored = log.read_bytes()
                if ROOT.encode() + transcript not in mirrored:
                    raise AssertionError(f"VirtIO console differs from UART: {mirrored[-512:]!r}")
                print("PASS hvc0 mirrored keyboard input and command output byte for byte")
            finally:
                if proc.poll() is None:
                    proc.kill()
                    proc.wait(timeout=5)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--kernel", type=Path, default=BINARY)
    run(parser.parse_args().kernel)
