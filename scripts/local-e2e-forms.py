#!/usr/bin/env python3
"""Real POSIX operator form journeys, distinct from native qualification."""
import argparse
import codecs
import errno
import json
import importlib.util
import os
import pathlib
import re
import select
import signal
import struct
import subprocess
import sys
import time
import urllib.request

ANSI = re.compile(r'\x1b\[[0-?]*[ -/]*[@-~]|\x1b\][^\x07]*(?:\x07|\x1b\\)')
FORMS = [('config', 7, 'config-form', 'enabled = true [boolean] available readonly=true'),
         ('setup', 8, 'setup-form', 'write-marker'),
         ('declared_actions', 9, 'action-form', 'inspect-marker'),
         ('updates', 10, 'update-form', 'mode: disabled'),
         ('removal', 17, 'removal-form', 'userdata: retain')]


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--binary', required=True, type=pathlib.Path)
    parser.add_argument('--connection-file', required=True, type=pathlib.Path)
    parser.add_argument('--output', required=True, type=pathlib.Path)
    parser.add_argument('--mode', choices=['forms', 'cancel', 'parity'], required=True)
    parser.add_argument('--observations', required=True, type=pathlib.Path)
    args = parser.parse_args()
    args.output.mkdir(mode=0o700, parents=True, exist_ok=os.name == 'nt')
    connection = json.loads(args.connection_file.read_text())
    env = {name: os.environ[name] for name in ('PATH', 'SYSTEMROOT', 'WINDIR', 'COMSPEC', 'PATHEXT') if name in os.environ}
    env.update({'TERM': 'xterm-256color', 'LANG': 'C.UTF-8',
                'HOME': str(args.output), 'USERPROFILE': str(args.output),
                'XDG_CONFIG_HOME': str(args.output / 'config'),
                'APPDATA': str(args.output / 'roaming'), 'LOCALAPPDATA': str(args.output / 'local'),
                'TEMP': str(args.output / 'tmp'), 'TMP': str(args.output / 'tmp'),
                'SERVICE_LASSO_API_TOKEN': connection['token']})
    for directory in ['config', 'roaming', 'local', 'tmp']:
        (args.output / directory).mkdir(mode=0o700)
    if sys.platform == 'darwin':
        # os.UserConfigDir on macOS is $HOME/Library/Application Support; the
        # durable operation store needs it to exist like XDG/APPDATA elsewhere.
        (args.output / 'Library').mkdir(mode=0o700)
        (args.output / 'Library' / 'Application Support').mkdir(mode=0o700)
    argv = [str(args.binary.resolve()), '--api', connection['url']]
    conpty = None
    status = None
    if os.name == 'nt':
        spec = importlib.util.spec_from_file_location('ordinary_conpty', pathlib.Path(__file__).with_name('local-e2e-conpty.py'))
        transport = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(transport)
        if not transport.exact_helper():
            raise RuntimeError('matching pinned ConPTY helper required')
        conpty = transport.PtyProcess.spawn(argv, cwd=str(args.binary.parent), env=env,
                                            dimensions=(32, 120), backend=transport.Backend.ConPTY)
        conpty.fileobj.settimeout(.1)
    else:
        import fcntl
        import pty
        import termios
        master, slave = pty.openpty()
        fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack('HHHH', 32, 120, 0, 0))
        child = subprocess.Popen(argv, env=env, stdin=slave, stdout=slave, stderr=slave)
        os.close(slave)

    def poll():
        nonlocal status
        if conpty is not None:
            if status is None and not conpty.isalive():
                status = transport.observed_exit(conpty)
            return status
        return child.poll()

    def resize(width, height):
        if conpty is not None:
            conpty.setwinsize(height, width)
        else:
            fcntl.ioctl(master, termios.TIOCSWINSZ, struct.pack('HHHH', height, width, 0, 0))
            os.kill(child.pid, signal.SIGWINCH)

    raw = bytearray()
    screen_tail = None
    decoded = ''
    decoder = codecs.getincrementaldecoder('utf-8')('replace')
    checks = []
    selected_service = 'operator-e2e'
    viewport = (120, 32)
    failure = None
    forced = False

    def pump(seconds=.12):
        nonlocal decoded
        until = time.monotonic() + seconds
        while time.monotonic() < until:
            readable = conpty.fileobj if conpty is not None else master
            if select.select([readable], [], [], .04)[0]:
                try:
                    block = conpty.fileobj.recv(65536) if conpty is not None else os.read(master, 65536)
                except OSError as error:
                    if error.errno == errno.EIO:
                        return
                    raise
                if not block:
                    return
                raw.extend(block)
                if len(raw) > 8 * 1024 * 1024:
                    raise RuntimeError('terminal capture bound exceeded')
                decoded += decoder.decode(block)

    def text():
        return ANSI.sub('', decoded).replace('\r', '')

    stage = 'startup'

    def wait(predicate, seconds=12):
        until = time.monotonic() + seconds
        while time.monotonic() < until and poll() is None:
            pump()
            if predicate():
                return
        raise RuntimeError('form terminal expectation not observed at ' + stage)

    def capability_index(action):
        request = urllib.request.Request(connection['url'].rstrip('/') + '/api/operator/v2/services/' + selected_service + '/lifecycle-availability',
                                         headers={'x-service-lasso-admin-token': connection['token']})
        with urllib.request.urlopen(request, timeout=5) as response:
            capabilities = json.loads(response.read().decode('utf-8'))['data']['capabilities']
        for index, capability in enumerate(capabilities):
            if capability.get('id') == action:
                if not capability.get('availability', {}).get('available'):
                    raise RuntimeError(action + ' unavailable: ' + str(capability.get('availability', {}).get('reasonCode')))
                return index
        raise RuntimeError(action + ' capability missing')

    def lifecycle(action):
        nonlocal stage
        stage = 'lifecycle ' + action
        key(b'x')
        journey(5, 'lifecycle-availability', 'Start')
        index = capability_index(action)
        key(b'\x1b[H')
        for _ in range(index):
            key(b'\x1b[B')
        executions_before = execute_count()
        offset = len(decoded)
        key(b'\r')
        wait(lambda: 'Draft: ' + action in ANSI.sub('', decoded[offset:]))
        key(b'\r')
        wait(lambda: 'Confirmation phrase:' in ANSI.sub('', decoded[offset:]), 20)
        phrase = re.findall(r'Confirmation phrase: (confirm [a-z-]+ [a-f0-9]{32})', ANSI.sub('', decoded[offset:]).replace('\r', ''))[-1].strip()
        key(b'\x15')
        key(phrase.encode('utf-8'))
        key(b'\r')
        wait(lambda: action + ' succeeded/' in ANSI.sub('', decoded[offset:]), 45)
        if execute_count() != executions_before + 1:
            raise RuntimeError(action + ' was not submitted exactly once')
        checks.append({'journey': 'lifecycle', 'action': action, 'confirmedOperationReadback': True})

    def key(value):
        if conpty is not None:
            conpty.write(value.decode('utf-8'))
        else:
            os.write(master, value)
        pump()

    def observation_rows(required=False):
        deadline = time.monotonic() + .5
        while True:
            try:
                return json.loads(args.observations.read_text())
            except (OSError, ValueError):
                if not required:
                    return []
                if time.monotonic() >= deadline:
                    raise RuntimeError('Core request observation unavailable')
                time.sleep(.015)

    def execute_count():
        rows = observation_rows(required=True)
        return sum(row.get('method') == 'POST' and str(row.get('pathname', '')).endswith('/execute') for row in rows)

    def observations_count(method, resource, successful=True, required=False):
        observations = observation_rows(required=required or method != 'GET')
        return sum(row.get('method') == method and row.get('pathname') == resource
                   and (not successful or row.get('statusCode') == 200) for row in observations)

    def reads(suffix, required=False):
        resource = suffix if suffix.startswith('/') else '/services/' + selected_service + ('/' + suffix if suffix else '')
        return observations_count('GET', '/api/operator/v2' + resource, required=required)

    def journey(index, suffix, marker):
        before = reads(suffix)
        offset = len(decoded)
        key(b'\t')
        key(b'\x1b[H')
        for _ in range(index):
            key(b'\x1b[B')
        key(b'\r')
        wait(lambda: reads(suffix) > before)
        frame = redraw_with(marker)
        if 'Form: current read unavailable' in frame:
            raise RuntimeError('typed form response rejected')

    def redraw_with(marker):
        # The terminal may omit an unchanged row in an incremental render.
        # Resize and examine only bytes emitted by this complete frame.
        offset = len(decoded)
        resize(viewport[0] + 1, viewport[1])
        pump(.16)
        resize(*viewport)
        wait(lambda: marker in ANSI.sub('', decoded[offset:]))
        return ANSI.sub('', decoded[offset:])

    def run_parity():
        nonlocal selected_service, stage

        def api(resource):
            request = urllib.request.Request(connection['url'] + '/api/operator/v2' + resource,
                                             headers={'x-service-lasso-admin-token': connection['token']})
            with urllib.request.urlopen(request, timeout=5) as response:
                return json.load(response)['data']

        stage = 'select projection fixture'
        selected_service = 'operator-parity'
        wait(lambda: selected_service in text() and 'RUN UPTIME' in text())
        rows = api('/services?limit=25')['rows']
        index = next(i for i, row in enumerate(rows) if row['serviceId'] == selected_service)
        key(b'\x1b[H')
        for _ in range(index):
            key(b'\x1b[B')
        key(b'\r')
        wait(lambda: 'Service details' in text())

        journeys = [
            ('graph', 2, '/graph', 'parity-dependency -> operator-parity'),
            ('variables', 3, 'variables', 'PARITY_API_TOKEN [manifest] masked'),
            ('endpoints', 4, 'endpoints', 'Parity Web http port=43219'),
            ('health', 11, 'health-history', 'healthy Health healthy'),
            ('inbox', 13, '/inbox', 'Parity Inbox row'),
            ('queue', 14, '/queue', 'Parity Queue row'),
            ('audit', 15, '/audit', 'Parity Audit row'),
        ]
        for name, index, suffix, marker in journeys:
            stage = 'projection ' + name
            journey(index, suffix, marker)
            checks.append({'journey': name, 'realRowRendered': True})

        stage = 'projection history page'
        journey(12, 'history', 'history')
        stage = 'projection history filter GET'
        before = reads('history', required=True)
        key(b'f')
        wait(lambda: reads('history', required=True) > before)
        stage = 'projection history filtered row'
        redraw_with('setup succeeded')
        checks.append({'journey': 'history', 'realRowRendered': True})

        stage = 'favorite metadata read'
        meta_path = '/services/' + selected_service + '/meta'
        journey(6, 'meta', 'favorite=false')
        old = api(meta_path)
        resource = '/api/operator/v2' + meta_path
        before = observations_count('PATCH', resource, successful=False)
        successes = observations_count('PATCH', resource)
        stage = 'favorite draft'
        offset = len(decoded)
        key(b'\x1b[H')
        key(b'\r')
        wait(lambda: 'Draft: service_meta_patch' in ANSI.sub('', decoded[offset:]))
        key(b'\r')
        stage = 'favorite review'
        if api(meta_path) != old or observations_count('PATCH', resource, successful=False) != before:
            raise RuntimeError('Favorite write was dispatched before review confirmation')
        key(b'\r')
        stage = 'favorite PATCH'
        wait(lambda: observations_count('PATCH', resource) == successes + 1)
        current = api(meta_path)
        if (old['favorite'] or not current['favorite'] or current['sourceRevision'] == old['sourceRevision']
                or observations_count('PATCH', resource, successful=False) != before + 1):
            raise RuntimeError('Favorite compare-and-swap readback failed')
        stage = 'favorite saved row'
        redraw_with('favorite=true')
        stage = 'favorite fresh GET'
        before_refresh = reads('meta', required=True)
        key(b'r')
        wait(lambda: reads('meta', required=True) > before_refresh)
        stage = 'favorite refreshed row'
        redraw_with('favorite=true')
        if observations_count('PATCH', resource, successful=False) != before + 1:
            raise RuntimeError('Favorite refresh dispatched an additional write')
        if 'fixture-projection-private-sentinel' in text():
            raise RuntimeError('Secret value entered the terminal')
        checks.append({'journey': 'metadata', 'favoritePersisted': True, 'singlePatch': True, 'freshGet': True})

    def get_document(resource, method='GET'):
        request = urllib.request.Request(connection['url'] + resource, method=method,
                                         headers={'x-service-lasso-admin-token': connection['token']})
        with urllib.request.urlopen(request, timeout=5) as response:
            return json.load(response) if response.status != 204 else None

    def cancellation_count():
        rows = observation_rows(required=True)
        return sum(row.get('method') == 'POST' and row.get('pathname', '').endswith('/cancel') for row in rows)

    def completed_binding():
        rows = observation_rows()
        availability = '/api/operator/v2/services/' + selected_service + '/lifecycle-availability'
        return sum(row.get('pathname') == availability and row.get('statusCode') == 200
                   and following.get('pathname') == '/api/operator/v2/reconciliation-context'
                   and following.get('statusCode') == 200 for row, following in zip(rows, rows[1:]))

    def run_cancel():
        nonlocal selected_service, stage

        def select_service(service_id, from_overview=False):
            nonlocal selected_service
            if not from_overview:
                key(b'g')
            rows = get_document('/api/operator/v2/services?limit=25')['data']['rows']
            index = next(i for i, row in enumerate(rows) if row['serviceId'] == service_id)
            key(b'\x1b[H')
            for _ in range(index):
                key(b'\x1b[B')
            selected_service = service_id
            key(b'\r')
            wait(lambda: reads('') > 0)

        def frame(offset):
            return ANSI.sub('', decoded[offset:]).replace('\r', '')

        def submit(action):
            before = execute_count()
            binding_before = completed_binding()
            offset = len(decoded)
            key(b'\x1b[H')
            if action == 'update_download':
                key(b'\x1b[B')
            key(b'\r')
            wait(lambda: 'Draft: ' + action in frame(offset))
            if action == 'update_download':
                wait(lambda: completed_binding() > binding_before)
                resize(121, 32)
                pump(.16)
                resize(120, 32)
                pump()
            key(b'\r')
            wait(lambda: 'Confirmation phrase:' in frame(offset))
            phrase = re.findall(r'Confirmation phrase: (confirm [a-z-]+ [a-f0-9]{32})', frame(offset))[-1]
            key(b'\x15')
            key(phrase.encode('utf-8'))
            key(b'\r')
            label = re.compile(r'Operation ([^\s]+) ' + action + r' (?:queued|running)/')
            wait(lambda: label.search(frame(offset)) is not None)
            if execute_count() != before + 1:
                raise RuntimeError('Operation was not executed exactly once')
            return '/api/operator/v2/operations/' + label.search(frame(offset)).group(1)

        def cancellation_audit(operation_id):
            events = get_document('/api/audit?action=mcp.operation.cancellation')['events']
            return [event['reason'] for event in events if event['subject'] == operation_id]

        stage = 'select cancellation fixture'
        wait(lambda: 'operator-cancel' in text() and 'RUN UPTIME' in text())
        select_service('operator-cancel', from_overview=True)
        for number, (result, outcome) in enumerate([('requested', 'cancelled'), ('too_late', 'succeeded')], 1):
            stage = 'cancellation ' + result
            journey(10, 'update-form', 'mode: notify')
            resource = submit('update_download')
            wait(lambda: get_document('/fixture/ready')['downloadsStarted'] == number)
            running = get_document(resource)['data']['operation']
            if running['outcome'] is not None or not running['cancellationSupported']:
                raise RuntimeError('Active cancellation was not advertised')
            before = cancellation_count()
            offset = len(decoded)
            key(b'c')
            wait(lambda: 'Cancel operation?' in frame(offset))
            if cancellation_count() != before:
                raise RuntimeError('Cancellation dispatched before confirmation')
            key(b'y')
            wait(lambda: 'Cancellation ' + result in frame(offset))
            wait(lambda: 'update_download ' + outcome + '/' in frame(offset), 20)
            operation = get_document(resource)['data']['operation']
            if operation['outcome'] != outcome or operation['status'] != outcome or cancellation_count() != before + 1:
                raise RuntimeError('Cancellation readback or request count mismatch')
            audit_reason = 'operator_requested' if result == 'requested' else result
            if cancellation_audit(operation['operationId']) != [audit_reason]:
                raise RuntimeError('Cancellation audit does not match observed operation')
            checks.append({'journey': 'cancel', 'result': result, 'outcome': outcome, 'cancelPosts': 1, 'auditVerified': True})
            key(b'x')

        stage = 'cancellation not advertised'
        select_service('operator-no-cancel')
        journey(8, 'setup-form', 'Wait for the owned test gate')
        resource = submit('setup_step_run')
        wait(lambda: get_document('/fixture/ready')['setupStarted'])
        operation = get_document(resource)['data']['operation']
        if operation['outcome'] is not None or operation['cancellationSupported']:
            raise RuntimeError('Non-cancellable operation was not active')
        before = cancellation_count()
        offset = len(decoded)
        key(b'c')
        key(b'y')
        get_document('/fixture/finish-setup', method='POST')
        wait(lambda: 'setup_step_run succeeded/' in frame(offset), 20)
        if 'Cancel operation?' in frame(offset) or cancellation_count() != before or cancellation_audit(operation['operationId']):
            raise RuntimeError('Non-advertised cancellation was admitted')
        checks.append({'journey': 'cancel', 'result': 'not_advertised', 'outcome': 'succeeded', 'cancelPosts': 0, 'auditVerified': True})

    try:
        if args.mode == 'cancel':
            run_cancel()
        elif args.mode == 'parity':
            run_parity()
        else:
            wait(lambda: 'operator-e2e' in text() and ('RUN UPTIME' in text() or '> operator-e2e' in text()))
            stage = 'service details'
            key(b'\r')
            wait(lambda: 'Service details' in text())
            for width, height in [(120, 32), (80, 24)]:
                viewport = (width, height)
                stage = 'forms %dx%d' % (width, height)
                resize(*viewport)
                for name, index, suffix, marker in FORMS:
                    journey(index, suffix, marker)
                    checks.append({'journey': name, 'columns': width, 'rows': height, 'typedRead': True, 'renderedData': True})
            viewport = (120, 32)
            resize(*viewport)
            stage = 'setup operation'
            journey(8, 'setup-form', 'write-marker')
            executions_before = execute_count()
            key(b'\r')
            wait(lambda: 'Draft: setup_step_run' in text())
            key(b'\r')
            wait(lambda: 'Confirmation phrase:' in text())
            key(b'\x1b')
            if execute_count() != executions_before:
                raise RuntimeError('cancelled preview dispatched an operation')
            cancel_offset = len(decoded)
            key(b'\r')
            key(b'\r')
            wait(lambda: 'Confirmation phrase:' in ANSI.sub('', decoded[cancel_offset:]))
            phrase = re.findall(r'Confirmation phrase: (confirm [a-z-]+ [a-f0-9]{32})', text())[-1].strip()
            key(b'\x15')
            key(phrase.encode('utf-8'))
            key(b'\r')
            wait(lambda: 'setup_step_run succeeded/' in text(), 30)
            if execute_count() != executions_before + 1:
                raise RuntimeError('setup operation was not submitted exactly once')
            checks.append({'journey': 'setup', 'previewCancelled': True, 'confirmedOperationReadback': True})
            lifecycle('service_start')
            lifecycle('service_stop')
            stage = 'empty declaration'
            key(b'x')
            key(b'g')
            offset = len(decoded)
            key(b'r')
            wait(lambda: 'operator-empty' in ANSI.sub('', decoded[offset:]))
            key(b'\x1b[F')
            key(b'\r')
            selected_service = 'operator-empty'
            empty_markers = {'setup': 'no declared rows', 'declared_actions': 'no declared rows'}
            for name, index, suffix, marker in FORMS:
                journey(index, suffix, empty_markers.get(name, marker))
                checks.append({'journey': name, 'service': selected_service, 'emptyDeclaration': True, 'typedRead': True})
        key(b'q')
        until = time.monotonic() + 8
        while poll() is None and time.monotonic() < until:
            pump()
        if poll() != 0:
            raise RuntimeError('terminal exit failed')
    except BaseException as error:
        failure = str(error) if isinstance(error, RuntimeError) else type(error).__name__
        screen_tail = re.sub(r'confirm [a-z-]+ [a-f0-9]{32}', 'confirm [REDACTED]',
                             text().replace(connection['token'], '[REDACTED]'))[-2000:]
    finally:
        if poll() is None:
            forced = True
            key(b'\x03')
            until = time.monotonic() + 8
            while poll() is None and time.monotonic() < until:
                pump()
        if conpty is not None:
            if poll() is None:
                conpty.close(force=True)
            else:
                conpty.close(force=False)
            if poll() is not None and conpty._thread.is_alive():
                try:
                    conpty.pty.cancel_io()
                except Exception:
                    pass
            for socket_name in ['fileobj', '_server']:
                getattr(conpty, socket_name).close()
            conpty._thread.join(timeout=2)
            if conpty._thread.is_alive():
                failure = failure or 'ConPTY reader cleanup unresolved'
        else:
            if child.poll() is None:
                child.kill()
                child.wait()
            os.close(master)
        capture = args.output / 'terminal.private.ansi'
        capture.write_bytes(raw)
        capture.chmod(0o600)
    leaked = connection['token'].encode() in raw
    result = {'mode': args.mode, 'status': 'passed' if failure is None and not leaked and not forced else 'failed',
              'checks': checks, 'reason': failure, 'forcedCleanup': forced, 'exitCode': poll(), 'tokenLeaked': leaked,
              'failureStage': stage if failure is not None else None,
              'screenTail': screen_tail if failure is not None else None}
    (args.output / 'result.json').write_text(json.dumps(result, indent=2) + '\n')
    return 0 if result['status'] == 'passed' else 2


if __name__ == '__main__':
    raise SystemExit(main())
