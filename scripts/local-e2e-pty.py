#!/usr/bin/env python3
"""Ordinary POSIX terminal proof; neither native custody nor release qualification."""
import argparse, base64, errno, fcntl, json, os, pathlib, pty, select, signal, struct, termios, time, re, sys
import urllib.error, urllib.request


def terminal_text(body):
    value = re.sub(rb'\x1b\[[0-?]*[ -/]*[@-~]', b'', bytes(body))
    value = re.sub(rb'\x1b\][^\x07]*?(?:\x07|\x1b\\)', b'', value)
    return value.replace(b'\r', b'').replace(b'\n', b'')


def inbox_badge(page):
    """Expected optional header badge from a successful fleet unread page."""
    if not isinstance(page, dict) or not isinstance(page.get('rows'), list) or not isinstance(page.get('snapshotId'), str) or not page['snapshotId'] or type(page.get('truncated')) is not bool or 'nextCursor' not in page:
        raise ValueError('invalid fleet inbox projection')
    cursor = page['nextCursor']
    if cursor is not None and (not isinstance(cursor, str) or not cursor):
        raise ValueError('invalid fleet inbox cursor')
    count = 0
    for row in page['rows']:
        if not isinstance(row, dict) or row.get('status') not in ('read', 'unread') or row.get('visibility') not in ('visible', 'hidden'):
            raise ValueError('invalid fleet inbox row')
        if row['status'] == 'unread' and row['visibility'] == 'visible':
            count += 1
    return (str(count) + ('+' if cursor is not None or page['truncated'] else '') + ' unread').encode() if count else None


def inbox_badge_observed(body, expected):
    badges = re.findall(rb'(?<![0-9])\d+\+? unread', terminal_text(body))
    return expected in badges if expected is not None else not badges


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
        while True:
            if predicate():
                return
            if reaped or time.monotonic() >= deadline:
                raise RuntimeError('terminal expectation not observed')
            collect(min(deadline, time.monotonic() + .05))

    def key(value):
        os.write(master, value)
        events.append({'key': value.decode('ascii'), 'atSeconds': time.monotonic() - started})

    def palette(query, breadcrumb):
        before = len(data)
        key(b':')
        wait_for(lambda: b'Command palette' in terminal_text(data[before:]), 3, 'palette-visible')
        before = len(data)
        query = query.replace('q', 'Q')
        key(query.encode('utf-8'))
        wait_for(lambda: ('> ' + query + '▏').encode('utf-8') in terminal_text(data[before:])
                 and ('> ' + breadcrumb).encode('utf-8') in terminal_text(data[before:]),
                 3, 'palette-selection-visible')
        key(b'\r')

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
            wait_for(lambda: any(row.get('pathname') == '/api/operator/v2/discovery' for row in operator_reads()) and b'\xe2\x97\x8f live' in terminal_text(data) and b'Stack \xe2\x80\xba Services' in terminal_text(data), 10, 'initial-operator-read')
            wait_for(lambda: all(label in terminal_text(data) for label in [b'Stack \xe2\x80\xba Services', b'NAME', b'STATE', b'UPTIME', b'PORT']) and re.search(rb'(?<![0-9])(?:0 services\b|[1-9][0-9]* services? \xc2\xb7)', terminal_text(data)) is not None, 15, 'stack-current-signals')
            wait_for(lambda: all(any(row.get('pathname') == '/api/operator/v2/' + suffix for row in operator_reads()) for suffix in ['network', 'routes', 'inbox']) and any(row.get('pathname') == '/api/operator/v2/secrets-broker' and row.get('statusCode') in (200, 503) for row in observed_rows()), 15, 'stack-signal-core-reads')
            expectation = 'fleet-inbox-projection'
            inbox_status, inbox_page = operator_http('GET', '/api/operator/v2/inbox?limit=25&filter=unread')
            if inbox_status != 200:
                raise RuntimeError('fleet inbox projection unavailable')
            if not isinstance(inbox_page, dict) or inbox_page.get('contractVersion') != 'service-lasso-operator.v2':
                raise RuntimeError('invalid fleet inbox envelope')
            expected_badge = inbox_badge(inbox_page.get('data'))
            wait_for(lambda: inbox_badge_observed(data, expected_badge), 10, 'conditional-fleet-inbox-badge')
            palette('graph', 'L1 · Stack > Graph')
            wait_for(lambda: any(str(row.get('pathname', '')).endswith('/graph') for row in operator_reads()) and all(marker in terminal_text(data) for marker in ['Stack › Graph'.encode(), '› Graph'.encode(), '▌ 1 Stack'.encode()]), 10, 'graph-location')
            for suffix, palette_label, view_label in [('/inbox', 'L1 · Activity', 'Inbox'),
                                                      ('/queue', 'L1 · Activity > Queue', 'Queue'),
                                                      ('/audit', 'L1 · Activity > Audit', 'Audit')]:
                palette(suffix[1:], palette_label)
                wait_for(lambda suffix=suffix, view_label=view_label: any(str(row.get('pathname', '')).endswith(suffix) for row in operator_reads())
                         and ('Activity › ' + view_label).encode('utf-8') in terminal_text(data)
                         and ('› ' + view_label).encode('utf-8') in terminal_text(data)
                         and '▌ 3 Activity'.encode('utf-8') in terminal_text(data), 10, suffix[1:] + '-location')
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
            wait_for(lambda: b'Service Lasso' in terminal_text(data[before:]) or (b'\xe2\x97\x8f ' in terminal_text(data[before:]) and b'Keyboard help' not in terminal_text(data[before:])), 3, 'view-restored')
            dashboard_returned = True
            prior_graph = sum(str(row.get('pathname', '')).endswith('/graph') for row in operator_reads())
            palette('gph', 'L1 · Stack > Graph')
            palette_opened = True
            wait_for(lambda: sum(str(row.get('pathname', '')).endswith('/graph') for row in operator_reads()) > prior_graph and b'Stack \xe2\x80\xba Graph' in terminal_text(data), 10, 'palette-graph-read')
            palette_navigated = True
            if os.environ.get('TUI_E2E_REGISTER') == '1':
                from local_e2e_register import run_register_journey
                run_register_journey(send=lambda value: key(value.encode('utf-8')), mark=lambda: len(data),
                                     since=lambda offset: terminal_text(data[offset:]), wait_for=wait_for,
                                     operator_http=operator_http, observed_rows=observed_rows, operator_reads=operator_reads,
                                     checks=checks, fixture_file=os.environ['TUI_E2E_REGISTER_FIXTURE'])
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
