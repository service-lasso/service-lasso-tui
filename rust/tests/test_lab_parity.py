"""Independent PTY regressions for the offline Lab observation boundary."""
import contextlib
import io
import sys
import time
import unittest
from unittest import mock
import subprocess

from lab_parity import compare, terminal


FIXTURE = r'''
import os, select, sys, time, tty
tty.setraw(0)
def draw(text):
    os.write(1, b'\x1b[HSIM ' + text + b'\x1b[?25l')
draw(b'initial')
key = b''
while True:
    if select.select([0], [], [], 0.05)[0]:
        key = os.read(0, 1)
        if key == b'q':
            break
        if key == b'x':
            # The old harness accepted the stale SIM after 180ms.
            time.sleep(0.3)
            os.write(1, b'\x1b[HSIM updated\x1b[?')
            time.sleep(0.2)
            os.write(1, b'25l')
        elif key == b'n':
            # Alive, but no further frames ever arrive.
            while os.read(0, 1) != b'q':
                pass
            break
        draw(b'updated' if key == b'x' else b'initial')
'''


class FrameArrivalTests(unittest.TestCase):
    def test_queued_initial_frame_is_not_discarded(self):
        popen = subprocess.Popen
        def delayed_parent(*args, **kwargs):
            proc = popen(*args, **kwargs)
            time.sleep(0.2)
            return proc
        with mock.patch('lab_parity.subprocess.Popen', side_effect=delayed_parent):
            with terminal([sys.executable, '-u', '-c', FIXTURE], 30, 5, timeout=0.5):
                pass

    def test_delayed_fragmented_and_unchanged_frames(self):
        with terminal([sys.executable, '-u', '-c', FIXTURE], 30, 5, timeout=2) as send:
            start = time.monotonic()
            frame = send('x')
            self.assertGreaterEqual(time.monotonic() - start, 0.45)
            self.assertEqual(''.join(c[0] for c in frame[0]).strip(), 'SIM updated')
            # A key need not change the screen to complete its repaint boundary.
            send('x')

    def test_exact_character_and_style_divergence_still_fails(self):
        cell = ('X', 'red', 'black', False, False)
        with contextlib.redirect_stdout(io.StringIO()):
            for index, replacement in enumerate(('Y', 'blue', 'white', True, True)):
                changed = list(cell)
                changed[index] = replacement
                self.assertEqual(compare('negative', [[cell]], [[tuple(changed)]], True), 1)
            self.assertEqual(compare('text', [[cell]], [[('Y', *cell[1:])]], False), 1)

    def test_existing_sim_header_cannot_pass_without_repaint(self):
        with terminal([sys.executable, '-u', '-c', FIXTURE], 30, 5, timeout=0.4) as send:
            start = time.monotonic()
            with self.assertRaisesRegex(TimeoutError, 'repaint timeout'):
                send('n')
            self.assertLess(time.monotonic() - start, 1)


if __name__ == '__main__':
    unittest.main()
