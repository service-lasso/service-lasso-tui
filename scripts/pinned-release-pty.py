#!/usr/bin/env python3
"""Drive the compiled TUI through real Core pinned-release actions."""
import argparse
import codecs
import fcntl
import json
import os
from pathlib import Path
import pty
import select
import signal
import struct
import subprocess
import termios
import time

import pyte

parser = argparse.ArgumentParser()
parser.add_argument('--binary', required=True)
parser.add_argument('--action', choices=('cancel', 'install'), required=True)
parser.add_argument('--current', required=True)
parser.add_argument('--candidate', required=True)
parser.add_argument('--output', type=Path, required=True)
args = parser.parse_args()
os.umask(0o077)
screen = pyte.Screen(120, 32)
stream = pyte.Stream(screen)
decoder = codecs.getincrementaldecoder('utf-8')('replace')
master, slave = pty.openpty()
fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack('HHHH', 32, 120, 0, 0))
env = {**os.environ, 'TERM': 'xterm-256color', 'COLORTERM': 'truecolor'}
env.pop('NO_COLOR', None)
child = subprocess.Popen([args.binary], env=env, stdin=slave, stdout=slave,
                         stderr=slave, start_new_session=True)
os.close(slave)

def collect(seconds=.15):
    deadline = time.monotonic() + seconds
    while time.monotonic() < deadline:
        if select.select([master], [], [], .05)[0]:
            try:
                raw = os.read(master, 65536)
            except OSError:
                return
            if not raw:
                return
            stream.feed(decoder.decode(raw))

def text():
    return '\n'.join(screen.display)

def wait_for(predicate, seconds=60):
    deadline = time.monotonic() + seconds
    while time.monotonic() < deadline:
        collect()
        if predicate():
            return
        if child.poll() is not None:
            raise RuntimeError('TUI exited before the expected release screen')
    raise RuntimeError('Expected release screen did not appear')

def selected(label):
    return any('> ' in line and label in line for line in screen.display) or ('Inspector · ' + label) in text()

def select_row(label, attempts=24):
    for _ in range(attempts):
        if selected(label):
            return
        os.write(master, b'\x1b[B')
        collect()
    raise RuntimeError('Selected release action row was unavailable')

def interrupted(_signal, _frame):
    raise RuntimeError('Terminal test was interrupted')

signal.signal(signal.SIGTERM, interrupted)
signal.signal(signal.SIGINT, interrupted)

try:
    wait_for(lambda: 'Stack › Services' in text() and 'NAME' in text() and '@tui' in text())
    select_row('@tui')
    os.write(master, b'\r')
    wait_for(lambda: '┬─ ● @tui' in text())
    os.write(master, b'a')
    wait_for(lambda: 'Check new releases' in text())
    select_row('Check new releases')
    os.write(master, b'\r')
    wait_for(lambda: 'Install this release for @tui?' in text())
    assert 'Current ' + args.current in text()
    assert 'New ' + args.candidate in text()
    phrase = 'install @tui ' + args.candidate
    assert 'Phrase: ' + phrase in text()
    args.output.mkdir(mode=0o700, parents=True, exist_ok=True)
    (args.output / 'confirmation.txt').write_text(text())
    if args.action == 'cancel':
        os.write(master, b'\x1b')
        wait_for(lambda: 'Check new releases' in text())
    else:
        os.write(master, phrase.encode())
        wait_for(lambda: ('Confirmation: ' + phrase) in text())
        os.write(master, b'\r')
        wait_for(lambda: 'Installed ' + args.candidate in text(), 130)
        assert 'next client launch' in text()
        (args.output / 'installed.txt').write_text(text())
        os.write(master, b'\x1b')
        wait_for(lambda: 'Check new releases' in text())
    os.write(master, b'q')
    child.wait(timeout=10)
    assert child.returncode == 0
    print(json.dumps({'action': args.action, 'serviceId': '@tui',
                      'currentTag': args.current, 'candidateTag': args.candidate,
                      'exitCode': child.returncode, 'terminal': [120, 32],
                      'manualCredentialInput': False}))
finally:
    if child.poll() is None:
        child.terminate()
        child.wait(timeout=10)
    os.close(master)
