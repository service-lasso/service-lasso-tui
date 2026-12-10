#!/usr/bin/env python3
"""Ordinary POSIX terminal proof; neither native custody nor release qualification."""
import argparse, base64, errno, fcntl, json, os, pathlib, pty, select, signal, struct, termios, time, re, sys
import urllib.error, urllib.request


def terminal_text(body):
    value = re.sub(rb'\x1b\[[0-?]*[ -/]*[@-~]', b'', bytes(body))
    value = re.sub(rb'\x1b\][^\x07]*?(?:\x07|\x1b\\)', b'', value)
    return value.replace(b'\r', b'').replace(b'\n', b'')


def operator_status_counts(observations):
    counts = {'discovery': {}, 'services': {}}
    try:
        rows = json.loads(observations.read_text()) if observations else []
    except (OSError, ValueError):
        rows = []
    names = {'/api/operator/v2/discovery': 'discovery', '/api/operator/v2/services': 'services'}
    for row in rows if isinstance(rows, list) else []:
        if not isinstance(row, dict) or row.get('method') != 'GET' or row.get('pathname') not in names:
            continue
        status = row.get('statusCode')
        if type(status) is int and 100 <= status <= 599:
            bucket = counts[names[row['pathname']]]
            bucket[str(status)] = bucket.get(str(status), 0) + 1
    return counts


def probe(binary, connection, output, mode, observations=None):
    output.mkdir(mode=0o700, parents=True, exist_ok=False)
    config = output / 'config'
    config.mkdir(mode=0o700)
    temporary = output / 'tmp'
    temporary.mkdir(mode=0o700)
    if sys.platform == 'darwin':
        (output / 'Library').mkdir(mode=0o700)
        (output / 'Library' / 'Application Support').mkdir(mode=0o700)
    argv = [str(binary), '--api', connection['url']]
    if mode == 'compat':
        argv.append('--compat-v1')
    started = time.monotonic()
    pid, master = pty.fork()
    if pid == 0:
        # Establish size before exec; parent resize/signals may arrive too late
        # for the application's first terminal-size observation.
        fcntl.ioctl(0, termios.TIOCSWINSZ, struct.pack('HHHH', 32, 120, 0, 0))
        os.execve(argv[0], argv, {'PATH': '/usr/bin:/bin', 'TERM': 'xterm-256color',
            'LANG': 'C.UTF-8', 'HOME': str(output), 'TMPDIR': str(temporary),
            'XDG_CONFIG_HOME': str(config),
            'SERVICE_LASSO_API_TOKEN': connection['token']})
    data, chunks, events = bytearray(), [], []
    stream_closed, reaped, status, reaped_at = False, False, None, None
    overflow = False

    def collect(deadline):
        nonlocal stream_closed, reaped, status, reaped_at, overflow
        while time.monotonic() < deadline and not reaped:
            observed, observed_status = os.waitpid(pid, os.WNOHANG)
            if observed:
                reaped, status, reaped_at = True, observed_status, time.monotonic()
                return
            remaining = max(0, deadline - time.monotonic())
            if stream_closed:
                time.sleep(min(.01, remaining))
                continue
            readable, _, _ = select.select([master], [], [], min(.05, remaining))
            if not readable:
                continue
            try:
                chunk = os.read(master, 65536)
            except OSError as original:
                if original.errno != errno.EIO:
                    raise
                chunk = b''
            if not chunk:
                stream_closed = True
                events.append({'streamClosedAtSeconds': time.monotonic() - started})
            else:
                if len(data) + len(chunk) > 8 * 1024 * 1024:
                    overflow = True
                else:
                    chunks.append({'t': time.monotonic() - started, 'data': base64.b64encode(chunk).decode('ascii')})
                    data.extend(chunk)

    expectation = None

    def wait_for(predicate, seconds, label):
        nonlocal expectation
        expectation = label
        deadline = time.monotonic() + seconds
        while not reaped and not predicate() and time.monotonic() < deadline:
            collect(min(deadline, time.monotonic() + .05))
        if not predicate():
            raise RuntimeError('terminal expectation not observed')

    def key(value):
        os.write(master, value)
        events.append({'key': value.decode('ascii'), 'atSeconds': time.monotonic() - started})

    def resize(width, height):
        fcntl.ioctl(master, termios.TIOCSWINSZ, struct.pack('HHHH', height, width, 0, 0))
        os.kill(pid, signal.SIGWINCH)
        events.append({'resize': [width, height], 'atSeconds': time.monotonic() - started})

    def operator_http(method, path, body=None):
        headers = {'x-service-lasso-admin-token': connection['token']}
        raw = None
        if body is not None:
            raw = json.dumps(body).encode('utf-8')
            headers['content-type'] = 'application/json'
        request = urllib.request.Request(connection['url'].rstrip('/') + path, data=raw, headers=headers, method=method)
        try:
            with urllib.request.urlopen(request, timeout=10) as response:
                return response.status, json.loads(response.read() or b'{}')
        except urllib.error.HTTPError as error:
            return error.code, json.loads(error.read() or b'{}')

    failure = None
    checks = []
    ready, help_state, dashboard_returned, palette_opened, palette_navigated = False, None, None, None, None
    q_at = None
    try:
        resize(120, 32)
        marker = b'Runtime: ok (API up)' if mode == 'compat' else b'Service Lasso'
        wait_for(lambda: marker in terminal_text(data), 20, 'startup-visible-marker')
        if mode == 'v2':
            def observed_rows():
                if observations is None:
                    raise RuntimeError('actual Core request observations required for v2')
                try:
                    rows = json.loads(observations.read_text())
                except (OSError, ValueError):
                    return []
                return [row for row in rows if isinstance(row, dict)]
            def operator_reads():
                return [row for row in observed_rows() if row.get('method') == 'GET' and str(row.get('pathname', '')).startswith('/api/operator/v2/') and row.get('statusCode') == 200]
            wait_for(lambda: any(row.get('pathname') == '/api/operator/v2/discovery' for row in operator_reads()) and any(b'\xe2\x97\x8f ' + state + b' \xc2\xb7' in terminal_text(data) for state in [b'API CONNECTED', b'OBSERVED', b'LIVE']), 10, 'initial-operator-read')
            key(b'\x1b[C')
            wait_for(lambda: any(str(row.get('pathname', '')).endswith('/graph') for row in operator_reads()), 10, 'graph-read')
            for suffix in ['/inbox', '/queue', '/audit']:
                key(b'\x1b[C')
                wait_for(lambda suffix=suffix: any(str(row.get('pathname', '')).endswith(suffix) for row in operator_reads()), 10, suffix[1:] + '-read')
        expectation = 'terminal-raw-mode'
        ready = True
        canonical = bool(termios.tcgetattr(master)[3] & termios.ICANON)
        events.append({'readyAtSeconds': time.monotonic() - started, 'ICANON': canonical})
        if canonical:
            raise RuntimeError('terminal remains canonical after rendering')
        if mode == 'v2':
            before = len(data)
            key(b'?')
            wait_for(lambda: b'Keyboard help' in terminal_text(data[before:]) and b'Esc / ?' in terminal_text(data[before:]), 3, 'help-visible')
            help_state = True
            before = len(data)
            key(b'\x1b')
            wait_for(lambda: b'Service Lasso' in terminal_text(data[before:]), 3, 'view-restored')
            dashboard_returned = True
            before = len(data)
            key(b':')
            wait_for(lambda: b'Command palette' in terminal_text(data[before:]), 3, 'palette-visible')
            palette_opened = True
            prior_graph = sum(str(row.get('pathname', '')).endswith('/graph') for row in operator_reads())
            key(b'gph')
            key(b'\r')
            wait_for(lambda: sum(str(row.get('pathname', '')).endswith('/graph') for row in operator_reads()) > prior_graph, 10, 'palette-graph-read')
            palette_navigated = True
            if os.environ.get('TUI_E2E_REGISTER') == '1':
                # Register: a fresh availability GET supplies the allowlist that the
                # view must render. Opening the form and submitting a malformed commit
                # is refused locally; a direct Core preview of an unapproved repository
                # is refused by Core. Neither path may dispatch an execute.
                status, availability = operator_http('GET', '/api/operator/v2/register/availability')
                if status != 200:
                    raise RuntimeError('register availability unavailable')
                availability_data = availability.get('data', {}) if isinstance(availability, dict) else {}
                allowlist = [row.get('repo') for row in availability_data.get('allowlist', []) if isinstance(row, dict)]
                if not allowlist or not all(isinstance(repo, str) and '/' in repo for repo in allowlist):
                    raise RuntimeError('register allowlist missing')
                before = len(data)
                key(b':')
                wait_for(lambda: b'Command palette' in terminal_text(data[before:]), 3, 'register-palette-visible')
                key(b'regis')
                key(b'\r')
                wait_for(lambda: any(str(row.get('pathname', '')) == '/api/operator/v2/register/availability' and row.get('statusCode') == 200 for row in operator_reads()), 10, 'register-read')
                wait_for(lambda: allowlist[0].encode() in terminal_text(data[before:]), 5, 'register-allowlist-rendered')
                key(b'\r')
                wait_for(lambda: b'Register released service' in terminal_text(data[before:]), 3, 'register-form-visible')
                key(b'\t')
                key(b'v1.0.0')
                key(b'\t')
                key(b'not-a-commit')
                key(b'\t')
                key(b'a' * 64)
                key(b'\r')
                wait_for(lambda: b'lowercase 40-character commit SHA' in terminal_text(data[before:]), 3, 'register-client-refusal')
                key(b'\x1b')
                status, _ = operator_http('POST', '/api/operator/v2/register/preview', {
                    'expectedRevision': availability_data.get('expectedRevision'),
                    'repo': 'service-lasso/not-approved', 'tag': 'v1.0.0',
                    'expectedCommit': 'b' * 40, 'expectedManifestSha256': 'a' * 64,
                })
                if status not in (400, 403):
                    raise RuntimeError('Core accepted an unapproved registration selection')
                execute_posts = sum(1 for row in observed_rows()
                                    if row.get('method') == 'POST' and row.get('pathname') == '/api/operator/v2/register/execute')
                if execute_posts != 0:
                    raise RuntimeError('registration journey dispatched an execute')
                checks.append({'journey': 'register', 'availabilityRendered': True, 'allowlistCount': len(allowlist),
                               'malformedRefused': True, 'coreRefusalStatus': status, 'executePosts': execute_posts,
                               'blocked': True,
                               'reason': 'positive registration needs network/credentials to resolve a real GitHub release'})
        if mode == 'compat':
            before = len(data)
            key(b'?')
            help_line = 'd dashboard • v services • i inbox • p connections • / search • n narrow • r reconnect • esc back • q quit'.encode()
            wait_for(lambda: help_line in terminal_text(data[before:]), 3, 'compat-help-visible')
            help_state = True
            before = len(data)
            key(b'\x1b')
            wait_for(lambda: b'Services' in terminal_text(data[before:]), 3, 'compat-view-restored')
            dashboard_returned = True
            for value in [b'n', b'n', b'j', b'k']:
                key(value)
                collect(time.monotonic() + .15)
            def counts():
                if observations is None:
                    raise RuntimeError('actual Core request observations required for reconnect')
                try:
                    rows = json.loads(observations.read_text())
                except (OSError, ValueError):
                    return None
                return tuple(sum(1 for row in rows if row.get('method') == 'GET' and row.get('pathname') == route and row.get('statusCode') == 200) for route in ['/api/health', '/api/services'])
            wait_for(lambda: counts() is not None and all(value > 0 for value in counts()), 3, 'compat-initial-reads')
            prior = counts()
            if prior is None:
                raise RuntimeError('request snapshot changed before reconnect')
            key(b'r')
            wait_for(lambda: counts() is not None and all(after > before for after, before in zip(counts(), prior)), 8, 'compat-reconnect-reads')
            events.append({'reconnectReadCountsBefore': prior, 'reconnectReadCountsAfter': counts()})
        if os.environ.get('TUI_E2E_NO_SHRINK') != '1':
            resize(80, 24)
        collect(time.monotonic() + .2)
        expectation = 'quit-owned-exit'
        q_at = time.monotonic()
        key(b'q')
        collect(q_at + 8)
        if not reaped:
            raise RuntimeError('quit deadline expired')
    except BaseException as original:
        failure = type(original).__name__
    finally:
        interrupted = False
        if not reaped:
            interrupted = True
            os.kill(pid, signal.SIGINT)
            collect(time.monotonic() + 8)
        forced = False
        for cleanup_signal in [signal.SIGTERM, signal.SIGKILL]:
            if reaped:
                break
            forced = True
            os.kill(pid, cleanup_signal)
            collect(time.monotonic() + 3)
        os.close(master)
        raw = output / 'terminal.private.ansi'
        raw.write_bytes(data)
        raw.chmod(0o600)
        chunks_file = output / 'terminal.chunks.jsonl'
        chunks_file.write_text(''.join(json.dumps(item) + '\n' for item in chunks))
        chunks_file.chmod(0o600)
    leaked = connection['token'].encode() in data
    unavailable = b'404 Not Found' in data
    result = {'schemaVersion': 1, 'stage': 'terminal', 'mode': mode, 'checks': checks,
        'status': 'failed' if failure or overflow or leaked or (not reaped or os.waitstatus_to_exitcode(status) != 0) else 'passed',
        'captureOverflow': overflow, 'reason': failure,
        'failedExpectation': expectation if failure else None, 'capturedBytes': len(data),
        'operatorReadStatusCounts': operator_status_counts(observations),
        'apiUnavailable': unavailable, 'readyBeforeKeys': ready,
        'helpStateObserved': help_state, 'dashboardRestored': dashboard_returned,
        'paletteOpened': palette_opened, 'paletteNavigationReadObserved': palette_navigated,
        'exitCode': os.waitstatus_to_exitcode(status) if reaped else None, 'interruptedForCleanup': interrupted,
        'actualWaitpid': reaped, 'forcedCleanup': forced, 'unresolvedPID': None if reaped else pid, 'tokenLeaked': leaked, 'events': events,
        'qToReapSeconds': reaped_at - q_at if reaped and q_at is not None else None}
    (output / 'result.json').write_text(json.dumps(result, indent=2) + '\n')
    return result


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--binary', required=True, type=pathlib.Path)
    parser.add_argument('--connection-file', required=True, type=pathlib.Path)
    parser.add_argument('--output', required=True, type=pathlib.Path)
    parser.add_argument('--mode', choices=['compat', 'v2'], required=True)
    parser.add_argument('--observations', type=pathlib.Path)
    args = parser.parse_args()
    connection = json.loads(args.connection_file.read_text())
    result = probe(args.binary.resolve(), connection, args.output.resolve(), args.mode, args.observations)
    print(json.dumps(result))
    return 0 if result['status'] == 'passed' else 2


if __name__ == '__main__':
    raise SystemExit(main())
