"""Capture real PTY buffers for Stack parity. Both runs use isolated demo data."""
import atexit
import fcntl
import hashlib
import json
import os
from pathlib import Path
import pty
import select
import struct
import subprocess
import sys
import termios
import time

import pyte
from PIL import Image, ImageDraw, ImageFont

product, reference, output = map(Path, sys.argv[1:4])
assert all(p.is_absolute() for p in (product, reference, output))
assert not output.exists(), "proof directory must be new"
output.mkdir(mode=0o700, parents=True)
def retained():
    print(f"Retained Stack proof: {output}", file=sys.stderr)
atexit.register(retained)
(output / "home").mkdir(mode=0o700)
font = ImageFont.truetype("/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf", 14)
proof = {"scope": "Stack visual fixtures only", "liveCore": False, "qualified": False,
         "binaries": {str(p): hashlib.sha256(p.read_bytes()).hexdigest() for p in (product, reference)}, "frames": []}


def capture(binary, mode, width, height):
    master, slave = pty.openpty()
    original = termios.tcgetattr(slave)
    fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", height, width, 0, 0))
    screen = pyte.Screen(width, height)
    stream = pyte.ByteStream(screen)
    env = dict(TERM="xterm-256color", LANG="C.UTF-8", PATH="", HOME=str(output / "home"))
    child = subprocess.Popen([str(binary)] + (["--demo"] if mode == "product" else []),
                             stdin=slave, stdout=slave, stderr=slave, env=env)
    clean = False

    def drain(seconds):
        deadline = time.monotonic() + seconds
        while time.monotonic() < deadline:
            if select.select([master], [], [], .02)[0]:
                try:
                    stream.feed(os.read(master, 65536))
                except OSError:
                    break

    try:
        deadline = time.monotonic() + 5
        while "Inspector" not in "\n".join(screen.display):
            assert child.poll() is None, "UI exited before its Stack frame"
            assert time.monotonic() < deadline, "Stack readiness deadline"
            drain(.05)
        if mode == "product":
            drain(.5)
            deadline = time.monotonic() + 3
            while "Reading logs" in "\n".join(screen.display):
                assert time.monotonic() < deadline, "demo log read deadline"
                drain(.05)
        drain(.1)
        status = "● 10 ok  ▲ 1 slow  ○ 1 off" if width < 94 else "● 10 healthy  ▲ 1 degraded  ○ 1 stopped"
        assert status in screen.display[1] and "Ⅱ Pause · 2s" in screen.display[1], screen.display[1]
        text = "\n".join(screen.display)
        for label in ("Services", "Favourites", "Service groups", "Bulk operations", "› api", "Graph ↗"):
            assert label in text, (mode, width, label)
        name = f"{mode}-{width}x{height}"
        (output / (name + ".txt")).write_text(text)
        image = Image.new("RGB", (width * 9, height * 18), "#091017")
        draw = ImageDraw.Draw(image)
        for y in range(height):
            for x in range(width):
                cell = screen.buffer[y][x]
                def color(value, default):
                    return "#" + value if len(value) == 6 and all(c in "0123456789abcdefABCDEF" for c in value) else default
                draw.rectangle((x * 9, y * 18, (x + 1) * 9, (y + 1) * 18), fill=color(cell.bg, "#091017"))
                draw.text((x * 9, y * 18 - 1), cell.data, font=font, fill=color(cell.fg, "#c2d3e0"))
        image.save(output / (name + ".png"))
        os.write(master, b"q")
        drain(.1)
        child.wait(timeout=3)
        assert child.returncode == 0
        assert termios.tcgetattr(slave) == original, "terminal attributes not restored"
        clean = True
        return {"mode": mode, "width": width, "height": height, "normalExit": True, "terminalRestored": True}
    finally:
        if not clean:
            print(f"Retained Stack proof: {output}", file=sys.stderr)
            if child.poll() is None:
                child.terminate()
                try:
                    child.wait(timeout=2)
                except subprocess.TimeoutExpired:
                    child.kill()
                    child.wait(timeout=2)
        os.close(master)
        os.close(slave)


for width, height in [(80, 24), (100, 30), (120, 36), (128, 39), (240, 54)]:
    for binary, mode in [(reference, "lab"), (product, "product")]:
        proof["frames"].append(capture(binary, mode, width, height))
    frames = [(output / f"{mode}-{width}x{height}.txt").read_text().splitlines() for mode in ("lab", "product")]
    for row in (0, 2, height - 2, height - 1):
        assert frames[0][row] == frames[1][row], (width, row, frames[0][row], frames[1][row])
    images = [Image.open(output / f"{mode}-{width}x{height}.png") for mode in ("lab", "product")]
    combined = Image.new("RGB", (images[0].width, images[0].height * 2 + 44), "#091017")
    painter = ImageDraw.Draw(combined)
    for i, (image, label) in enumerate(zip(images, ("Reference lab · simulation", "Product · isolated DEMO fixture"))):
        top = i * (image.height + 22)
        painter.text((6, top), label, font=font, fill="#c2d3e0")
        combined.paste(image, (0, top + 22))
    combined.save(output / f"comparison-{width}.png")
(output / "proof.json").write_text(json.dumps(proof, indent=2) + "\n")
atexit.unregister(retained)
print(json.dumps({"ok": True, "frames": len(proof["frames"]), "output": str(output), "qualified": False}))
