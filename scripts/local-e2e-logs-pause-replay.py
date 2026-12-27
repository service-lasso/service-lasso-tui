#!/usr/bin/env python3
"""Reproduce partial-frame admission using pinned actual Go PTY bytes only."""
import argparse
import ast
import hashlib
import importlib.util
import json
import pathlib
import re
from local_e2e_logs_pause import selected_row, paused_frame_row, unchanged_pause

parser = argparse.ArgumentParser()
parser.add_argument('--ansi', type=pathlib.Path, required=True)
parser.add_argument('--sha256', required=True)
args = parser.parse_args()
raw = args.ansi.read_bytes()
if len(raw) > 8 * 1024 * 1024 or not re.fullmatch('[a-f0-9]{64}', args.sha256):
    raise SystemExit('bounded pinned actual PTY capture required')
if hashlib.sha256(raw).hexdigest() != args.sha256:
    raise SystemExit('actual PTY capture identity changed')
source = pathlib.Path(__file__).with_name('local-e2e-forms.py')
node = next(n for n in ast.parse(source.read_text()).body
            if isinstance(n, ast.ClassDef) and n.name == 'TerminalFrameCache')
namespace = {'importlib': importlib, 'pathlib': pathlib}
exec(compile(ast.Module(body=[node], type_ignores=[]), str(source), 'exec'), namespace)
cache = namespace['TerminalFrameCache'](source.with_name('render-terminal-video.py'))
stream = raw.decode('utf-8', 'replace')
ansi = re.compile(r'\x1b\[[0-?]*[ -/]*[@-~]')
# Deliver the real paused-header prefix first, exactly as a partial PTY read
# can. The remaining real bytes are delayed, never replaced or synthesized.
cut = stream.index('paused') + len('paused')
start = stream.rfind('\x1b[H', 0, cut)
if start < 0:
    raise SystemExit('actual complete-frame origin missing')
fragment = ansi.sub('', stream[start:cut])
current = cache.read(stream[:cut], (120, 32))
markers = ('operator-logs', 'Logs', 'L3 · Logs viewer', 'paused')
row = paused_frame_row(current, markers)
if 'paused' not in fragment or selected_row(fragment) is not None or row is None:
    raise SystemExit('actual partial-frame admission case not reproduced')
# Genuine changed selection and additional reads still fail the new predicate.
if (unchanged_pause(row, row + ' changed', 4, 4)
        or unchanged_pause(row, row, 4, 5)
        or unchanged_pause(row, None, 4, 4)):
    raise SystemExit('pause refusal controls failed')
print(json.dumps({'schemaVersion': 1, 'scope': 'pinned-actual-go-pty-fragment-replay',
                  'captureSHA256': args.sha256, 'captureBytes': len(raw),
                  'fragmentStart': start, 'fragmentEnd': cut,
                  'legacyPausedMarkerAdmitsMissingRow': True,
                  'currentComposedRowRetained': True,
                  'changedRowRefused': True, 'additionalReadRefused': True,
                  'missingRowRefused': True, 'freshNativeExecution': False,
                  'qualified': False}))
