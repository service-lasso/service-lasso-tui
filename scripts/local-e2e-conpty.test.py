"""Controlled transport tests only, never matching-host ConPTY qualification."""
import ast
import textwrap
import types
import importlib.util
import json
import pathlib
import tempfile
import unittest

spec = importlib.util.spec_from_file_location('ordinary_conpty', pathlib.Path(__file__).with_name('local-e2e-conpty.py'))
module = importlib.util.module_from_spec(spec)
spec.loader.exec_module(module)

admin_spec = importlib.util.spec_from_file_location('ordinary_admin', pathlib.Path(__file__).with_name('local_e2e_admin.py'))
admin_module = importlib.util.module_from_spec(admin_spec)
admin_spec.loader.exec_module(admin_module)


class Clock:
    value = 0.0
    def now(self):
        return self.value
    def sleep(self, seconds):
        self.value += seconds


class Socket:
    def __init__(self, terminal):
        self.terminal = terminal
        self.closed = False
    def settimeout(self, seconds):
        self.timeout = seconds
    def recv(self, size):
        if self.terminal.poll_timeouts > 0:
            self.terminal.poll_timeouts -= 1
            raise module.socket.timeout("controlled poll timeout")
        if self.terminal.chunks:
            return self.terminal.chunks.pop(0)
        return b''
    def close(self):
        self.closed = True


class Reader:
    def __init__(self, stuck=False):
        self.stuck = stuck
        self.joined = False
    def join(self, timeout):
        self.joined = True
    def is_alive(self):
        return self.stuck


class NativeIO:
    def __init__(self, terminal, raises=False):
        self.terminal, self.raises = terminal, raises
        self.calls = 0
    def cancel_io(self):
        if self.terminal.isalive() or self.terminal.wait_count != 1:
            raise AssertionError('reading cancellation preceded actual owned process wait')
        self.calls += 1
        self.terminal._thread.stuck = False
        if self.raises:
            raise OSError('controlled already-completed IO')
        return True


class Terminal:
    def __init__(self, clock, observations, fail_quit=False, leak=False, stuck_reader=False, missing_cleanup=False, pending_reader=False, cancel_race=False, poll_timeouts=0, startup_output=None):
        self.clock, self.observations = clock, observations
        self.poll_timeouts = poll_timeouts
        self.fail_quit = fail_quit
        self.fileobj = Socket(self)
        self._server = Socket(self)
        self._thread = Reader(stuck_reader or pending_reader)
        self.pty = NativeIO(self, raises=cancel_race) if pending_reader else None
        if missing_cleanup:
            del self._server
        self.palette_query = None
        self.palette_quote = False
        self.routes = iter(['/graph', '/inbox', '/queue', '/audit'])
        self.chunks = [(b'Runtime: ok (API up)\nServices\n' if startup_output is None else startup_output) + (b'private-token-only' if leak else b'')]
        self.exit_at = None
        self.exitstatus = 0
        self.signalstatus = None
        self.wait_count = 0
        self.keys = []
        self.sizes = []
        self.forced = False
    def isalive(self):
        return self.exit_at is None or self.clock.now() < self.exit_at
    def wait(self):
        if self.isalive():
            raise AssertionError('wait was called before actual non-live observation')
        self.wait_count += 1
        return self.exitstatus
    def write(self, value):
        self.keys.append((value, self.clock.now()))
        if value == ':':
            self.palette_query = ''
            self.chunks.append(b'Command palette\n')
        elif self.palette_query is not None and value != '\r':
            if value == '\x16':
                return
            self.palette_query += value
            labels = {'graph': 'L1 · Stack > Graph', 'inbox': 'L1 · Activity',
                      'queue': 'L1 · Activity > Queue', 'audit': 'L1 · Activity > Audit'}
            if self.palette_query.lower() in labels:
                self.chunks.append(('> ' + self.palette_query + '▏\n> ' + labels[self.palette_query.lower()]).encode())
        elif value == '\r':
            self.palette_query = None
            route = next(self.routes)
            rows = json.loads(self.observations.read_text())
            rows.append({'method': 'GET', 'pathname': '/api/operator/v2' + route, 'statusCode': 200})
            self.observations.write_text(json.dumps(rows))
            screens = {
                '/graph': 'Stack › Graph\n▌ 1 Stack\n› Graph',
                '/inbox': 'Activity › Inbox\n▌ 3 Activity\n› Inbox',
                '/queue': 'Activity › Queue\n▌ 3 Activity\n› Queue',
                '/audit': 'Activity › Audit\n▌ 3 Activity\n› Audit',
            }
            self.chunks.append(screens[route].encode('utf-8'))
        elif value == '?':
            self.chunks.append(b'Keyboard help - Esc / ?\n')
            self.chunks.append('d dashboard • v services • i inbox • p connections • / search • n narrow • r reconnect • esc back • q quit'.encode())
        elif value == '\x1b':
            self.chunks.append(b'Service Lasso  operator/v2\nServices\nRuntime: ok (API up)')
        elif value == 'r':
            rows = json.loads(self.observations.read_text())
            rows += [dict(row) for row in rows]
            self.observations.write_text(json.dumps(rows))
        elif value == 'q' and not self.fail_quit:
            self.exit_at = self.clock.now() + .25
    def setwinsize(self, rows, columns):
        self.sizes.append((rows, columns))
    def close(self, force=False):
        if force:
            self.forced = True
            self.exitstatus = 9
            self.exit_at = self.clock.now()


class Tests(unittest.TestCase):
    def run_probe(self, **options):
        mode = options.pop("mode", "compat")
        with tempfile.TemporaryDirectory() as directory:
            root = pathlib.Path(directory)
            observations = root / 'observations.json'
            observations.write_text(json.dumps([{'method': 'GET', 'pathname': route, 'statusCode': 200} for route in ['/api/health', '/api/services', '/api/operator/v2/services', '/api/operator/v2/discovery']]))
            clock = Clock()
            terminal = Terminal(clock, observations, **options)
            environment = {}
            def factory(argv, env):
                environment.update(env)
                return terminal
            def selected(readers, writers, errors, seconds):
                clock.sleep(seconds)
                return readers, [], []
            (root / 'proof').mkdir(mode=0o700)
            (root / 'proof' / 'terminal.private.ansi').write_bytes(b'')
            (root / 'proof' / 'result.json').write_bytes(b'')
            result = module.probe(root / 'tui.exe', {'url': 'http://127.0.0.1:12345', 'token': 'private-token-only'}, root / 'proof', mode, observations,
                                  factory=factory, select_fn=selected, clock=clock.now, sleep=clock.sleep)
            self.assertTrue(terminal.fileobj.closed)
            if hasattr(terminal, '_server'):
                self.assertTrue(terminal._server.closed)
            self.assertNotIn('private-token-only', json.dumps(result))
            self.assertTrue(environment['APPDATA'].startswith(str(root / 'proof')))
            return result, terminal

    def test_status_diagnostics_allow_only_known_routes_and_numeric_codes(self):
        with tempfile.TemporaryDirectory() as directory:
            observations = pathlib.Path(directory) / 'observations.json'
            observations.write_text(json.dumps([
                {'method': 'GET', 'pathname': '/api/operator/v2/discovery', 'statusCode': 401},
                {'method': 'GET', 'pathname': '/api/operator/v2/services', 'statusCode': 503},
                {'method': 'GET', 'pathname': '/private-secret', 'statusCode': 200},
                {'method': 'GET', 'pathname': '/api/operator/v2/services', 'statusCode': 'private-secret'},
                {'method': 'POST', 'pathname': '/api/operator/v2/services', 'statusCode': 200}, None]))
            self.assertEqual(module.operator_status_counts(observations),
                             {'discovery': {'401': 1}, 'services': {'503': 1}})

    def test_actual_wait_follows_eof_and_readiness_precedes_first_key(self):
        result, terminal = self.run_probe()
        self.assertEqual(result['status'], 'passed')
        self.assertEqual(result['exitCode'], 0)
        self.assertEqual(terminal.wait_count, 1)
        self.assertTrue(result['actualOwnedWait'])
        self.assertTrue(result['helpStateObserved'])
        self.assertTrue(result['dashboardRestored'])
        self.assertGreaterEqual(result['qToReapSeconds'], .25)
        self.assertFalse(result['forcedCleanup'])
        ready = next(row['readyAtSeconds'] for row in result['events'] if 'readyAtSeconds' in row)
        self.assertGreaterEqual(terminal.keys[0][1], ready)
        self.assertEqual(terminal.sizes, [(24, 80)])
        self.assertTrue(result['readerJoined'])

    def test_socket_poll_timeouts_retain_original_deadline_and_then_pass(self):
        result, terminal = self.run_probe(poll_timeouts=4)
        self.assertEqual(result['status'], 'passed')
        self.assertEqual(result['failedExpectation'], None)
        self.assertEqual(terminal.poll_timeouts, 0)
        self.assertTrue(result['actualOwnedWait'])
        self.assertTrue(result['readerJoined'])

    def test_continuous_socket_timeouts_do_not_extend_startup_deadline(self):
        result, terminal = self.run_probe(poll_timeouts=1000)
        self.assertEqual(result['status'], 'failed')
        self.assertEqual(result['failedExpectation'], 'startup-visible-marker')
        self.assertFalse(result['readyBeforeKeys'])
        self.assertLessEqual(terminal.keys[0][1], 20.1)

    def test_startup_marker_accepts_visible_vt_controls_and_physical_wraps(self):
        result, _ = self.run_probe(startup_output=b'Runtime: \x1b[32mok (API\r\n up)\x1b[0m\nServices\n')
        self.assertEqual(result['status'], 'passed')
        self.assertTrue(result['readyBeforeKeys'])

    def test_v2_wrapped_visible_marker_requires_real_request_observations(self):
        result, terminal = self.run_probe(mode='v2', startup_output=b'Service \x1b[32mLasso\x1b[0m  Stack \xe2\x80\xba Services \xe2\x97\x8f \x1b[32mlive\x1b[0m')
        self.assertEqual(result['status'], 'passed')
        self.assertTrue(result['readyBeforeKeys'])
        expected = [':', 'graph', '\r', ':', 'inbox', '\r',
                    ':', 'Queue', '\r', ':', 'audit', '\r']
        self.assertEqual([key for key, _ in terminal.keys[:len(expected)]], expected)
        self.assertTrue(result['helpStateObserved'])
        self.assertTrue(result['dashboardRestored'])

    def test_missing_startup_fails_with_closed_stage_without_leaking_capture(self):
        result, _ = self.run_probe(startup_output=b'private-terminal-fixture')
        self.assertEqual(result['status'], 'failed')
        self.assertEqual(result['failedExpectation'], 'startup-visible-marker')
        self.assertEqual(result['reason'], 'RuntimeError')
        self.assertEqual(result['capturedBytes'], len(b'private-terminal-fixture'))
        self.assertNotIn('private-terminal-fixture', json.dumps(result))
        self.assertFalse(result['readyBeforeKeys'])

    def test_nonresponsive_quit_is_failed_even_after_forced_exit(self):
        result, terminal = self.run_probe(fail_quit=True)
        self.assertEqual(result['status'], 'failed')
        self.assertTrue(result['forcedCleanup'])
        self.assertTrue(terminal.forced)
        self.assertTrue(result['actualOwnedWait'])

    def test_private_output_leak_is_boolean_failure_not_public_text(self):
        result, _ = self.run_probe(leak=True)
        self.assertEqual(result['status'], 'failed')
        self.assertTrue(result['tokenLeaked'])

    def test_unjoined_reader_fails_transport_cleanup(self):
        result, _ = self.run_probe(stuck_reader=True)
        self.assertEqual(result['status'], 'failed')
        self.assertFalse(result['readerJoined'])

    def test_pending_original_reader_cancels_only_after_real_wait_then_joins(self):
        result, terminal = self.run_probe(pending_reader=True)
        self.assertEqual(result['status'], 'passed')
        self.assertEqual(terminal.pty.calls, 1)
        self.assertEqual(result['readerCancellation'], {'attempted': True, 'outcome': 'requested'})
        self.assertTrue(result['readerJoined'])
        self.assertFalse(result['forcedCleanup'])

    def test_cancel_race_alone_cannot_settle_cleanup_but_actual_join_can(self):
        result, terminal = self.run_probe(pending_reader=True, cancel_race=True)
        self.assertEqual(result['status'], 'passed')
        self.assertEqual(terminal.pty.calls, 1)
        self.assertEqual(result['readerCancellation']['outcome'], 'raised')
        self.assertTrue(result['readerJoined'])

    def test_missing_cleanup_field_still_writes_failed_closed_result(self):
        result, _ = self.run_probe(missing_cleanup=True)
        self.assertEqual(result['status'], 'failed')
        self.assertFalse(result['socketCleanup'])

    def test_nonempty_prepared_file_refuses_before_token_child_spawn(self):
        with tempfile.TemporaryDirectory() as directory:
            root = pathlib.Path(directory)
            (root / 'terminal.private.ansi').write_bytes(b'existing-evidence')
            (root / 'result.json').write_bytes(b'')
            called = []
            with self.assertRaises(RuntimeError):
                module.probe(root / 'tui.exe', {'url': 'http://127.0.0.1:12345', 'token': 'private-token-only'}, root,
                             'compat', root / 'observations.json', factory=lambda *_: called.append(True))
            self.assertEqual(called, [])
            self.assertEqual((root / 'terminal.private.ansi').read_bytes(), b'existing-evidence')

    def test_conpty_wrap_and_control_normalization_preserves_visible_secrets(self):
        body = b'\x1b]11;?\x1b\\visible\r\npri\x1b[31mvate-token-only\x1b[0m'
        self.assertIn(b'private-token-only', module.terminal_text(body))
        self.assertIn(b'visible', module.terminal_text(body))
        self.assertNotIn(b'11;?', module.terminal_text(body))

    def test_admin_route_path_normalises_optional_leading_slash(self):
        expected = '/api/operator/v2/mcp'
        self.assertEqual(admin_module.admin_route_path('MCP', '/mcp'), expected)
        self.assertEqual(admin_module.admin_route_path('MCP', 'mcp'), expected)
        self.assertEqual(admin_module.admin_route_path('MCP'), expected)
        self.assertEqual(admin_module.admin_route_path('Security'), '/api/operator/v2/security')

    def test_exit_status_requires_actual_consistent_integer_wait(self):
        class Exited:
            exitstatus = 0
            signalstatus = None
            def isalive(self): return False
            def wait(self): return True
        with self.assertRaises(RuntimeError):
            module.observed_exit(Exited())
        Exited.wait = lambda self: 0
        self.assertEqual(module.observed_exit(Exited()), 0)
        Exited.signalstatus = 9
        with self.assertRaises(RuntimeError):
            module.observed_exit(Exited())


class SingleEvaluationWaitTests(unittest.TestCase):
    def test_transient_success_is_not_rechecked(self):
        for adapter in ('local-e2e-pty.py', 'local-e2e-conpty.py'):
            with self.subTest(adapter=adapter):
                tree = ast.parse(pathlib.Path(__file__).with_name(adapter).read_text())
                wait_node = next(node for node in ast.walk(tree)
                                 if isinstance(node, ast.FunctionDef) and node.name == 'wait_for')
                source = ('def build_wait_for(clock, collect):\n'
                          '    expectation = None\n    reaped = False\n' +
                          textwrap.indent(ast.unparse(wait_node), '    ') +
                          '\n    return wait_for\n')
                clock = Clock()
                collected = []
                def collect(deadline):
                    collected.append(deadline)
                    clock.value = deadline
                namespace = {'time': types.SimpleNamespace(monotonic=clock.now)}
                exec(compile(source, adapter, 'exec'), namespace)
                wait_for = namespace['build_wait_for'](clock.now, collect)
                observations = iter((False, True, False))
                calls = []
                def predicate():
                    calls.append(True)
                    return next(observations)
                wait_for(predicate, 5, 'single-execute')
                self.assertEqual(len(calls), 2)
                self.assertEqual(len(collected), 1)


class TimestampInputTests(unittest.TestCase):
    def test_defer_timestamp_quotes_each_colon_and_requires_complete_field(self):
        tree = ast.parse(pathlib.Path(__file__).with_name('local-e2e-forms.py').read_text())
        node = next(node for node in tree.body
                    if isinstance(node, ast.FunctionDef) and node.name == 'type_defer_timestamp')
        namespace = {}
        exec(compile(ast.Module(body=[node], type_ignores=[]), 'local-e2e-forms.py', 'exec'), namespace)
        keys, frames = [], []
        value = '2026-12-13T16:00:00.000Z'
        namespace['type_defer_timestamp'](value, keys.append, lambda *markers: frames.append(markers))
        self.assertEqual(keys, [b'2026-12-13T16', b'\x16', b':', b'00', b'\x16', b':', b'00.000Z'])
        self.assertEqual(frames, [('queue defer', value + '▏')])


class QueueConfirmationInputTests(unittest.TestCase):
    def test_queue_phrase_quotes_q_and_requires_exact_pending_field(self):
        tree = ast.parse(pathlib.Path(__file__).with_name('local-e2e-forms.py').read_text())
        node = next(node for node in tree.body
                    if isinstance(node, ast.FunctionDef) and node.name == 'type_queue_confirmation')
        namespace = {}
        exec(compile(ast.Module(body=[node], type_ignores=[]), 'local-e2e-forms.py', 'exec'), namespace)
        keys, frames = [], []
        phrase = 'confirm queue-plan-execute ' + 'a' * 32
        namespace['type_queue_confirmation'](phrase, keys.append, lambda *markers: frames.append(markers))
        self.assertEqual(keys, [b'confirm ', b'\x16', b'q', b'ueue-plan-execute ' + b'a' * 32])
        self.assertEqual(frames, [(phrase + '▏',)])


if __name__ == '__main__':
    unittest.main()
