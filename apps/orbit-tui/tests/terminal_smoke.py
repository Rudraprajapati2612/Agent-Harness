"""Linux PTY smoke test. Uses a temporary project and never makes a model request."""
import fcntl
import os
from pathlib import Path
import pty
import select
import signal
import struct
import subprocess
import tempfile
import termios
import time

binary = Path(__file__).resolve().parents[1] / "target/release/orbit"


def exercise(root, args, terminate=False):
    master, slave = pty.openpty()
    before = termios.tcgetattr(slave)
    fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", 40, 120, 0, 0))
    proc = subprocess.Popen(
        [binary, "--no-animations", *args],
        cwd=root, stdin=slave, stdout=slave, stderr=slave,
        env=dict(os.environ, ORBIT_HISTORY="0", ORBIT_TOOLS="1",
                 AICREDITS_API_KEY="", TERM="xterm-256color"),
    )
    def wait_for(needle):
        data = bytearray()
        deadline = time.monotonic() + 7
        while needle not in data:
            if time.monotonic() > deadline:
                raise RuntimeError(f"Missing {needle!r}, received {len(data)} bytes")
            if select.select([master], [], [], 0.1)[0]:
                data.extend(os.read(master, 65536))
    try:
        wait_for(b"today?")
        if args:
            os.write(master, b"\r")
            wait_for(b"Permission")
            time.sleep(0.35)
            os.write(master, b"\r")
            wait_for(b"Running")
            os.write(master, b"\x1b")
            wait_for(b"Cancelled")
        else:
            os.write(master, b"!pwd\r")
            wait_for(b"Permission")
            time.sleep(0.35)
            os.write(master, b"\r")
            wait_for(root.encode())
        fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", 24, 80, 0, 0))
        proc.send_signal(signal.SIGWINCH)
        time.sleep(0.15)
        if terminate:
            proc.terminate()
        else:
            os.write(master, b"\x04")
        wait_for(b"\x1b[?1049l")
        assert proc.wait(timeout=4) == 0
        assert termios.tcgetattr(slave) == before
        assert not os.listdir(root)
    finally:
        if proc.poll() is None:
            proc.kill()
            proc.wait()
        os.close(master)
        os.close(slave)


with tempfile.TemporaryDirectory(prefix="orbit-check-") as workspace:
    exercise(workspace, [])
    exercise(workspace, ["--demo"], terminate=True)
    print("PTY checks passed")
