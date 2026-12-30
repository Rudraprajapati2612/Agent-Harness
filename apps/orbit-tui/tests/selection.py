"""SGR drag and explicit copy in a PTY. No desktop clipboard by default.

Use --wayland only in a disposable compositor, as this writes its clipboard.
"""
import base64
import fcntl
import os
from pathlib import Path
import pty
import select
import struct
import subprocess
import sys
import tempfile
import termios
import time

binary = Path(__file__).resolve().parents[1] / "target/release/orbit"


def exercise(root, backend):
    master, slave = pty.openpty()
    before = termios.tcgetattr(slave)
    fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", 30, 100, 0, 0))
    env = dict(HOME=root, PATH=os.environ["PATH"], TERM="xterm-256color")
    if backend == "wayland":
        for key in ["WAYLAND_DISPLAY", "XDG_RUNTIME_DIR"]:
            env[key] = os.environ[key]
    if backend == "osc":
        env["ORBIT_OSC52"] = "1"
    if backend == "failure":
        env["WAYLAND_DISPLAY"] = "stub"
        env["PATH"] = root
        helper = Path(root) / "wl-copy"
        helper.write_text("#!/bin/sh\nexit 1\n")
        helper.chmod(0o700)
    proc = subprocess.Popen([binary, "--scenario", "markdown", "--no-animations"],
                            cwd=root, env=env, stdin=slave, stdout=slave, stderr=slave)
    data = bytearray()

    def expect(value):
        deadline = time.monotonic() + 10
        while value not in data:
            if time.monotonic() > deadline:
                raise RuntimeError(f"Missing {value!r} in {data[-300:]!r}")
            if select.select([master], [], [], 0.1)[0]:
                data.extend(os.read(master, 65536))
        del data[:data.index(value) + len(value)]

    try:
        expect(b"\x1b[?1002h")
        expect(b"Completed")
        os.write(master, b"\x1b[1;5H")
        expect(b"Explain")
        # First seven cells of the original user prompt, excluding the gutter.
        os.write(master, b"\x1b[<0;5;4M\x1b[<32;11;4M\x1b[<0;11;4m")
        expect(b"Clear selection")
        assert b"\x1b]52;" not in data
        os.write(master, b"\x03")
        if backend == "wayland":
            expect(b"Copied")
            assert subprocess.check_output(["wl-paste", "-n"], env=env) == b"Explain"
        elif backend == "osc":
            expect(b"\x1b]52;c;" + base64.b64encode(b"Explain") + b"\x07")
        else:
            expect(b"unavailable")
            assert b"Copied" not in data
        os.write(master, b"\x04")
        expect(b"\x1b[?1002l")
        assert proc.wait(timeout=4) == 0
        assert termios.tcgetattr(slave) == before
        print(backend, "selection and cleanup passed")
    finally:
        if proc.poll() is None:
            proc.kill()
            proc.wait()
        os.close(master)
        os.close(slave)


for backend in (["wayland"] if "--wayland" in sys.argv else ["osc", "failure"]):
    with tempfile.TemporaryDirectory() as tmp:
        exercise(tmp, backend)
