"""Compare independent, offline Rust Lab and product terminals on POSIX.

Supply absolute paths to the built product and the standalone Rust Lab.
Requires pyte. No running Core, credentials, desktop or network required.
"""
from contextlib import contextmanager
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

import pyte

SECTIONS = ("SFGBV", "OCMDNHRA", "DNSIH", "LEOIQHA", "BIURS", "NRPSCT", "RISABMUD")


@contextmanager
def terminal(command, width, height, *, timeout=10):
    master, slave = pty.openpty()
    fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", height, width, 0, 0))
    screen = pyte.Screen(width, height)
    stream = pyte.ByteStream(screen)
    with tempfile.TemporaryDirectory() as home:
        env = dict(HOME=home, PATH=os.defpath, TERM="xterm-256color",
                   COLORTERM="truecolor", LANG="C.UTF-8")
        proc = subprocess.Popen(command, stdin=slave, stdout=slave, stderr=slave, env=env)
        def send(key):
            # Discard queued observations before sending the next input. They
            # still update the emulator, but cannot acknowledge this input.
            drain_deadline = time.monotonic() + timeout
            while key and select.select([master], [], [], 0)[0]:
                if time.monotonic() >= drain_deadline:
                    raise TimeoutError(f"terminal never drained: {command!r}")
                chunk = os.read(master, 65536)
                if not chunk:
                    raise RuntimeError(f"terminal closed: {command!r}")
                stream.feed(chunk)
            if key:
                os.write(master, key.encode())
            # Ratatui writes HideCursor after flushing the cell diff, even for
            # unchanged frames. Track raw bytes because escape sequences can
            # be split across PTY reads. Require fresh completion plus a quiet
            # interval for follow-up draws; a pre-existing SIM is never enough.
            deadline = time.monotonic() + timeout
            tail = b""
            completed_draws = 0
            quiet = deadline
            while True:
                remaining = deadline - time.monotonic()
                if remaining <= 0:
                    raise TimeoutError(
                        f"terminal repaint timeout: {command!r}, key={key!r}, "
                        f"completed_draws={completed_draws}")
                if proc.poll() is not None:
                    raise RuntimeError(f"terminal exited: {command!r}, key={key!r}")
                if select.select([master], [], [], min(0.05, remaining))[0]:
                    chunk = os.read(master, 65536)
                    if not chunk:
                        raise RuntimeError(f"terminal closed: {command!r}, key={key!r}")
                    combined = tail[-5:] + chunk
                    completed_draws += combined.count(b"\x1b[?25l")
                    tail = combined[-6:]
                    stream.feed(chunk)
                    quiet = time.monotonic() + 0.12
                elif (time.monotonic() >= quiet and tail.endswith(b"\x1b[?25l")
                      and "SIM" in screen.display[0]):
                    break
            assert proc.poll() is None and "SIM" in screen.display[0], (command, key)
            return [[(c.data, c.fg if c.data != " " else "", c.bg, c.bold, c.underscore)
                     for x in range(width) for c in [screen.buffer[y][x]]]
                    for y in range(height)]
        try:
            send("")
            yield send
        finally:
            if proc.poll() is None:
                os.write(master, b"q")
                try:
                    proc.wait(timeout=2)
                except subprocess.TimeoutExpired:
                    proc.kill()
                    proc.wait()
            os.close(master)
            os.close(slave)


def compare(label, lab, product, styles):
    diffs = [(x, y, a, b) for y, (left, right) in enumerate(zip(lab, product))
             for x, (a, b) in enumerate(zip(left, right)) if (a != b if styles else a[0] != b[0])]
    if diffs:
        print(label, len(diffs), "differences, first", diffs[0], flush=True)
    return len(diffs)


def run():
    product, lab = (str(Path(p).resolve(strict=True)) for p in sys.argv[1:3])
    differences = 0
    for width, height in [(80, 24), (128, 39), (240, 54)]:
        for tab, keys in enumerate(SECTIONS, 1):
            with terminal([lab, "--still"], width, height) as reference, \
                    terminal([product, "--demo", "--still"], width, height) as actual:
                # Keep both simulation clocks on the initial tick.
                a, b = reference(str(tab)), actual(str(tab))
                differences += compare((width, tab), a, b, True)
                if width == 128:
                    reference(" ")
                    actual(" ")
                    for key in keys:
                        a, b = reference(key), actual(key)
                        differences += compare((tab, key), a[3:-2], b[3:-2], True)
        print(f"Checked {width}x{height}", flush=True)
    if differences:
        raise SystemExit(f"{differences} terminal cell differences")
    print("PASS 21 complete primary frames with styles and 44 secondary bodies with styles")


if __name__ == "__main__":
    run()
