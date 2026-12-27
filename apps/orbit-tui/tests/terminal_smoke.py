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
    data = bytearray()

    def wait_for(needle):
        deadline = time.monotonic() + 7
        while needle not in data:
            if time.monotonic() > deadline:
                raise RuntimeError(f"Missing {needle!r}, received {len(data)} bytes")
            if select.select([master], [], [], 0.1)[0]:
                data.extend(os.read(master, 65536))
        del data[:data.index(needle) + len(needle)]

    try:
        if "--scenario" in args:
            wait_for(b"\x1b[?2004h")
            wait_for(b"\x1b[?1000h")
            wait_for(b"Thinking")
            os.write(master, b"\x1b[<64;10;6M")
            wait_for(b"More below")
            # Ratatui can update "New" and "output" in separate writes.
            wait_for(b"output")
            os.write(master, b"\x1b[<65;10;6M")
            os.write(master, b"\x1b[1;5H")
            wait_for(b"USER")
            os.write(master, b"\x1b[17~")
            wait_for(b"\x1b[?1000l")
            os.write(master, b"\x1b[200~paste-one\npaste-two\x1b[201~")
            wait_for(b"paste-two")
            os.write(master, b"\x1b[17~")
            wait_for(b"\x1b[?1000h")
            os.write(master, b"\x1b[1;5F")
            wait_for(b"Checking")
            # Stop every stream and timer. A redraw during streaming can hide
            # a missed wakeup after the last wheel report in a burst.
            os.write(master, b"\x1b")
            wait_for(b"Cancelled")
            time.sleep(0.15)
            os.write(master, b"\x1b[<64;120;6M")
            wait_for(b"More below")
            os.write(master, b"\x1b[<35;120;6M" * 40)
            time.sleep(0.1)
            os.write(master, b"z")
            wait_for(b"z")
            os.write(master, b"\x1b[<65;120;6M")
            # Following restores the uninterrupted divider above the draft.
            wait_for(("─" * 12).encode())
            # Clear the two-line paste and submit a fresh prompt.
            os.write(master, b"\x15\x7f\x15zebra\r")
            wait_for(b"zebra")
            wait_for(b"Thinking")
        elif args:
            wait_for(b"today?")
            os.write(master, b"\r")
            wait_for(b"Permission")
            time.sleep(0.35)
            os.write(master, b"\r")
            wait_for(b"Running")
            os.write(master, b"\x1b")
            wait_for(b"Cancelled")
        else:
            wait_for(b"today?")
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
        wait_for(b"\x1b[?2004l")
        wait_for(b"\x1b[?1000l")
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
    exercise(workspace, ["--demo", "--scenario", "long-conversation"])
    exercise(workspace, [])
    exercise(workspace, ["--demo"], terminate=True)
    print("PTY checks passed")
