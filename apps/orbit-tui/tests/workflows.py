"""Exercise the release client through a PTY with only built-in offline fixtures."""
import fcntl
import os
from pathlib import Path
import pty
import select
import struct
import subprocess
import tempfile
import termios
import time

binary = Path(__file__).resolve().parents[1] / "target/release/orbit"


def check(name, steps):
    with tempfile.TemporaryDirectory(prefix="orbit-ui-") as root:
        master, slave = pty.openpty()
        before = termios.tcgetattr(slave)
        fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", 30, 100, 0, 0))
        child = subprocess.Popen(
            [binary, "--demo", "--no-animations", "--scenario", name],
            cwd=root, stdin=slave, stdout=slave, stderr=slave,
            env=dict(HOME=root, PATH=os.environ["PATH"], TERM="xterm-256color"),
        )
        try:
            for keys, needle in [*steps, (b"\x04", b"\x1b[?1049l")]:
                if keys:
                    os.write(master, keys)
                deadline = time.monotonic() + 5
                data = bytearray()
                while needle not in data:
                    if time.monotonic() > deadline:
                        raise RuntimeError(f"{name}: missing {needle!r} in {data[-400:]!r}")
                    if select.select([master], [], [], 0.1)[0]:
                        data.extend(os.read(master, 65536))
            assert child.wait(timeout=4) == 0
            assert termios.tcgetattr(slave) == before
            assert not os.listdir(root)
        finally:
            if child.poll() is None:
                child.kill()
                child.wait()
            os.close(master)
            os.close(slave)


check("long-prompt", [
    (b"", b"Editing"),
    (b"\x1bOS", b"Alt+S"),
    (b"\x1b[1;5H", b", Col 1"),
    (b"\x1b[200~draft-check\x1b[201~", b"draft-check"),
    (b"\x1b", b"Expand"),
])
check("architecture", [(b"", b"Activity"), (b"/diagram\r", b"connections"), (b"s", b"flowchart")])
check("diagrams", [(b"", b"Architecture"), (b"/diagram\r", b"Choose"), (b"\r", b"Node")])
check("analytics", [(b"", b"Input tokens"), (b"\t", b"Combined"), (b"\t", b"growth")])
print("Offline viewer and editor PTY checks passed")


def check_export():
    # Use a local JSONL adapter in an isolated workspace. Demos disable export.
    with tempfile.TemporaryDirectory(prefix="orbit-export-") as root:
        fixture = Path(root) / "offline.ts"
        fixture.write_text(r"""
import {createInterface} from 'node:readline';
for await (const raw of createInterface({input:process.stdin})) {
  const c=JSON.parse(raw);
  if(c.type==="shutdown") break;
  if(c.type==="initialize") console.log(JSON.stringify({
    v:1,type:"history",messages:[{user:false,text:"```mermaid\nflowchart LR\nA --> B\n```"}]
  }));
}
""")
        master, slave = pty.openpty()
        before = termios.tcgetattr(slave)
        fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", 30, 100, 0, 0))
        child = subprocess.Popen(
            [binary, "--no-animations"], cwd=root, stdin=slave, stdout=slave, stderr=slave,
            env=dict(HOME=root, PATH=os.environ["PATH"], TERM="xterm-256color", ORBIT_HARNESS=str(fixture)),
        )
        try:
            path = Path(root) / "orbit-diagram.mmd"
            for keys, needle in [(b"", b"Architecture"), (b"/diagram export\r", b"Exported"),
                                 (b"/diagram export\r", b"exists")]:
                if keys:
                    os.write(master, keys)
                deadline = time.monotonic() + 5
                data = bytearray()
                while needle not in data:
                    if time.monotonic() > deadline:
                        raise RuntimeError(f"Missing {needle!r} during export")
                    if select.select([master], [], [], 0.1)[0]:
                        data.extend(os.read(master, 65536))
                if not keys:
                    assert not path.exists()
                elif needle == b"Exported":
                    assert path.read_text() == "flowchart LR\nA --> B\n"
                    path.write_text("retain this file")
                else:
                    assert path.read_text() == "retain this file"
            os.write(master, b"\x04")
            assert child.wait(timeout=4) == 0
            assert termios.tcgetattr(slave) == before
        finally:
            if child.poll() is None:
                child.kill()
                child.wait()
            os.close(master)
            os.close(slave)


check_export()
print("Explicit export and overwrite protection passed")
