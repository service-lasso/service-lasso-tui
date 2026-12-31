"""Controlled diagnostic checks, not native/PTY execution evidence."""
import json
import hashlib
import os
import pathlib
import tempfile
import subprocess
import sys
import unittest
from local_e2e_logs_pause import pause_observation, paused_frame_row, unchanged_pause, read_pinned_capture

PATH = '/api/operator/v2/services/demo/logs'
def frame(row):
    return '│rail│ > ' + row + ' │\n'
def observation(sequence, status):
    return {'sequence': sequence, 'method': 'GET', 'pathname': PATH, 'statusCode': status}
def sample(a, b, c, d, before=(), after=()):
    return pause_observation(frame(a), frame(b), frame(c), frame(d), before, after, PATH, (120, 32))

class PauseDiagnosticTests(unittest.TestCase):
    def test_late_completion_is_separate_from_an_observed_new_sequence(self):
        result = sample('row', 'row', 'row', 'row', [observation(1, 200), observation(2, None)],
                        [observation(1, 200), observation(2, 200)])
        self.assertEqual(result['readsBefore']['observedSequences'], result['readsAfter']['observedSequences'])
        self.assertEqual(result['readsBefore']['successfulResponses'] + 1, result['readsAfter']['successfulResponses'])
        self.assertFalse(result['completeRequestStartTrace'])
    def test_geometry_and_actual_selected_row_changes_are_distinct(self):
        result = sample('long-row-x', 'long-row', 'same-row', 'same-row')
        self.assertTrue(result['legacySelectionChanged'])
        self.assertFalse(result['composedSelectionChanged'])
        self.assertTrue(sample('row', 'row', 'first-row', 'different-row')['composedSelectionChanged'])
    def test_new_sequence_and_private_text_are_not_hidden(self):
        sentinel = 'PRIVATE_GENERATED_LOG_CELL'
        result = sample(sentinel, sentinel, sentinel, sentinel, [observation(1, 200)],
                        [observation(1, 200), observation(2, None)])
        self.assertEqual(result['readsAfter']['observedSequences'], 2)
        self.assertNotIn(sentinel, json.dumps(result))
        self.assertEqual(len(result['legacyBefore']['sha256']), 64)

class PauseAdmissionTests(unittest.TestCase):
    def test_coherent_current_screen_is_required(self):
        markers = ('service-bound', 'Logs viewer', 'paused')
        current = 'service-bound Logs viewer paused\n' + frame('original')
        self.assertEqual(paused_frame_row(current, markers), 'original')
        for missing in markers:
            self.assertIsNone(paused_frame_row(current.replace(missing, ''), markers))
        self.assertIsNone(paused_frame_row('service-bound Logs viewer paused', markers))
    def test_actual_row_change_or_additional_read_still_fails(self):
        self.assertTrue(unchanged_pause('row', 'row', 4, 4))
        for values in [('row', 'different', 4, 4), ('row', None, 4, 4),
                       (None, None, 4, 4), ('row', 'row', 4, 5)]:
            self.assertFalse(unchanged_pause(*values))

class CaptureReadTests(unittest.TestCase):
    def test_pinned_regular_capture_and_oversized_sparse_file(self):
        with tempfile.TemporaryDirectory() as root:
            path = pathlib.Path(root) / 'capture'
            path.write_bytes(b'actual fixture')
            digest = hashlib.sha256(path.read_bytes()).hexdigest()
            self.assertEqual(read_pinned_capture(path, digest), b'actual fixture')
            with self.assertRaises(ValueError): read_pinned_capture(path, '0' * 64)
            with path.open('r+b') as file: file.truncate(8 * 1024 * 1024 + 1)
            with self.assertRaises(ValueError): read_pinned_capture(path, digest)
    def test_hardlink_and_symlink_inputs_refuse_before_read(self):
        with tempfile.TemporaryDirectory() as root:
            path = pathlib.Path(root) / 'capture'
            path.write_bytes(b'actual fixture')
            digest = hashlib.sha256(path.read_bytes()).hexdigest()
            alias = pathlib.Path(root) / 'alias'
            os.link(path, alias)
            with self.assertRaises(ValueError): read_pinned_capture(path, digest)
            alias.unlink()
            if os.name != 'nt':
                alias.symlink_to(path)
                with self.assertRaises(ValueError): read_pinned_capture(alias, digest)

    @unittest.skipIf(os.name == 'nt', 'POSIX FIFO substitution control')
    def test_fifo_substitution_cannot_block_before_held_identity_check(self):
        with tempfile.TemporaryDirectory() as root:
            program = r"""
import hashlib, os, pathlib, sys
from unittest.mock import patch
sys.path.insert(0,sys.argv[1])
from local_e2e_logs_pause import read_pinned_capture
path=pathlib.Path(sys.argv[2])/'capture'
path.write_bytes(b'actual fixture')
digest=hashlib.sha256(path.read_bytes()).hexdigest()
original_open=os.open
def replace_with_fifo(name, flags):
    path.unlink();os.mkfifo(path,0o600)
    return original_open(name,flags)
with patch('local_e2e_logs_pause.os.open',replace_with_fifo):
    try: read_pinned_capture(path,digest)
    except ValueError: print('FIFO substitution refused without blocking')
    else: raise AssertionError('substituted FIFO admitted')
"""
            result = subprocess.run([sys.executable, '-B', '-S', '-c', program,
                                     str(pathlib.Path(__file__).parent), root],
                                    capture_output=True, text=True, timeout=3, check=True)
            self.assertEqual(result.stdout.strip(), 'FIFO substitution refused without blocking')

if __name__ == '__main__': unittest.main()
