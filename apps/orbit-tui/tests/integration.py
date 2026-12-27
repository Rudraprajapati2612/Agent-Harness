"""Offline symlink, credentials, paste, clipboard and actual TUI-to-harness test."""
import fcntl
import json
import os
from pathlib import Path
import pty
import select
import struct
import subprocess
import tempfile
import termios
import time

app = Path(__file__).resolve().parents[1]
src = app.parent / "anthropic/src"


def launch(args):
    master, slave = pty.openpty()
    fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", 40, 120, 0, 0))
    before = termios.tcgetattr(slave)
    proc = subprocess.Popen([binary, *args], cwd=workspace, env=env,
                            stdin=slave, stdout=slave, stderr=slave)
    captured = bytearray()

    def wait(needle):
        deadline = time.monotonic() + 6
        while needle not in captured:
            if time.monotonic() > deadline:
                raise RuntimeError(f"Timed out waiting for {needle!r}")
            if select.select([master], [], [], 0.1)[0]:
                captured.extend(os.read(master, 65536))
        assert b"\x1b[?1000h" not in captured
        assert key not in captured
        captured.clear()

    def finish():
        assert proc.wait(timeout=5) == 0
        assert termios.tcgetattr(slave) == before
        os.close(master)
        os.close(slave)

    return lambda value: os.write(master, value), wait, finish


def cli(*args, cwd=None, **settings):
    data = subprocess.check_output([binary, *args], cwd=cwd or workspace, env=env | settings)
    assert key not in data
    return data


def copy(which, expected):
    send(which + b"\r")
    wait(b"Copied")
    assert expected in clipboard.read_bytes()


with tempfile.TemporaryDirectory(prefix="orbit-integration-") as temp:
    root = Path(temp)
    binary = root / "orbit"
    binary.symlink_to(app / "target/release/orbit")
    clipboard = root / "clipboard"
    helper = root / "wl-copy"
    helper.write_text('#!/bin/sh\ncat > "$HOME/clipboard"\n')
    helper.chmod(0o700)
    reader = root / "wl-paste"
    reader.write_text('#!/bin/sh\nprintf "9876543210"\n')
    reader.chmod(0o700)
    env = dict(HOME=temp, PATH=temp + ":" + os.environ["PATH"],
               XDG_CONFIG_HOME=str(root / "config"), WAYLAND_DISPLAY="stub",
               TERM="xterm-256color", NO_COLOR="1", LANG="C.UTF-8", AGENT_WEB="0")
    key = b"offline-fixture"
    for name, manifest in [("non-git", None), ("rust", "Cargo.toml"), ("ts", "package.json")]:
        workspace = root / name
        workspace.mkdir()
        if manifest:
            (workspace / manifest).write_text("{}" if name == "ts" else '[package]\nname="fixture"\n')
        (workspace / ".env").write_text("AICREDITS_API_KEY=workspace-bait\nORBIT_TOOLS=1\n")
        (workspace / "bunfig.toml").write_text('preload = ["./untrusted.ts"]\n')
        (workspace / "untrusted.ts").write_text('throw Error("workspace preload")')
        report = cli("doctor")
        assert str(workspace).encode() in report and b"connected" in report
        assert b"missing" in report and b"run_command" not in report
        assert b"Web fetch  Disabled" in report and b"Registered web tools  none" in report
    assert str(app.parents[1]).encode() in cli("doctor", cwd=app.parents[1])
    subprocess.run(["git","init","-q","-b","orbit-check"],cwd=workspace,check=True)
    (workspace / "input.txt").write_text("fixture value")
    fixture = root / "fixture.ts"
    fixture.write_text("await import(" + json.dumps(str(src / "orbit/stream.fixture.ts")) +
                       "); await import(" + json.dumps(str(src / "orbit.ts")) + ");")
    env["ORBIT_HARNESS"] = str(fixture)
    send, wait, finish = launch(["--no-animations", "--no-mouse"])
    wait(b"orbit-check")
    send(b"\x1b[200~tell me about this project\r\n  second line\x1b[201~")
    wait(b"second")
    send(b"\r")
    wait(b"AICREDITS_API_KEY")
    copy(b"/copy error", b"orbit auth login")
    write, expect, done = launch(["auth", "login"])
    expect(b"hidden")
    write(key + b"\r")
    expect(b"Saved")
    done()
    config = root / "config/orbit/.env"
    assert config.stat().st_mode & 0o777 == 0o600
    assert b"user configuration" in cli("auth", "status")
    assert b"exported environment" in cli("auth", "status", AICREDITS_API_KEY="override")
    send(b"\x1b[2;2~")
    wait(b"9876543210")
    send(b"\x15retry\r")
    wait(b"Visible")
    time.sleep(0.25)
    copy(b"/copy", b"Visible answer")
    send(b"\x04")
    wait(b"\x1b[?1049l")
    finish()
    # Resume data is visible in this workspace and absent from a sibling.
    for workspace, expected in [(root/"ts",b"retry"),(root/"rust",b"previous")]:
        send,wait,finish=launch(["--no-animations", "--no-mouse"])
        wait(b"claude-haiku")
        send(b"\x12")
        wait(expected)
        send(b"\x04")
        wait(b"\x1b[?1049l")
        finish()
    cli("auth", "logout")
    assert key not in config.read_bytes() and b"missing" in cli("auth", "status")
    del env["WAYLAND_DISPLAY"]
    send,wait,finish=launch(["--no-animations", "--no-mouse"])
    wait(b"today?")
    send(b"test\r")
    wait(b"AICREDITS_API_KEY")
    send(b"/copy error\r")
    wait(b"unavailable")
    send(b"\x04")
    wait(b"\x1b[?1049l")
    finish()
    print("Symlink, auth, native selection mode, clipboard and harness round trip passed")
