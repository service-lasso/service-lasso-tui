#!/usr/bin/env python3
"""Real POSIX PTY and Windows ConPTY operator journeys."""
import argparse
import codecs
import errno
import http.server
import json
import importlib.util
import os
import pathlib
import re
import select
import shutil
import signal
import struct
import subprocess
import sys
import threading
import time
import urllib.error
import urllib.request

from local_e2e_admin import PRIVATE_CANARIES, run_admin_journey
from local_e2e_logs_pause import pause_observation, paused_frame_row, unchanged_pause

# ConPTY on hosted Windows runners renders noticeably slower than POSIX PTYs.
TEXT_SECONDS = 30 if os.name == 'nt' else 12
ANSI = re.compile(r'\x1b\[[0-?]*[ -/]*[@-~]|\x1b\][^\x07]*(?:\x07|\x1b\\)')
SGR = re.compile(rb'\x1b\[[0-9;]*m')
SERVICE_SECTION_MARKERS = {
    'Overview': '▌    o Overview',
    'Actions': '▌    a Actions',
    'Logs': '▌    l Logs',
    'Config': '▌    c Config',
    'Backups': '▌    b Backups',
    'Setup': '▌    s Setup',
    'Updates': '▌    u Updates',
    'Terminal': '▌    t Terminal',
    'Recovery': '▌    r Recovery',
    'Dependencies': '▌    d Deps',
    'Endpoints': '▌    e Endpoints',
    'Variables': '▌    v Variables',
    'Health': '▌    h Health',
    'History': '▌    i History',
    'Metadata': '▌    m Metadata',
    'Access': '▌    p Access',
    'Secrets': '▌    k Secrets',
}
JOURNEY_SECTIONS = {
    'variables': 'Variables',
    'endpoints': 'Endpoints',
    'lifecycle': 'Actions',
    'metadata': 'Metadata',
    'config': 'Config',
    'setup': 'Setup',
    'updates': 'Updates',
    'health_history': 'Health',
    'history': 'History',
    'service_access': 'Access',
    'service_secrets': 'Secrets',
}
L1_LOCATION_MARKERS = {
    'graph': ('Stack › Graph', '▌ 1 Stack', '› Graph'),
    'inbox': ('Activity › Inbox', '▌ 3 Activity', '› Inbox'),
    'queue': ('Activity › Queue', '▌ 3 Activity', '› Queue'),
    'audit': ('Activity › Audit', '▌ 3 Activity', '› Audit'),
    'catalog': ('▌ 4 Catalog',),
    'security': ('Admin › Security', '▌ 5 Admin', '› Security'),
    'mcp': ('Admin › MCP', '▌ 5 Admin', '› MCP'),
    'network': ('Admin › Network', '▌ 5 Admin', '› Network'),
    'installed': ('Admin › Installed', '▌ 5 Admin', '› Installed'),
    'routes': ('Admin › Routes', '▌ 5 Admin', '› Routes'),
    'telemetry': ('Admin › Telemetry', '▌ 5 Admin', '› Telemetry'),
    'secrets_broker': ('Admin › Secrets Broker', '▌ 5 Admin', '› Secrets'),
    'register': ('Admin › Register', '▌ 5 Admin', '› Register'),
    'instances': ('▌ 6 Instances',),
    'fleet': ('▌ 2 Fleet',),
}


def service_title_marker(service):
    return '┬─ ● ' + service + ' '


def service_section_marker(section):
    return SERVICE_SECTION_MARKERS[section]


def service_screen_markers(service, section):
    return (service_title_marker(service), service_section_marker(section))


def logs_viewer_ready(frame, service):
    """Help exposes the enabled binding omitted by the compact L2 footer."""
    breadcrumb = 'L2 · Stack > ' + service + ' > Logs'
    return (all(marker in frame for marker in ('Keyboard help', breadcrumb, 'View: logs'))
            and any('Enter focus viewer' in line and '[unavailable:' not in line
                    for line in frame.splitlines())
            and 'L3 · Logs viewer' not in frame)


# In the narrower service content pane Core operation text may wrap after the
# operation id or action. A wrapped continuation can start after the frame
# border and the next rail label; keep the exact id, action and status.
OPERATION_WRAP = (r'(?:[ \t]*(?:[│|][ \t]*)?\n[ \t]*'
                  r'(?:[│|][^│|\n]*[│|][ \t]*|[│|][ \t]*)?|[ \t│|]+)')


def operation_pattern(action, statuses):
    return (r'Operation[ \t]+([A-Za-z0-9_-]+)' + OPERATION_WRAP + re.escape(action)
            + OPERATION_WRAP + r'(' + statuses + r')/')


def wrapped_text_pattern(value):
    options = [re.escape(value)]
    for split in range(1, len(value)):
        options.append(re.escape(value[:split]) + r'[^\n]*\n[^\n]*' + re.escape(value[split:]))
    return re.compile('|'.join(options))


DRAFT_STATUS = re.compile(
    r'\b(?:Editing(?=\s|$)|Review configuration changes|Review removal|Run declared action|'
    r'Run setup step|Edit metadata|(?:Start|Stop|Restart|Reload) service|Install|Configure|'
    r'Check updates|Download update|update install|inbox mark read|inbox set visibility|'
    r'queue defer|queue acknowledge|queue plan execute|runtime start all|runtime stop all|'
    r'runtime reload|runtime set autostart|service recovery doctor|service registration)\b')


def draft_status_label(action, detail=''):
    labels = {
        'config_patch': 'Editing configuration',
        'setup_step_run': 'Editing setup step',
        'service_remove_retain_data': 'Review removal',
        'declared_action_run': 'Run declared action',
        'service_meta_patch': 'Edit metadata',
        'update_check': 'Check updates',
        'update_download': 'Download update',
        'inbox_mark_read': 'inbox mark read',
        'inbox_set_visibility': 'inbox set visibility',
        'queue_defer': 'queue defer',
        'queue_acknowledge': 'queue acknowledge',
        'queue_plan_execute': 'queue plan execute',
        'runtime_start_all': 'runtime start all',
        'runtime_stop_all': 'runtime stop all',
        'runtime_reload': 'runtime reload',
        'runtime_set_autostart': 'runtime set autostart',
        'service_recovery_doctor': 'service recovery doctor',
    }
    label = labels.get(action, action.replace('_', ' '))
    if action == 'config_patch' and detail:
        return 'Editing ' + detail
    if detail:
        return label + ' ' + detail
    return label


def graph_dependency_rendered(frame, dependency, consumer):
    """The dependency is indented under its consumer and rendered before it."""
    found = {}
    for index, original in enumerate(ANSI.sub('', frame).splitlines()):
        content = original
        if content.startswith(('│', '|')):
            border = '│' if content.startswith('│') else '|'
            parts = content.split(border)
            if len(parts) >= 3:
                content = parts[-2]
        line = content[2:]
        for service in (dependency, consumer):
            match = re.match(r'^( *)(?:[●○?]) ' + re.escape(service) + r'(?: |$)', line)
            if match:
                found.setdefault(service, []).append((index, len(match.group(1))))
    return any(di < ci and depth > parent_depth
               for di, depth in found.get(dependency, [])
               for ci, parent_depth in found.get(consumer, []))


CONFIG_COLUMNS = re.compile(r'enabled\s+true\s+(?:boolean\s+)?available')
FORMS = [('config', 'config-form', CONFIG_COLUMNS),
         ('setup', 'setup-form', 'write-marker'),
         ('declared_actions', 'action-form', 'inspect-marker'),
         ('updates', 'update-form', re.compile(r'Mode\s+disabled\b')),
         ('removal', 'removal-form', 'userdata: retain')]


class TerminalFrameCache:
    """One exact composed frame; unchanged stream/viewport polls do no replay."""
    def __init__(self, renderer_path):
        self.renderer_path = renderer_path
        self.renderer = None
        self.key = None
        self.source = None
        self.frame = None

    def read(self, decoded, viewport):
        key = (len(decoded), viewport)
        if key == self.key and decoded == self.source:
            return self.frame
        if self.renderer is None:
            spec = importlib.util.spec_from_file_location('ordinary_terminal_frame', self.renderer_path)
            self.renderer = importlib.util.module_from_spec(spec)
            spec.loader.exec_module(self.renderer)
        self.renderer.COLS, self.renderer.ROWS = viewport
        # Recompose on resize or replacement. Resume at the last complete
        # instruction on append, even when the previous read ended mid-CSI.
        if self.key is None or self.key[1] != viewport or not decoded.startswith(self.source):
            self.screen = self.renderer.blank()
            self.cursor = (0, 0, None, None)
            self.consumed = 0
        screen = self.screen
        row, col, fg, bg = self.cursor
        row, col, fg, bg, count = self.renderer.apply_chunk(
            screen, row, col, decoded[self.consumed:].encode('utf-8'), fg, bg, report_consumed=True)
        self.cursor = (row, col, fg, bg)
        self.consumed += count
        frame = '\n'.join(''.join(cell[0] for cell in row) for row in screen)
        self.key, self.source, self.frame = key, decoded, frame
        return frame


def preview_read_observation(rows, before_sequence, service, action, start_ms, elapsed_ms):
    """Finite completed-response observations; never request/credential bytes."""
    result = {'action': action if action in ('service_start', 'service_stop', 'service_restart', 'service_reload') else 'unknown',
              'startedAtMS': start_ms, 'elapsedMS': elapsed_ms,
              'snapshotAvailable': rows is not None, 'completedResponses': {'context': {}, 'preview': {}}, 'lastCompleted': []}
    if rows is None:
        return result
    for row in rows:
        sequence = row.get('sequence')
        if type(sequence) is not int or sequence <= before_sequence:
            continue
        route = None
        if row.get('method') == 'GET' and row.get('pathname') == '/api/operator/v2/reconciliation-context':
            route = 'context'
        elif row.get('method') == 'POST' and row.get('pathname') == '/api/operator/v2/services/' + service + '/preview':
            route = 'preview'
        if route is None:
            continue
        status = row.get('statusCode')
        status = status if type(status) is int and 100 <= status <= 599 else None
        label = str(status) if status is not None else 'unknown'
        counts = result['completedResponses'][route]
        counts[label] = counts.get(label, 0) + 1
        result['lastCompleted'].append({'route': route, 'sequence': sequence, 'status': status})
    result['lastCompleted'] = result['lastCompleted'][-8:]
    return result


def current_stack_frame(frame, service=None, columns=None):
    # HTTP completion precedes Metadata/context admission and the table redraw.
    # Only the composed current Stack table can receive Home/Down/Enter safely.
    if ('Stack › Services' not in frame or '● live' not in frame or
            'Command palette' in frame or 'Loading' in frame or 'Read failed' in frame or
            'Connecting to Core' in frame or 'Retrying every 2s' in frame or
            '× offline' in frame or '◌ Connecting' in frame or
            re.search(r'\b\d+ services?\b', frame) is None or
            not all(label in frame for label in ('NAME', 'STATE', 'UPTIME', 'PORT'))):
        return False
    if service is None:
        return True
    titles = re.findall(r'Inspector [·.] ([^\s·─│|]+)', frame)
    if not titles or any(title != service for title in titles):
        return False
    lines = frame.splitlines()
    separator = next((index for index, line in enumerate(lines) if 'Inspector ' in line and (' · ' in line or ' . ' in line)), -1)
    if separator < 0:
        return False
    for line in lines[:separator]:
        for match in re.finditer(r'(?:^|[│|])\s*(?:★\s*)?(\S+)', line):
            visible = match.group(1)
            if visible == service:
                return True
            for marker in ('…', '...'):
                if visible.endswith(marker):
                    prefix = visible[:-len(marker)]
                    if prefix and service.startswith(prefix):
                        return True
    return False

def is_colour_sgr(sequence):
    body = sequence[2:-1]
    codes = [part for part in body.split(b';') if part]
    if b'38' in codes or b'48' in codes:
        return True
    for part in codes:
        try:
            value = int(part)
        except ValueError:
            continue
        if 30 <= value <= 37 or 40 <= value <= 47 or 90 <= value <= 97 or 100 <= value <= 107:
            return True
    return False


def colour_sequences(raw):
    return {match.group(0) for match in SGR.finditer(raw) if is_colour_sgr(match.group(0))}


def start_loopback_relay(target):
    counts = {'discovery': 0}
    target = target.rstrip('/')

    class Handler(http.server.BaseHTTPRequestHandler):
        def log_message(self, *_args):
            pass

        def forward(self):
            length = int(self.headers.get('content-length') or 0)
            body = self.rfile.read(length) if length else None
            headers = {name: value for name, value in self.headers.items()
                       if name.lower() not in ('host', 'content-length', 'connection')}
            request = urllib.request.Request(target + self.path, data=body, method=self.command, headers=headers)
            try:
                with urllib.request.urlopen(request, timeout=15) as response:
                    data, status, response_headers = response.read(), response.status, response.headers
            except urllib.error.HTTPError as error:
                data, status, response_headers = error.read(), error.code, error.headers
            if self.command == 'GET' and self.path.startswith('/api/operator/v2/discovery'):
                counts['discovery'] += 1
            self.send_response(status)
            for name, value in response_headers.items():
                if name.lower() not in ('content-length', 'transfer-encoding', 'connection'):
                    self.send_header(name, value)
            self.send_header('content-length', str(len(data)))
            self.end_headers()
            self.wfile.write(data)

        def do_GET(self):
            self.forward()

        def do_POST(self):
            self.forward()

        def do_PATCH(self):
            self.forward()

    server = http.server.ThreadingHTTPServer(('127.0.0.1', 0), Handler)
    thread = threading.Thread(target=server.serve_forever, daemon=True)
    thread.start()

    def close():
        server.shutdown()
        server.server_close()
        thread.join(timeout=5)

    return {'url': 'http://127.0.0.1:%d' % server.server_address[1], 'counts': counts, 'close': close}


def type_defer_timestamp(value, key, redraw_with):
    # Global ':' must be quoted even when ConPTY decodes it separately.
    parts = value.split(':')
    key(parts[0].encode('utf-8'))
    for part in parts[1:]:
        key(b'\x16')
        key(b':')
        key(part.encode('utf-8'))
    redraw_with('queue defer', value + '▏')


def type_queue_confirmation(phrase, key, redraw_with):
    parts = phrase.split('q')
    key(parts[0].encode('utf-8'))
    for part in parts[1:]:
        key(b'\x16')
        key(b'q')
        key(part.encode('utf-8'))
    redraw_with(phrase + '▏')


def lifecycle_phrase(frame, action):
    """A PTY read can end between the preview label and its generated phrase."""
    prefix = 'confirm ' + action.replace('_', '-') + ' '
    pattern = r'Confirmation phrase:(?:[\s│|]+|[^\n]*\n[^\n]*?)(' + re.escape(prefix) + r'[a-f0-9]{32})(?![a-f0-9])'
    match = re.search(pattern, frame)
    return match.group(1) if match else None


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--binary', required=True, type=pathlib.Path)
    parser.add_argument('--connection-file', required=True, type=pathlib.Path)
    parser.add_argument('--output', required=True, type=pathlib.Path)
    parser.add_argument('--mode', choices=['forms', 'shipped', 'cancel', 'parity', 'fleet', 'admin', 'terminal', 'denial'], required=True)
    parser.add_argument('--observations', required=True, type=pathlib.Path)
    parser.add_argument('--admin-identity', type=pathlib.Path)
    parser.add_argument('--fleet-order', type=pathlib.Path)
    parser.add_argument('--fleet-doctor', type=pathlib.Path)
    parser.add_argument('--fleet-executable', type=pathlib.Path)
    parser.add_argument('--private-session-file', type=pathlib.Path)
    parser.add_argument('--terminal-generation')
    parser.add_argument('--terminal-echo-log', type=pathlib.Path)
    args = parser.parse_args()
    if (args.mode == 'admin') != (args.admin_identity is not None):
        parser.error('an owned Admin identity control file is required for the Admin proof')
    if args.mode == 'fleet' and not all((args.fleet_order, args.fleet_doctor, args.fleet_executable)):
        parser.error('fleet process evidence paths are required')
    if args.mode == 'terminal' and (not args.terminal_generation or not args.terminal_echo_log):
        parser.error('an owned Core terminal generation and Echo log are required')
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
    child_credential = connection['token']
    if args.private_session_file:
        if args.mode != 'fleet':
            parser.error('a private session file is supported for the fleet proof')
        child_credential = args.private_session_file.read_text().strip()
        if re.fullmatch(r'[A-Za-z0-9_-]{43}', child_credential) is None or child_credential == connection['token']:
            raise RuntimeError('Expected a distinct private Core launcher session')
        env['SERVICE_LASSO_API_TOKEN'] = child_credential
    local_launcher = False
    if args.mode == 'terminal' and sys.platform.startswith('linux'):
        child_credential = os.environ.pop('TUI_E2E_TERMINAL_LAUNCHER', '')
        if re.fullmatch(r'[A-Za-z0-9_-]{43}', child_credential) is None or child_credential == connection['token']:
            raise RuntimeError('Expected a distinct private Core launcher session')
        env['SERVICE_LASSO_API_TOKEN'] = child_credential
        local_launcher = True
    argv = [str(args.binary.resolve()), '--api', connection['url']]
    shipped = {}
    if args.mode == 'shipped':
        shipped['relay2'] = start_loopback_relay(connection['url'])
        shipped['relay3'] = start_loopback_relay(connection['url'])
        shipped['connections'] = args.output / 'shipped-connections.private.json'
        shipped['connections'].write_text(json.dumps({
            'defaultProfile': 'primary',
            'profiles': {
                'primary': {'url': connection['url'], 'tokenEnv': 'SERVICE_LASSO_API_TOKEN'},
                'same-origin': {'url': connection['url'], 'tokenEnv': 'SERVICE_LASSO_API_TOKEN'},
                'distinct': {'url': shipped['relay2']['url'], 'tokenEnv': 'SERVICE_LASSO_API_TOKEN'},
                'amb-a': {'url': shipped['relay3']['url'], 'tokenEnv': 'SERVICE_LASSO_API_TOKEN'},
                'amb-b': {'url': shipped['relay3']['url'], 'tokenEnv': 'SERVICE_LASSO_API_TOKEN'},
            },
        }, indent=2) + '\n')
        shipped['connections'].chmod(0o600)
        argv.extend(['--connections', str(shipped['connections']), '--profile', 'primary'])
    if args.mode == 'denial':
        # Guarded OAuth identity (service-lasso/service-lasso#2138): a real Core-verified
        # low-privilege bearer token, admitted through a metadata-only oauth-bearer profile.
        if connection.get('authMode') != 'oauth-bearer' or connection.get('scopes') != ['service-lasso:read']:
            parser.error('the permission-denial proof requires the guarded read-only OAuth identity')
        denial_connections = args.output / 'denial-connections.private.json'
        denial_connections.write_text(json.dumps({'defaultProfile': 'guarded', 'profiles': {'guarded': {
            'url': connection['url'], 'tokenEnv': 'SERVICE_LASSO_API_TOKEN', 'authMode': 'oauth-bearer',
            'scopes': connection['scopes']}}}, indent=2) + '\n')
        denial_connections.chmod(0o600)
        argv = [str(args.binary.resolve()), '--connections', str(denial_connections), '--profile', 'guarded']
    conpty = child = transport = master = status = None

    def launch_terminal():
        nonlocal conpty, child, transport, master, status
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
            try:
                fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack('HHHH', 32, 120, 0, 0))
                child = subprocess.Popen(argv, env=env, stdin=slave, stdout=slave, stderr=slave)
            finally:
                os.close(slave)

    launch_terminal()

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
            import fcntl
            import termios
            fcntl.ioctl(master, termios.TIOCSWINSZ, struct.pack('HHHH', height, width, 0, 0))
            os.kill(child.pid, signal.SIGWINCH)

    raw = bytearray()
    screen_tail = None
    screen_frame = None
    decoded = ''
    decoder = codecs.getincrementaldecoder('utf-8')('replace')
    checks = []
    preview_observations = []
    mode_started = time.monotonic()
    selected_service = 'operator-e2e'
    viewport = (120, 32)
    failure = None
    forced = False
    logs_started = False
    logs_service = 'operator-logs'
    logs_pause_observation = None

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

    frame_cache = TerminalFrameCache(pathlib.Path(__file__).with_name('render-terminal-video.py'))

    def terminal_frame():
        # The composed cells are identical until stream bytes or dimensions
        # change; retain one frame instead of replaying megabytes per poll.
        return frame_cache.read(decoded, viewport)

    def frame_contains(*markers):
        frame = terminal_frame()
        return all(marker.search(frame) is not None if isinstance(marker, re.Pattern) else marker in frame for marker in markers)

    def text():
        return ANSI.sub('', decoded).replace('\r', '')

    stage = 'startup'

    def wait(predicate, seconds=12):
        until = time.monotonic() + seconds
        while time.monotonic() < until and poll() is None:
            pump()
            result = predicate()
            if result:
                return result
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
        stage = 'lifecycle ' + action + ': return from result'
        key(b'x')
        action_label = {'service_start': 'Start', 'service_stop': 'Stop', 'service_restart': 'Restart', 'service_reload': 'Reload'}[action]
        available_label = re.compile(re.escape(action_label) + r'\s+available\b')
        l3_task = (service_title_marker(selected_service), 'L3 · ' + action_label + ' service')
        stage = 'lifecycle ' + action + ': Actions readiness'
        journey('lifecycle', 'lifecycle-availability', available_label, composed=True)
        capability_index(action)
        executions_before = execute_count()
        action_key = {'service_start': b'S', 'service_stop': b'X', 'service_restart': b'R', 'service_reload': b'L'}[action]
        stage = 'lifecycle ' + action + ': first preview'
        before_sequence = max((row.get('sequence', 0) for row in observation_rows(required=True)), default=0)
        started = time.monotonic()
        try:
            key(action_key)
            wait(lambda: frame_contains(*l3_task, 'Confirmation phrase:'), 20)
        finally:
            completed = None
            try:
                completed = observation_rows(required=True)
            except RuntimeError:
                pass  # Preserve the actual preview failure, not a diagnostic read failure.
            preview_observations.append(preview_read_observation(completed, before_sequence, selected_service, action,
                round((started - mode_started) * 1000), round((time.monotonic() - started) * 1000)))
        availability_before = reads('lifecycle-availability')
        stage = 'lifecycle ' + action + ': decline availability read'
        key(b'\x1b')
        wait(lambda: reads('lifecycle-availability') > availability_before)
        stage = 'lifecycle ' + action + ': declined Actions frame'
        wait(lambda: frame_contains(*service_screen_markers(selected_service, 'Actions'), available_label))
        if execute_count() != executions_before:
            raise RuntimeError(action + ' executed a declined preview')
        stage = 'lifecycle ' + action + ': second preview'
        key(action_key)
        def ready_phrase():
            if frame_contains(*l3_task):
                return lifecycle_phrase(terminal_frame(), action)

        phrase = wait(ready_phrase, 20)
        key(b'\x15')
        key(phrase.encode('utf-8'))
        key(b'\r')
        stage = 'lifecycle ' + action + ': composed durable readback'
        wait(lambda: action + ' succeeded/' in terminal_frame(), 45)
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

    def navigate(name, destination=None):
        offset = len(decoded)
        key(b':')
        wait(lambda: 'Command palette' in ANSI.sub('', decoded[offset:]))
        query = name.replace('q', 'Q')
        key(query.encode('ascii'))
        redraw_with('> ' + query + '▏', destination or '> L')
        key(b'\r')

    def journey(name, suffix, marker, composed=False):
        before = reads(suffix)
        offset = len(decoded)
        # Navigate by stable journey identity, independent of the retired global
        # view list and its ordering. The palette retains journey-name aliases.
        section_keys = {'variables': b'v', 'endpoints': b'e', 'lifecycle': b'a',
                        'metadata': b'm', 'config': b'c', 'setup': b's',
                        'updates': b'u',
                        'health_history': b'h', 'history': b'i', 'service_access': b'p', 'service_secrets': b'k'}
        if name in section_keys:
            # Cross-domain return is explicit; the actual section is selected
            # through the new level-scoped L2 key after its read has settled.
            overview = service_screen_markers(selected_service, 'Overview')
            detail_before = reads('')
            navigate(selected_service, '> L2 · Stack > ' + selected_service + ' > Overview')
            wait(lambda: reads('') > detail_before)
            if composed:
                wait(lambda: frame_contains(*overview))
            else:
                redraw_with(*overview)
            key(section_keys[name])
        else:
            navigate(name)
        wait(lambda: reads(suffix) > before)
        if name == 'audit':
            # Traverse admitted rows; continue only when the terminal discloses
            # Core's actual next cursor. Fixture activity can move the seeded
            # record beyond the first viewport/page.
            key(b'\x1b[H')
            for page in range(8):
                for row in range(26):
                    frame = redraw_with('Activity › Audit', '▌ 3 Activity', '› Audit')
                    if marker in frame:
                        return
                    if 'Loading...' in frame:
                        pump(.25)
                        continue
                    key(b'\x1b[B')
                key(b'\x1b[F')
                frame = redraw_with('Activity › Audit', '▌ 3 Activity', '› Audit')
                if marker in frame:
                    return
                if 'More rows: n.' not in frame and 'n next page' not in frame:
                    break
                audit_before = reads('/audit', required=True)
                key(b'n')
                wait(lambda: reads('/audit', required=True) > audit_before)
            raise RuntimeError('seeded Audit row not rendered after bounded admitted scrolling/paging')
        section_markers = service_screen_markers(selected_service, JOURNEY_SECTIONS[name]) if name in section_keys else ()
        location_markers = () if name in section_keys else L1_LOCATION_MARKERS.get(name, ())
        if composed:
            wait(lambda: frame_contains(*section_markers, marker))
            frame = terminal_frame()
        else:
            config_markers = ("NAME", "VALUE", "TYPE", "STATE") if viewport[0] >= 100 else ("NAME", "VALUE", "STATE")
            frame = redraw_with(*config_markers, marker, *section_markers, *location_markers) if name == "config" else redraw_with(marker, *section_markers, *location_markers)
        if 'Form: current read unavailable' in frame:
            raise RuntimeError('typed form response rejected')

    def observed(predicate, seconds):
        # Non-failing wait: the caller decides how to recover before asserting.
        until = time.monotonic() + seconds
        while time.monotonic() < until and poll() is None:
            pump()
            if predicate():
                return True
        return predicate()

    def redraw_with(*markers, seconds=12):
        # The terminal may omit an unchanged row in an incremental render.
        # Resize and examine only bytes emitted by this complete frame.
        offset = len(decoded)
        resize(viewport[0] + 1, viewport[1])
        pump(.16)
        resize(*viewport)

        def frame():
            return ANSI.sub('', decoded[offset:])

        def visible():
            view = frame()
            return all(marker.search(view) is not None if isinstance(marker, re.Pattern) else marker in view for marker in markers)

        wait(visible, seconds)
        return frame()

    def run_admin():
        nonlocal stage, viewport

        def set_stage(value):
            nonlocal stage
            stage = value
            print('admin stage: ' + value, file=sys.stderr, flush=True)

        def set_viewport(width, height):
            nonlocal viewport
            if (width, height) != viewport:
                viewport = (width, height)
                resize(*viewport)
                pump()

        try:
            run_admin_journey(mode_file=args.admin_identity, key=key, wait=wait, text=text,
                              redraw_with=redraw_with, set_stage=set_stage, set_viewport=set_viewport,
                              observations=observation_rows, checks=checks)
        except BaseException:
            print('admin failed at: ' + stage, file=sys.stderr, flush=True)
            raise

    def run_parity():
        nonlocal selected_service, stage

        def api(resource):
            request = urllib.request.Request(connection['url'] + '/api/operator/v2' + resource,
                                             headers={'x-service-lasso-admin-token': connection['token']})
            with urllib.request.urlopen(request, timeout=5) as response:
                return json.load(response)['data']

        stage = 'select projection fixture'
        selected_service = 'operator-parity'
        wait(lambda: current_stack_frame(terminal_frame()) and selected_service in terminal_frame())
        rows = api('/services?limit=25')['rows']
        index = next(i for i, row in enumerate(rows) if row['serviceId'] == selected_service)
        key(b'\x1b[H')
        for _ in range(index):
            key(b'\x1b[B')
        key(b'\r')
        wait(lambda: frame_contains(*service_screen_markers(selected_service, 'Overview')))

        journeys = [
            ('graph', '/graph', 'Dependency order (derived from admitted edges)'),
            ('variables', 'variables', re.compile(r'PARITY_API_TOKEN\s+manifest\s+·\s+masked\b')),
            ('service_access', '/security', 'Runtime permissions'),
            ('endpoints', 'endpoints', re.compile(r'Parity Web\s+http\s+·\s+43219\b')),
            ('health_history', 'health-history', 'healthy · Health healthy'),
            ('inbox', '/inbox', 'Parity Inbox row'),
            ('queue', '/queue', 'Parity Queue row'),
            ('audit', '/audit', 'Parity Audit row'),
        ]
        for name, suffix, marker in journeys:
            stage = 'projection ' + name
            journey(name, suffix, marker)
            if name == 'graph':
                frame = redraw_with(marker, 'parity-dependency', 'operator-parity')
                graph = api('/graph?limit=10')
                edges = [edge for group in graph['rows'] for edge in group['edges']]
                if not any(edge['fromServiceId'] == 'parity-dependency' and edge['toServiceId'] == 'operator-parity' for edge in edges):
                    raise RuntimeError('exact dependency direction not admitted by Core graph')
                if not graph_dependency_rendered(frame, 'parity-dependency', 'operator-parity'):
                    raise RuntimeError('exact admitted dependency direction not rendered in tree')
                checks.append({'journey': name, 'realRowRendered': True, 'coreEdgeAdmitted': True, 'treeDirectionRendered': True})
            else:
                checks.append({'journey': 'health' if name == 'health_history' else name, 'realRowRendered': True})

        stage = 'variable copy refusal'
        journey('variables', 'variables', re.compile(r'PARITY_API_TOKEN\s+manifest\s+·\s+masked\b'))
        key(b'\x1b[H')
        key(b'y')
        redraw_with('Copy refused:')
        checks.append({'journey': 'variables-copy', 'refusedWithoutPublicValue': True})

        stage = 'service Secrets honest unavailable source'
        # Stock fixture has no running Broker; do not count absence as inventory.
        navigate('service_secrets', '> L2 · Stack > ' + selected_service + ' > Secrets')
        wait(lambda: frame_contains(*service_screen_markers(selected_service, 'Secrets')))
        wait(lambda: 'Core Secrets Broker source unavailable' in text())
        checks.append({'journey': 'service-secrets', 'stockSourceUnavailable': True})

        stage = 'projection history page'
        journey('history', 'history', service_section_marker('History'))
        stage = 'projection history filter GET'
        before = reads('history', required=True)
        key(b'f')
        wait(lambda: reads('history', required=True) > before)
        stage = 'projection history filtered row'
        redraw_with('setup · succeeded')
        checks.append({'journey': 'history', 'realRowRendered': True})

        stage = 'favorite metadata read'
        meta_path = '/services/' + selected_service + '/meta'
        journey('metadata', 'meta', re.compile(r'Favorite\s+false\b'))
        old = api(meta_path)
        resource = '/api/operator/v2' + meta_path
        before = observations_count('PATCH', resource, successful=False)
        successes = observations_count('PATCH', resource)
        stage = 'favorite draft'
        offset = len(decoded)
        key(b'\x1b[H')
        key(b'\r')
        wait(lambda: draft_status_label('service_meta_patch') in ANSI.sub('', decoded[offset:]))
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
        favorite_true = re.compile(r'(?:Favorite\s+true\b|favorite=true\b)')
        stage = 'favorite saved row'
        favorite_view = redraw_with(*service_screen_markers(selected_service, 'Metadata'), favorite_true)
        if 'L3 · ' in favorite_view:
            key(b'\x1b')
            redraw_with(*service_screen_markers(selected_service, 'Metadata'), re.compile(r'Favorite\s+true\b'))
        stage = 'favorite fresh GET'
        before_refresh = reads('meta', required=True)
        key(b'\x1b[15~')
        wait(lambda: reads('meta', required=True) > before_refresh)
        stage = 'favorite refreshed row'
        redraw_with(*service_screen_markers(selected_service, 'Metadata'), favorite_true)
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

    def request_json(resource, method='GET', body=None):
        headers = {'x-service-lasso-admin-token': connection['token']}
        data = None
        if body is not None:
            data = json.dumps(body).encode('utf-8')
            headers['content-type'] = 'application/json'
        request = urllib.request.Request(connection['url'] + resource, data=data, method=method, headers=headers)
        with urllib.request.urlopen(request, timeout=10) as response:
            return json.load(response) if response.status != 204 else None

    def service_action(service, action):
        request = urllib.request.Request(connection['url'] + '/api/services/' + service + '/' + action,
                                         method='POST', data=b'{"confirm":true}',
                                         headers={'x-service-lasso-admin-token': connection['token'],
                                                  'content-type': 'application/json'})
        with urllib.request.urlopen(request, timeout=15) as response:
            result = json.load(response)
        if result.get('ok') is not True:
            raise RuntimeError('owned logs fixture ' + action + ' failed')

    def route_status(resource, method='POST', body=None):
        request = urllib.request.Request(connection['url'] + resource, method=method,
                                         data=body,
                                         headers={'x-service-lasso-admin-token': connection['token'],
                                                  'content-type': 'application/json'})
        try:
            with urllib.request.urlopen(request, timeout=10) as response:
                return response.status
        except urllib.error.HTTPError as error:
            return error.code

    def shipped_core_revision():
        try:
            value = json.loads((args.observations.parent / 'receipt.json').read_text()).get('coreRevision')
        except (OSError, ValueError):
            return 'selected Core'
        return value if isinstance(value, str) and re.fullmatch(r'[a-f0-9]{40}', value) else 'selected Core'

    def write_private(path, value):
        path.parent.mkdir(mode=0o700, parents=True, exist_ok=True)
        path.write_text(value)
        path.chmod(0o600)

    def seed_inbox_queue(service_id):
        now = time.strftime('%Y-%m-%dT%H:%M:%S.000Z', time.gmtime())
        state = args.observations.parent / 'workspace' / '.state'
        write_private(state / 'operator-inbox.json', json.dumps({
            'updatedAt': now,
            'items': [{
                'id': 'inbox-shipped-fixture', 'dedupeKey': 'shipped-inbox-fixture',
                'title': 'Shipped inbox row', 'summary': 'Owned shipped-path inbox fixture',
                'type': 'service', 'source': 'service', 'severity': 'warning',
                'state': 'unread', 'visibility': 'visible', 'createdAt': now, 'updatedAt': now,
                'readAt': None, 'hiddenAt': None,
                'relatedTarget': {'serviceId': service_id}, 'action': None,
            }],
        }, indent=2) + '\n')
        write_private(state / 'operator-actions.json', json.dumps({
            'updatedAt': now,
            'items': [{
                'id': 'queue-shipped-fixture', 'dedupeKey': 'shipped-queue-fixture',
                'status': 'open', 'severity': 'warning',
                'source': {'kind': 'failed_check', 'serviceId': service_id, 'reference': None},
                'title': 'Shipped queue row', 'summary': 'Owned shipped-path queue fixture',
                'evidence': [], 'createdAt': now, 'updatedAt': now,
                'firstSeenAt': now, 'lastSeenAt': now,
                'acknowledgedAt': None, 'deferredUntil': None, 'reopenedAt': None,
            }],
            'acknowledgementHistory': [],
        }, indent=2) + '\n')

    def seed_queue_plan_row(service_id, kind):
        now = time.strftime('%Y-%m-%dT%H:%M:%S.000Z', time.gmtime())
        path = args.observations.parent / 'workspace' / '.state' / 'operator-actions.json'
        store = json.loads(path.read_text())
        store['updatedAt'] = now
        store['items'].append({
            'id': 'queue-plan-shipped-fixture', 'dedupeKey': 'shipped-queue-plan-fixture',
            'status': 'open', 'severity': 'warning',
            'source': {'kind': kind, 'serviceId': service_id, 'reference': None},
            'title': 'Shipped queue plan row', 'summary': 'Owned shipped-path queue plan fixture',
            'evidence': [], 'createdAt': now, 'updatedAt': now,
            'firstSeenAt': now, 'lastSeenAt': now,
            'acknowledgedAt': None, 'deferredUntil': None, 'reopenedAt': None,
        })
        write_private(path, json.dumps(store, indent=2) + '\n')

    def seed_instances(rows):
        registry_path = args.observations.parent / 'registry' / 'instances.json'
        try:
            registry = json.loads(registry_path.read_text())
        except (OSError, ValueError):
            registry = {'instances': []}
        backend_root = args.observations.parent
        now = time.strftime('%Y-%m-%dT%H:%M:%S.000Z', time.gmtime())
        for instance_id, url in rows:
            registry['instances'] = [row for row in registry.get('instances', [])
                                     if row.get('instanceId') != instance_id]
            registry['instances'].append({
                'instanceId': instance_id,
                'generationId': 'shipped-generation-' + instance_id,
                'servicesRoot': str(backend_root / 'services'),
                'workspaceRoot': str(backend_root / 'workspace'),
                'runtimeRoot': str(backend_root),
                'pid': os.getpid(),
                'apiPort': int(url.rsplit(':', 1)[1]),
                'apiUrl': url,
                'advertisedUrls': [url],
                'startedAt': now,
                'updatedAt': now,
                'heartbeatAt': now,
                'leaseTtlMs': 45000,
                'leaseExpiresAt': now,
                'version': 'shipped-fixture',
                'phase': 'stopped',
                'source': {'branch': None, 'commit': None},
                'status': 'stale',
                'statusReason': 'stopped',
                'staleReason': 'stopped',
            })
        registry_path.write_text(json.dumps(registry, indent=2) + '\n')

    def seed_secrets_broker():
        token = 'shipped-broker-private-token'
        canary = 'BROKER_PRIVATE_VALUE_SENTINEL'
        response_body = {
            'outcome': 'ready',
            'results': [{'ref': 'service/example/password', 'sourceId': 'local-store',
                         'state': 'present', 'value': canary,
                         'metadata': {'hash': 'PRIVATE-HASH', 'prefix': 'PRIVATE-PREFIX'}}],
        }

        class Handler(http.server.BaseHTTPRequestHandler):
            def log_message(self, *_args):
                pass

            def do_GET(self):
                if self.path.split('?', 1)[0] != '/v1/management/secrets':
                    self.send_response(404)
                    self.end_headers()
                    return
                if self.headers.get('authorization') != 'Bearer ' + token:
                    self.send_response(401)
                    self.end_headers()
                    return
                body = json.dumps(response_body).encode('utf-8')
                self.send_response(200)
                self.send_header('content-type', 'application/json')
                self.send_header('content-length', str(len(body)))
                self.end_headers()
                self.wfile.write(body)

        server = http.server.ThreadingHTTPServer(('127.0.0.1', 0), Handler)
        thread = threading.Thread(target=server.serve_forever, daemon=True)
        thread.start()
        port = server.server_address[1]
        service_root = args.observations.parent / 'services' / '@secretsbroker'
        write_private(service_root / 'service.json', json.dumps({
            'id': '@secretsbroker', 'name': 'Fixture Broker',
            'description': 'Owned shipped-path broker inventory fixture',
            'executable': sys.executable, 'args': ['-c', 'import time; time.sleep(3600)'],
            'enabled': True, 'autostart': False, 'healthcheck': {'type': 'process'},
            'ports': {'service': port},
        }, indent=2) + '\n')
        write_private(service_root / '.state' / 'broker' / 'operator.json', json.dumps({
            'version': 1,
            'storePath': str(service_root / 'data' / 'store.json'),
            'auditPath': str(service_root / 'data' / 'audit.jsonl'),
            'masterKeyFile': str(service_root / '.state' / 'broker' / 'master-key'),
            'apiToken': token, 'initializedAt': time.strftime('%Y-%m-%dT%H:%M:%S.000Z', time.gmtime()),
        }, indent=2) + '\n')

        def close():
            server.shutdown()
            server.server_close()
            thread.join(timeout=5)

        return canary, close, service_root

    def run_shipped():
        nonlocal selected_service, stage
        revision = shipped_core_revision()

        stage = 'shipped startup'
        wait(lambda: current_stack_frame(terminal_frame()) and 'operator-e2e' in terminal_frame())
        key(b'\r')
        wait(lambda: frame_contains(*service_screen_markers(selected_service, 'Overview')))
        selected_service = 'operator-e2e'
        stage = 'shipped inbox and queue fixture'
        seed_inbox_queue(selected_service)

        def confirm_preview(action, draft_label):
            executions_before = execute_count()
            key(b'\r')
            wait(lambda: 'Confirmation phrase:' in text(), 20)
            key(b'\x1b')
            if execute_count() != executions_before:
                raise RuntimeError(action + ' cancelled preview dispatched an operation')
            stage_offset = len(decoded)
            key(b'\r')
            wait(lambda: draft_label in ANSI.sub('', decoded[stage_offset:]))
            return executions_before

        def review_direct(action, resource, method):
            failed_before = observations_count(method, resource, successful=False)
            succeeded_before = observations_count(method, resource)
            key(b'\r')
            pump(.5)
            if observations_count(method, resource, successful=False) != failed_before:
                raise RuntimeError(action + ' was dispatched before review confirmation')
            key(b'\r')
            wait(lambda: observations_count(method, resource) == succeeded_before + 1, 20)
            if observations_count(method, resource, successful=False) != failed_before + 1:
                raise RuntimeError(action + ' was not dispatched exactly once')

        stage = 'shipped config read'
        journey('config', 'config-form', CONFIG_COLUMNS)
        config_path = '/api/operator/v2/services/' + selected_service + '/config-form'
        form = get_document(config_path)['data']
        order = next(field for field in form['fields'] if field['selector'] == 'serviceorder')
        if order.get('readonly') or order.get('value') is not None:
            raise RuntimeError('config-form serviceorder fixture is not an editable unset scalar')
        backups_before = len(request_json(config_path.replace('config-form', 'config/backups'))['data']['revisions'])
        stage = 'shipped config apply draft'
        offset = len(decoded)
        key(b'\x1b[B')
        key(b'\x1b[B')
        key(b'\r')
        wait(lambda: draft_status_label('config_patch', 'serviceorder') in ANSI.sub('', decoded[offset:]))
        key(b'\x15')
        key(b'7')
        stage = 'shipped config apply preview'
        executions_before = execute_count()
        key(b'\r')
        wait(lambda: 'Confirmation phrase:' in ANSI.sub('', decoded[offset:]), 20)
        key(b'\x1b')
        pump(.5)
        if execute_count() != executions_before or get_document(config_path)['data']['definitionRevision'] != form['definitionRevision']:
            raise RuntimeError('cancelled config preview changed the service configuration')
        stage = 'shipped config apply confirm'
        offset = len(decoded)
        key(b'\x1b[H')
        key(b'\x1b[B')
        key(b'\x1b[B')
        key(b'\r')
        wait(lambda: draft_status_label('config_patch', 'serviceorder') in ANSI.sub('', decoded[offset:]))
        key(b'\x15')
        key(b'7')
        key(b'\r')
        wait(lambda: 'Confirmation phrase:' in ANSI.sub('', decoded[offset:]), 20)
        phrase = re.findall(r'Confirmation phrase:(?:[\s│|]+|[^\n]*\n[^\n]*?)(confirm config-patch [a-f0-9]{32})', text())[-1].strip()
        key(b'\x15')
        key(phrase.encode('utf-8'))
        key(b'\r')
        wait(lambda: 'config_patch succeeded/' in text(), 30)
        if execute_count() != executions_before + 1:
            raise RuntimeError('config apply was not submitted exactly once')
        stage = 'shipped config apply readback'
        applied = get_document(config_path)['data']
        applied_order = next(field for field in applied['fields'] if field['selector'] == 'serviceorder')
        saved = json.loads(request_json('/api/services/' + selected_service + '/config')['content'])
        backups_after = len(request_json(config_path.replace('config-form', 'config/backups'))['data']['revisions'])
        if (applied_order.get('value') != 7 or saved.get('serviceorder') != 7
                or applied['definitionRevision'] == form['definitionRevision'] or backups_after != backups_before + 1):
            raise RuntimeError('config apply readback disagrees with the confirmed edit')
        checks.append({'journey': 'config-apply', 'previewCancelled': True, 'confirmedOperationReadback': True,
                       'backupCreated': True})

        stage = 'shipped declared action read'
        journey('declared_actions', 'action-form', 'inspect-marker')
        actions = get_document('/api/operator/v2/services/' + selected_service + '/action-form')['data']
        inspect = next(action for action in actions.get('actions', []) if action['actionId'] == 'inspect-marker')
        if not inspect.get('availability', {}).get('available') or not inspect.get('expectedRevision'):
            raise RuntimeError('the inspect-marker declared action is not runnable through operator/v2')
        stage = 'shipped declared action run'
        offset = len(decoded)
        key(b'\x1b[H')
        key(b'\r')
        wait(lambda: draft_status_label('declared_action_run', 'inspect-marker') in ANSI.sub('', decoded[offset:]))
        executions_before = confirm_preview('declared_action_run', draft_status_label('declared_action_run', 'inspect-marker'))
        offset = len(decoded)
        key(b'\r')
        wait(lambda: 'Confirmation phrase:' in ANSI.sub('', decoded[offset:]), 20)
        phrase = re.findall(r'Confirmation phrase:(?:[\s│|]+|[^\n]*\n[^\n]*?)(confirm declared-action-run [a-f0-9]{32})', text())[-1].strip()
        key(b'\x15')
        key(phrase.encode('utf-8'))
        key(b'\r')
        wait(lambda: 'declared_action_run succeeded/' in text(), 30)
        if execute_count() != executions_before + 1:
            raise RuntimeError('declared action was not submitted exactly once')
        checks.append({'journey': 'declared-action-run', 'previewCancelled': True, 'confirmedOperationReadback': True})

        stage = 'shipped inbox and queue capabilities'
        discovery = get_document('/api/operator/v2/discovery?metadata=cas&mutations=cas&plans=queue')['data']
        available = {row['id']: row.get('availability', {}).get('available') is True
                     for row in discovery.get('capabilities', [])}
        for capability in ['inbox_mark_read', 'inbox_set_visibility', 'queue_acknowledge', 'queue_defer', 'queue_plan_execute']:
            if not available.get(capability):
                raise RuntimeError(capability + ' is not advertised for projection CAS')

        stage = 'shipped inbox read'
        journey('inbox', '/inbox', 'Owned shipped-path inbox fixture')
        before = reads('/inbox', required=True)
        key(b'\x1b[15~')
        wait(lambda: reads('/inbox', required=True) > before)
        redraw_with('Owned shipped-path inbox fixture')
        inbox_query = '/api/operator/v2/inbox?serviceId=' + selected_service + '&filter=all'
        inbox = get_document(inbox_query)['data']['rows']
        row = next(row for row in inbox if row['rowId'] == 'inbox-shipped-fixture')
        if row['status'] != 'unread' or row['visibility'] != 'visible' or 'inbox_mark_read' not in row.get('capabilityIds', []):
            raise RuntimeError('fresh inbox readback disagrees with the fixture')
        checks.append({'journey': 'inbox-queue-read', 'realInboxRow': True, 'freshRead': True})

        inbox_resource = '/api/operator/v2/inbox/inbox-shipped-fixture'
        stage = 'shipped inbox mark read'
        key(b'\r')
        redraw_with('L2 · Activity', 'Owned shipped-path inbox fixture')
        offset = len(decoded)
        key(b'\r')
        wait(lambda: draft_status_label('inbox_mark_read') in ANSI.sub('', decoded[offset:]))
        review_direct('inbox_mark_read', inbox_resource, 'PATCH')
        wait(lambda: next(row for row in get_document(inbox_query)['data']['rows']
                          if row['rowId'] == 'inbox-shipped-fixture')['status'] == 'read', 20)
        checks.append({'journey': 'inbox-mark-read', 'reviewedBeforeDispatch': True, 'singlePatch': True,
                       'freshReadback': True})

        stage = 'shipped inbox visibility'
        journey('inbox', '/inbox', 'Owned shipped-path inbox fixture')
        key(b'\r')
        redraw_with('L2 · Activity', 'Owned shipped-path inbox fixture')
        redraw_with('Owned shipped-path inbox fixture')
        offset = len(decoded)
        key(b'H')
        wait(lambda: draft_status_label('inbox_set_visibility') in ANSI.sub('', decoded[offset:]))
        review_direct('inbox_set_visibility', inbox_resource, 'PATCH')
        hidden = get_document('/api/operator/v2/inbox?serviceId=' + selected_service + '&filter=hidden')['data']['rows']
        if not any(row['rowId'] == 'inbox-shipped-fixture' and row['visibility'] == 'hidden' for row in hidden):
            raise RuntimeError('inbox visibility readback disagrees with the confirmed edit')
        checks.append({'journey': 'inbox-visibility', 'reviewedBeforeDispatch': True, 'singlePatch': True,
                       'freshReadback': True})

        stage = 'shipped queue read'
        journey('queue', '/queue', 'Owned shipped-path queue fixture')
        before = reads('/queue', required=True)
        key(b'\x1b[15~')
        wait(lambda: reads('/queue', required=True) > before)
        redraw_with('Owned shipped-path queue fixture')
        queue_query = '/api/operator/v2/queue?serviceId=' + selected_service + '&status=all'
        queue = get_document(queue_query)['data']['rows']
        if not any(row['rowId'] == 'queue-shipped-fixture' and row['status'] == 'open' for row in queue):
            raise RuntimeError('fresh queue readback disagrees with the fixture')
        checks.append({'journey': 'inbox-queue-read', 'realQueueRow': True})

        def queue_status():
            return next(row for row in get_document(queue_query)['data']['rows']
                        if row['rowId'] == 'queue-shipped-fixture')['status']

        stage = 'shipped queue defer'
        offset = len(decoded)
        key(b'\r')
        redraw_with('L2 · Activity > Queue', 'Owned shipped-path queue fixture')
        key(b'Y')
        wait(lambda: draft_status_label('queue_defer') in ANSI.sub('', decoded[offset:]))
        defer_until = time.strftime('%Y-%m-%dT%H:%M:%S.000Z', time.gmtime(time.time() + 86400))
        type_defer_timestamp(defer_until, key, redraw_with)
        review_direct('queue_defer', '/api/operator/v2/queue/queue-shipped-fixture/defer', 'POST')
        wait(lambda: queue_status() == 'deferred', 20)
        checks.append({'journey': 'queue-defer', 'reviewedBeforeDispatch': True, 'singlePost': True,
                       'freshReadback': True})

        stage = 'shipped queue acknowledge'
        journey('queue', '/queue', 'Owned shipped-path queue fixture')
        redraw_with('Owned shipped-path queue fixture')
        offset = len(decoded)
        key(b'\r')
        redraw_with('L2 · Activity > Queue', 'Owned shipped-path queue fixture')
        key(b'\r')
        wait(lambda: draft_status_label('queue_acknowledge') in ANSI.sub('', decoded[offset:]))
        review_direct('queue_acknowledge', '/api/operator/v2/queue/queue-shipped-fixture/acknowledge', 'POST')
        wait(lambda: queue_status() == 'acknowledged', 20)
        checks.append({'journey': 'queue-acknowledge', 'reviewedBeforeDispatch': True, 'singlePost': True,
                       'freshReadback': True})

        stage = 'shipped queue plan fixture'
        availability = get_document('/api/operator/v2/services/' + selected_service + '/lifecycle-availability')['data']
        runnable = {row.get('id') for row in availability.get('capabilities', [])
                    if row.get('availability', {}).get('available')}
        if 'service_restart' in runnable:
            plan_kind, remediation = 'failed_check', 'service_restart'
        elif 'service_start' in runnable:
            plan_kind, remediation = 'blocked_start', 'service_start'
        else:
            raise RuntimeError('neither service_restart nor service_start is runnable for the queue plan fixture')
        seed_queue_plan_row(selected_service, plan_kind)
        journey('queue', '/queue', 'Owned shipped-path queue plan fixture')
        before = reads('/queue', required=True)
        key(b'\x1b[15~')
        wait(lambda: reads('/queue', required=True) > before)
        redraw_with('Owned shipped-path queue plan fixture')
        plan_row = next(row for row in get_document(queue_query)['data']['rows'] if row['rowId'] == 'queue-plan-shipped-fixture')
        plan_id = plan_row.get('planId') or ''
        if plan_row['status'] != 'open' or not plan_id.startswith('queue-plan-' + remediation.replace('_', '-') + '-'):
            raise RuntimeError('fresh queue readback did not attach the expected plan')

        stage = 'shipped queue plan execute'
        audit_before = len(get_document('/api/audit?action=operator.action.plan_execute')['events'])
        offset = len(decoded)
        key(b'\x1b[H')
        key(b'\r')
        redraw_with('L2 · Activity > Queue', 'Owned shipped-path queue plan fixture')
        key(b'\r')
        wait(lambda: draft_status_label('queue_plan_execute') in ANSI.sub('', decoded[offset:]))
        executions_before = confirm_preview('queue_plan_execute', draft_status_label('queue_plan_execute'))
        offset = len(decoded)
        key(b'\r')
        wait(lambda: 'Confirmation phrase:' in ANSI.sub('', decoded[offset:]), 20)
        phrase = re.findall(r'Confirmation phrase:(?:[\s│|]+|[^\n]*\n[^\n]*?)(confirm queue-plan-execute [a-f0-9]{32})', text())[-1].strip()
        key(b'\x15')
        type_queue_confirmation(phrase, key, redraw_with)
        key(b'\r')
        wait(lambda: 'queue_plan_execute succeeded/' in text(), 45)
        if execute_count() != executions_before + 1:
            raise RuntimeError('queue plan was not submitted exactly once')
        plan_status = next(row for row in get_document(queue_query)['data']['rows']
                           if row['rowId'] == 'queue-plan-shipped-fixture')['status']
        if plan_status != 'acknowledged':
            raise RuntimeError('executed queue plan did not acknowledge its row')
        events = get_document('/api/audit?action=operator.action.plan_execute')['events']
        if len(events) != audit_before + 1:
            raise RuntimeError('queue plan execution was not audited exactly once')
        # The remediation spawned a managed process; release it so the owned
        # backend can shut down, as the form fixtures do after start.
        stopped = request_json('/api/services/' + selected_service + '/stop', 'POST', {'confirm': True})
        if not isinstance(stopped, dict) or stopped.get('ok') is not True:
            raise RuntimeError('queue plan fixture process was not released')
        checks.append({'journey': 'queue-execute', 'remediation': remediation, 'previewCancelled': True,
                       'typedConfirmation': True, 'confirmedOperationReadback': True,
                       'rowAcknowledged': True, 'audited': True})

        stage = 'shipped catalog read'
        journey('catalog', '/catalog', 'catalog-e2e-package:')
        catalog = get_document('/api/operator/v2/catalog')['data']['rows']
        package = next((row for row in catalog if row.get('packageId') == 'catalog-e2e-package'), None)
        if package is None or package.get('installed'):
            raise RuntimeError('fixture catalog package is missing or already installed')
        install_resource = '/api/operator/v2/catalog/catalog-e2e-package/install/execute'
        stage = 'shipped catalog install'
        installs_before = observations_count('POST', install_resource, successful=False)
        offset = len(decoded)
        key(b'\x1b[H')
        key(b'\r')
        redraw_with('L2 · Catalog', 'catalog-e2e-package:')
        key(b'\r')
        wait(lambda: 'Install preview: catalog-e2e-package' in ANSI.sub('', decoded[offset:]), 30)
        wait(lambda: 'Confirmation phrase:' in ANSI.sub('', decoded[offset:]), 20)
        key(b'\x1b')
        pump(.5)
        if observations_count('POST', install_resource, successful=False) != installs_before:
            raise RuntimeError('declined catalog preview dispatched an install')
        offset = len(decoded)
        key(b'\r')
        wait(lambda: 'Confirmation phrase:' in ANSI.sub('', decoded[offset:]), 30)
        phrase = re.findall(r'Confirmation phrase:(?:[\s│|]+|[^\n]*\n[^\n]*?)(confirm [a-z-]+ [a-f0-9]{32})', text())[-1].strip()
        key(phrase.encode('utf-8'))
        key(b'\r')
        wait(lambda: 'service_install succeeded/' in text(), 60)
        if observations_count('POST', install_resource, successful=False) != installs_before + 1:
            raise RuntimeError('catalog install was not submitted exactly once')
        package = next(row for row in get_document('/api/operator/v2/catalog')['data']['rows']
                       if row.get('packageId') == 'catalog-e2e-package')
        if not package.get('installed'):
            raise RuntimeError('catalog readback does not show the fixture package installed')
        checks.append({'journey': 'catalog-install', 'previewDeclined': True, 'typedConfirmation': True,
                       'confirmedOperationReadback': True, 'installedReadback': True})

        stage = 'shipped secrets broker fixture'
        canary, close_broker, broker_root = seed_secrets_broker()
        try:
            stage = 'shipped secrets broker read'
            journey('secrets_broker', '/secrets-broker', 'service/example/password [present]')
            redraw_with('Provider: local-store')
            if canary in text() or 'PRIVATE-HASH' in text() or 'PRIVATE-PREFIX' in text():
                raise RuntimeError('Secrets Broker metadata rendered a private value')
            broker = get_document('/api/operator/v2/secrets-broker')['data']['rows']
            if not any(row['rowId'] == 'service/example/password' and row['status'] == 'present' for row in broker):
                raise RuntimeError('fresh Secrets Broker readback disagrees with the fixture')
            checks.append({'journey': 'secrets-broker-rows', 'realRowRendered': True,
                           'freshRead': True, 'privateValuesRendered': False})
        finally:
            close_broker()
            shutil.rmtree(broker_root, ignore_errors=True)

        stage = 'shipped instance fixture'
        distinct_id = 'sl_1111111111111111'
        ambiguous_id = 'sl_2222222222222222'
        seed_instances([(distinct_id, shipped['relay2']['url']),
                        (ambiguous_id, shipped['relay3']['url'])])
        stage = 'shipped instances read'
        journey('instances', '/instances', distinct_id)
        rows = get_document('/api/operator/v2/instances?limit=25')['data']['rows']
        distinct_index = next(index for index, row in enumerate(rows) if row['id'] == distinct_id)
        ambiguous_index = next(index for index, row in enumerate(rows) if row['id'] == ambiguous_id)
        if (rows[distinct_index]['baseUrl'] != shipped['relay2']['url']
                or rows[ambiguous_index]['baseUrl'] != shipped['relay3']['url']):
            raise RuntimeError('Core instance projection did not preserve the fixture endpoints')
        stage = 'shipped ambiguous instance refused'
        key(b'\x1b[H')
        for _ in range(ambiguous_index):
            key(b'\x1b[B')
        relay3_before = shipped['relay3']['counts']['discovery']
        key(b'\r')
        redraw_with('L2 · Instances', ambiguous_id)
        key(b'\r')
        redraw_with('L3 · Instances', ambiguous_id)
        key(b'\r')
        wait(lambda: 'more than one connection profile names this instance' in text())
        pump(.4)
        if shipped['relay3']['counts']['discovery'] != relay3_before:
            raise RuntimeError('an ambiguous instance dispatched a switch')
        stage = 'shipped matching instance switch'
        key(b'\x1b')
        redraw_with('▌ 6 Instances', distinct_id)
        key(b'\x1b[H')
        for _ in range(distinct_index):
            key(b'\x1b[B')
        relay2_before = shipped['relay2']['counts']['discovery']
        key(b'\r')
        redraw_with('L2 · Instances', distinct_id)
        key(b'\r')
        redraw_with('L3 · Instances', distinct_id)
        key(b'\r')
        wait(lambda: shipped['relay2']['counts']['discovery'] > relay2_before, 20)
        if not any(row['id'] == distinct_id and row['baseUrl'] for row in rows):
            raise RuntimeError('matching instance row was not selectable')
        checks.append({'journey': 'instance-switch', 'matchingRowSelectable': True,
                       'ambiguousRefused': True, 'freshDiscovery': True})

    def run_shipped_themes():
        nonlocal stage
        if os.name == 'nt':
            checks.append({'journey': 'themes', 'blocked': True,
                           'reason': 'theme sequence probe requires the POSIX PTY driver in this harness'})
            return

        def probe(theme, no_colour=False):
            root = args.output / ('theme-' + (theme or 'default') + ('-no-colour' if no_colour else ''))
            root.mkdir(mode=0o700, parents=True, exist_ok=True)
            for directory in ['config', 'roaming', 'local', 'tmp']:
                (root / directory).mkdir(mode=0o700, exist_ok=True)
            theme_env = dict(env)
            theme_env.update({'HOME': str(root), 'USERPROFILE': str(root),
                              'XDG_CONFIG_HOME': str(root / 'config'), 'TEMP': str(root / 'tmp'),
                              'TMP': str(root / 'tmp'), 'APPDATA': str(root / 'roaming'),
                              'LOCALAPPDATA': str(root / 'local')})
            if no_colour:
                theme_env['NO_COLOR'] = '1'
            command = [str(args.binary.resolve()), '--api', connection['url']]
            if theme:
                command.extend(['--theme', theme])
            import fcntl
            import pty
            import termios
            master, slave = pty.openpty()
            try:
                fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack('HHHH', 32, 120, 0, 0))
                child = subprocess.Popen(command, env=theme_env, stdin=slave, stdout=slave, stderr=slave)
            finally:
                os.close(slave)
            raw = bytearray()
            deadline = time.monotonic() + 20
            try:
                while time.monotonic() < deadline and child.poll() is None:
                    if select.select([master], [], [], .1)[0]:
                        try:
                            block = os.read(master, 65536)
                        except OSError:
                            break
                        if not block:
                            break
                        raw.extend(block)
                        if 'Service Lasso' in ANSI.sub('', bytes(raw).decode('utf-8', 'replace')):
                            settle = time.monotonic() + .3
                            while time.monotonic() < settle:
                                if select.select([master], [], [], .05)[0]:
                                    try:
                                        raw.extend(os.read(master, 65536))
                                    except OSError:
                                        break
                            break
                try:
                    os.write(master, b'q')
                except OSError:
                    pass
                until = time.monotonic() + 8
                while child.poll() is None and time.monotonic() < until:
                    if select.select([master], [], [], .1)[0]:
                        try:
                            block = os.read(master, 65536)
                        except OSError:
                            break
                        raw.extend(block)
            finally:
                if child.poll() is None:
                    child.kill()
                child.wait()
                os.close(master)
            capture = root / 'capture.private.ansi'
            capture.write_bytes(raw)
            capture.chmod(0o600)
            return bytes(raw)

        stage = 'shipped theme default sequence'
        default_raw = probe(None)
        stage = 'shipped theme light sequence'
        light_raw = probe('light')
        stage = 'shipped theme high-contrast sequence'
        high_raw = probe('high-contrast')
        stage = 'shipped theme NO_COLOR sequence'
        plain_raw = probe('high-contrast', no_colour=True)
        default_colours, light_colours, high_colours = (colour_sequences(default_raw),
                                                        colour_sequences(light_raw),
                                                        colour_sequences(high_raw))
        for name, sequences in [('default', default_colours), ('light', light_colours),
                                ('high-contrast', high_colours)]:
            if not sequences:
                raise RuntimeError(name + ' theme did not emit colour sequences')
        if default_colours == light_colours or default_colours == high_colours:
            raise RuntimeError('theme selection did not change the rendered styling sequence')
        if colour_sequences(plain_raw):
            raise RuntimeError('NO_COLOR retained colour escape sequences')
        checks.append({'journey': 'themes', 'defaultDiffers': True, 'lightDiffers': True,
                       'highContrastDiffers': True, 'noColorPlain': True})

    def cancellation_count():
        rows = observation_rows(required=True)
        return sum(row.get('method') == 'POST' and row.get('pathname', '').endswith('/cancel') for row in rows)

    def completed_binding():
        rows = observation_rows()
        availability = '/api/operator/v2/services/' + selected_service + '/lifecycle-availability'
        return sum(
            row.get('pathname') == availability and row.get('statusCode') == 200
            and any(following.get('pathname') == '/api/operator/v2/reconciliation-context'
                    and following.get('statusCode') == 200
                    and following.get('sequence', 0) > row.get('sequence', 0)
                    for following in rows)
            for row in rows)

    def run_cancel():
        nonlocal selected_service, stage

        def select_service(service_id, from_overview=False):
            nonlocal selected_service
            if not from_overview:
                navigate('overview')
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

        def submit(action, draft_label):
            before = execute_count()
            binding_before = completed_binding()
            offset = len(decoded)
            key(b'\x1b[H')
            if action == 'update_download':
                key(b'\x1b[B')
            key(b'\r')
            if action == 'update_download':
                wait(lambda: 'L3 · ' + draft_label in terminal_frame())
                wait(lambda: completed_binding() > binding_before)
                resize(121, 32)
                pump(.16)
                resize(120, 32)
                pump()
                wait(lambda: 'Enter continue' in terminal_frame() and 'Loading...' not in terminal_frame())
            else:
                wait(lambda: draft_label in frame(offset))
            key(b'\r')
            wait(lambda: 'Confirmation phrase:' in frame(offset))
            phrase = re.findall(r'Confirmation phrase:(?:[\s│|]+|[^\n]*\n[^\n]*?)(confirm [a-z-]+ [a-f0-9]{32})', frame(offset))[-1]
            key(b'\x15')
            key(phrase.encode('utf-8'))
            key(b'\r')
            label = re.compile(operation_pattern(action, r'queued|running'))
            wait(lambda: label.search(frame(offset)) is not None)
            if execute_count() != before + 1:
                raise RuntimeError('Operation was not executed exactly once')
            return '/api/operator/v2/operations/' + label.search(frame(offset)).group(1)

        def cancellation_audit(operation_id):
            events = get_document('/api/audit?action=mcp.operation.cancellation')['events']
            return [event['reason'] for event in events if event['subject'] == operation_id]

        stage = 'select cancellation fixture'
        wait(lambda: current_stack_frame(terminal_frame()) and 'operator-cancel' in terminal_frame())
        select_service('operator-cancel', from_overview=True)
        # The fixture holds the release archive mid-transfer. Core acknowledges
        # a cancel POST during a running guarded execute (#2109), so the first
        # cancel aborts the held download and settles the operation cancelled;
        # the second cancel arrives after the held download completes, so it is
        # admitted too late and the operation succeeds.
        for number, (result, outcome) in enumerate([('requested', 'cancelled'), ('too_late', 'succeeded')], 1):
            stage = 'cancellation ' + result
            journey('updates', 'update-form', re.compile(r'Mode\s+notify\b'))
            resource = submit('update_download', draft_status_label('update_download'))
            wait(lambda: get_document('/fixture/ready')['downloadsStarted'] == number)
            running = get_document(resource)['data']['operation']
            if running['outcome'] is not None or not running['cancellationSupported']:
                raise RuntimeError('Active cancellation was not advertised')
            before = cancellation_count()
            offset = len(decoded)
            key(b'C')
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
        journey('setup', 'setup-form', 'Wait for the owned test gate')
        resource = submit('setup_step_run', draft_status_label('setup_step_run', 'hold'))
        wait(lambda: get_document('/fixture/ready')['setupStarted'])
        operation = get_document(resource)['data']['operation']
        if operation['outcome'] is not None or operation['cancellationSupported']:
            raise RuntimeError('Non-cancellable operation was not active')
        before = cancellation_count()
        offset = len(decoded)
        key(b'C')
        key(b'y')
        get_document('/fixture/finish-setup', method='POST')
        wait(lambda: 'setup_step_run succeeded/' in frame(offset), 20)
        if 'Cancel operation?' in frame(offset) or cancellation_count() != before or cancellation_audit(operation['operationId']):
            raise RuntimeError('Non-advertised cancellation was admitted')
        checks.append({'journey': 'cancel', 'result': 'not_advertised', 'outcome': 'succeeded', 'cancelPosts': 0, 'auditVerified': True})

    def close_transport():
        if conpty is not None:
            exited = poll() is not None
            conpty.close(force=not exited)
            if exited and conpty._thread.is_alive():
                try:
                    conpty.pty.cancel_io()
                except Exception:
                    pass
            for socket_name in ['fileobj', '_server']:
                getattr(conpty, socket_name).close()
            conpty._thread.join(timeout=2)
            if conpty._thread.is_alive():
                return 'ConPTY reader cleanup unresolved'
        else:
            if child.poll() is None:
                child.kill()
                child.wait()
            os.close(master)
        return None

    def quit_terminal():
        key(b'q')
        until = time.monotonic() + 8
        while poll() is None and time.monotonic() < until:
            pump()
        if poll() != 0:
            raise RuntimeError('terminal exit failed')

    def run_fleet():
        nonlocal stage, viewport, decoder
        dependencies = ['z-fleet-dependency', 'a-fleet-dependent']

        def frame(offset):
            return ANSI.sub('', decoded[offset:]).replace('\r', '')

        def open_preview(action):
            offset = len(decoded)
            key(b'\r')
            wait(lambda: draft_status_label(action) in frame(offset))
            key(b'\r')
            prefix = 'confirm ' + action.replace('_', '-') + ' '
            pattern = r'Confirmation phrase:(?:[\s│|]+|[^\n]*\n[^\n]*?)(' + re.escape(prefix) + r'[a-f0-9]{32})'
            wait(lambda: re.search(pattern, frame(offset)) is not None, 15)
            return re.findall(pattern, frame(offset))[-1]

        def confirm(phrase):
            key(b'\x15')
            key(phrase.encode('ascii'))
            key(b'\r')

        def check_state(running):
            return all(get_document('/api/operator/v2/services/' + service)['data']['summary']['running'] == running
                       for service in dependencies)

        def open_fleet(keycap, label):
            select_fleet_row(1 if keycap == b'Z' else 0, label)

        def select_fleet_row(index, label):
            # A settled fleet operation refreshes the availability projection;
            # while that read is in flight the TUI shows "Loading..." and
            # ignores Enter, and the refresh can reset the selected row. Clear
            # the panel, re-navigate, and require the selected row in the
            # final complete frame with no loading indicator before previewing.
            key(b'x')
            before = reads('/runtime/availability', required=True)
            navigate('fleet')
            wait(lambda: reads('/runtime/availability', required=True) > before)
            for attempt in range(6):
                key(b'\x1b[H')
                for _ in range(index):
                    key(b'\x1b[B')
                try:
                    view = redraw_with('> ' + label, seconds=TEXT_SECONDS)
                except RuntimeError:
                    if attempt == 5:
                        raise
                    continue
                last = view.rsplit('operator/v2', 1)[-1]
                if '> ' + label in last and 'Loading...' not in last:
                    key(b'\r')
                    redraw_with('L2 · Fleet', label)
                    return
                pump(.5)
            raise RuntimeError('form terminal expectation not observed at fleet row selection')

        def settled(action, expected, scope, offset):
            pattern = operation_pattern(action, r'succeeded|failed|skipped|cancelled|unknown_after_crash')
            wait(lambda: re.search(pattern, frame(offset)) is not None, 30)
            operation_id, status = re.findall(pattern, frame(offset))[-1]
            if status != 'succeeded':
                raise RuntimeError('Core reported ' + status + ' for ' + action)
            operation = get_document('/api/operator/v2/operations/' + operation_id)['data']['operation']
            if (operation['targets'] != expected or operation.get('scope') != scope
                    or operation['status'] != 'succeeded' or operation['cancellationSupported']
                    or scope == 'runtime' and 'serviceId' in operation):
                raise RuntimeError('Actual durable operation did not match its scoped terminal preview')
            return operation_id

        stage = 'fleet startup'
        wait(lambda: current_stack_frame(terminal_frame()) and dependencies[1] in terminal_frame())
        stage = 'fleet declined'
        open_fleet(b'A', 'Start all')
        original_executes = execute_count()
        open_preview('runtime_start_all')
        key(b'\x1b')
        if execute_count() != original_executes or not check_state('no'):
            raise RuntimeError('Declined fleet preview dispatched a mutation')

        stage = 'fleet stale'
        phrase = open_preview('runtime_start_all')
        original = args.fleet_executable.read_bytes()
        try:
            args.fleet_executable.write_bytes(original + b'\n// Changes approved fixture bytes.\n')
            offset = len(decoded)
            confirm(phrase)
            wait(lambda: 'preview is no longer current' in frame(offset) or 'source changed' in frame(offset))
            if execute_count() != original_executes or not check_state('no'):
                raise RuntimeError('A changed fleet executable admitted a stale command')
        finally:
            args.fleet_executable.write_bytes(original)
        key(b'\x1b')

        stage = 'fleet start'
        open_fleet(b'A', 'Start all')
        phrase = open_preview('runtime_start_all')
        offset = len(decoded)
        confirm(phrase)
        settled('runtime_start_all', dependencies, 'runtime', offset)
        wait(lambda: check_state('yes'))
        want_start = ['start:' + service for service in dependencies]
        wait(lambda: args.fleet_order.read_text().splitlines() == want_start)
        if execute_count() != original_executes + 1:
            raise RuntimeError('Start all did not dispatch exactly once')
        checks.append({'journey': 'fleet-start', 'declinedRefused': True, 'staleRefused': True,
                       'runtimeScope': True, 'orderedStarts': True, 'oneExecute': True})

        stage = 'fleet autostart'
        startup_before = get_document('/api/runtime/settings/startup')['startup']['autostart']
        select_fleet_row(3, 'Automatic startup: ' + ('on' if startup_before else 'off'))
        phrase = open_preview('runtime_set_autostart')
        offset = len(decoded)
        confirm(phrase)
        settled('runtime_set_autostart', [], 'runtime', offset)
        wait(lambda: get_document('/api/runtime/settings/startup')['startup']['autostart'] != startup_before)
        startup_toggled = get_document('/api/runtime/settings/startup')['startup']['autostart']
        if startup_toggled == startup_before:
            raise RuntimeError('Autostart toggle did not change the persisted startup setting')
        select_fleet_row(3, 'Automatic startup: ' + ('on' if startup_toggled else 'off'))
        phrase = open_preview('runtime_set_autostart')
        offset = len(decoded)
        confirm(phrase)
        settled('runtime_set_autostart', [], 'runtime', offset)
        wait(lambda: get_document('/api/runtime/settings/startup')['startup']['autostart'] == startup_before)
        redraw_with('Automatic startup: ' + ('on' if startup_before else 'off'))
        if execute_count() != original_executes + 3:
            raise RuntimeError('Autostart toggles did not dispatch exactly once each')
        checks.append({'journey': 'fleet-autostart', 'toggled': True, 'restored': True,
                       'freshStartupReadback': True, 'oneExecuteEach': True})

        stage = 'fleet reload'
        select_fleet_row(2, 'Reload runtime')
        phrase = open_preview('runtime_reload')
        offset = len(decoded)
        confirm(phrase)
        settled('runtime_reload', list(reversed(dependencies)), 'runtime', offset)
        wait(lambda: check_state('yes'))
        if os.name != 'nt':
            after_reload = args.fleet_order.read_text().splitlines()
            if after_reload[:len(want_start)] != want_start or not any(line.startswith('stop:') for line in after_reload):
                raise RuntimeError('Reload did not restart the running fleet')
        if execute_count() != original_executes + 4:
            raise RuntimeError('Reload did not dispatch exactly once')
        checks.append({'journey': 'fleet-reload', 'operationSucceeded': True, 'servicesRunning': True,
                       'runtimeRestarted': True, 'oneExecute': True})
        # Reload restarts the fixture processes, so reset their private order log
        # before asserting the later stop sequence.
        if os.name != 'nt':
            args.fleet_order.write_text('')

        stage = 'fleet stop'
        key(b'x')
        viewport = (80, 24)
        resize(*viewport)
        open_fleet(b'Z', 'Stop all')
        phrase = open_preview('runtime_stop_all')
        offset = len(decoded)
        confirm(phrase)
        stop_id = settled('runtime_stop_all', list(reversed(dependencies)), 'runtime', offset)
        wait(lambda: check_state('no'))
        if os.name != 'nt':
            want_stop = ['stop:' + service for service in reversed(dependencies)]
            wait(lambda: args.fleet_order.read_text().splitlines() == want_stop)
        if execute_count() != original_executes + 5:
            raise RuntimeError('Stop all did not dispatch exactly once')

        stage = 'fleet retained readback'
        quit_terminal()
        if close_transport() is not None:
            raise RuntimeError('The first terminal did not release its reader')
        decoder = codecs.getincrementaldecoder('utf-8')('replace')
        offset = len(decoded)
        launch_terminal()
        viewport = (120, 32)
        retained = re.compile(operation_pattern('runtime_stop_all', r'succeeded'))
        wait(lambda: any(match.group(1) == stop_id for match in retained.finditer(frame(offset))))
        if execute_count() != original_executes + 5:
            raise RuntimeError('Reconnecting replayed a fleet operation')
        checks.append({'journey': 'fleet-stop', 'runtimeScope': True, 'reverseTargets': True,
                       'processesStopped': True, 'freshTerminalReadback': True, 'noReplay': True})

        stage = 'doctor'
        key(b'x')
        redraw_with('a-fleet-dependent')
        offset = len(decoded)
        key(b':')
        key(b'a-fleet-dependent')
        wait(lambda: 'L2 · Stack > a-fleet-dependent > Overview' in frame(offset))
        before = reads('/services/a-fleet-dependent', required=True)
        offset = len(decoded)
        key(b'\r')
        wait(lambda: reads('/services/a-fleet-dependent', required=True) > before and all(marker in frame(offset) for marker in service_screen_markers('a-fleet-dependent', 'Overview')))
        key(b'r')
        redraw_with(re.compile(r'Run doctor\s+available\b'))
        phrase = open_preview('service_recovery_doctor')
        offset = len(decoded)
        confirm(phrase)
        settled('service_recovery_doctor', [dependencies[1]], None, offset)
        redraw_with('doctor · succeeded · 1 steps, 0 failed')
        history = get_document('/api/operator/v2/services/a-fleet-dependent/recovery')['data']['history']['rows']
        if (args.fleet_doctor.read_text().splitlines() != ['ran'] or history[0]['kind'] != 'doctor'
                or history[0]['stepCount'] != 1 or execute_count() != original_executes + 6
                or 'FLEET_DOCTOR_PRIVATE_CANARY' in text()):
            raise RuntimeError('Doctor did not report exactly one redacted Core result')
        checks.append({'journey': 'doctor', 'actualProcess': True, 'redactedHistory': True,
                       'oneExecute': True, 'privateLauncherSession': bool(args.private_session_file)})


    def run_terminal():
        nonlocal stage, viewport

        def api(resource):
            request = urllib.request.Request(connection['url'] + '/api/operator/v2' + resource,
                                             headers={'x-service-lasso-admin-token': connection['token']})
            with urllib.request.urlopen(request, timeout=5) as response:
                return json.load(response)['data']

        def native_viewport(service, outer):
            metadata = api('/services/' + service + '/terminal')
            return metadata['cols'] == outer[0]-2 and metadata['rows'] == outer[1]-6

        def routes(service, operation, success=True):
            return observations_count('POST', '/api/operator/v2/services/' + service + '/terminal/' + operation,
                                      successful=success)

        def frame(offset):
            return ANSI.sub('', decoded[offset:]).replace('\r', '')

        def select_service(service, from_overview=False):
            nonlocal stage
            if not from_overview:
                stage = 'terminal fresh stack after detach'
                before = observations_count('GET', '/api/operator/v2/services')
                navigate('overview')
                wait(lambda: observations_count('GET', '/api/operator/v2/services') > before)
                redraw_with('Stack › Services', 'NAME', 'STATE', 'UPTIME')
            stage = 'terminal service row selection'
            ordered = api('/services?limit=25&filter=all')['rows']
            index = next(i for i, item in enumerate(ordered) if item['serviceId'] == service)
            detail_title = service_title_marker(service)
            key(b'\x1b[H')
            for _ in range(index):
                key(b'\x1b[B')
            before = observations_count('GET', '/api/operator/v2/services/' + service)
            key(b'\r')
            wait(lambda: observations_count('GET', '/api/operator/v2/services/' + service) > before)
            stage = 'terminal selected service detail redraw'
            view = redraw_with(detail_title)
            if not all(marker in view for marker in service_screen_markers(service, 'Overview')):
                raise RuntimeError('Terminal fixture detail screen was not selected')

        def attach(service, marker):
            nonlocal stage
            stage = 'terminal owned generation metadata'
            metadata = api('/services/' + service + '/terminal')
            if metadata['generation'] != args.terminal_generation or not metadata['availability']['available']:
                raise RuntimeError('Service terminal was not admitted by the owned generation')
            stage = 'terminal read-only attach request'
            before = routes(service, 'attach', success=False)
            successes = routes(service, 'attach')
            offset = len(decoded)
            detail_before = observations_count('GET', '/api/operator/v2/services/' + service)
            key(b't')
            wait(lambda: observations_count('GET', '/api/operator/v2/services/' + service) > detail_before)
            redraw_with(*service_screen_markers(service, 'Terminal'),
                        'Enter opens a read-only managed terminal attachment.')
            if routes(service, 'attach', success=False) != before:
                raise RuntimeError('Terminal section selection attached before Enter')
            key(b'\r')
            wait(lambda: routes(service, 'attach', success=False) == before + 1, 20)
            stage = 'terminal read-only attach success'
            wait(lambda: routes(service, 'attach') == successes + 1, 20)
            stage = 'terminal read-only mode redraw'
            wait(lambda: 'Read-only' in frame(offset), 20)
            stage = 'terminal actual child output'
            wait(lambda: marker in frame(offset), 20)

        def confirm_input(service):
            previews, grants = routes(service, 'input/preview'), routes(service, 'input/enable', success=False)
            offset = len(decoded)
            key(b'\x1bOQ')
            wait(lambda: routes(service, 'input/preview') == previews + 1, TEXT_SECONDS)
            # ConPTY can coalesce or skip the incremental rows that carry the
            # prompt. Force one complete frame and match within it instead.
            if not observed(lambda: 'Confirm terminal input' in frame(offset), 3):
                redraw_with('Confirm terminal input', seconds=TEXT_SECONDS)
            if routes(service, 'input/enable', success=False) != grants:
                raise RuntimeError('Terminal input enabled before separate confirmation')
            key(b'\r')
            wait(lambda: routes(service, 'input/enable') == grants + 1, TEXT_SECONDS)
            if not observed(lambda: 'Input enabled' in frame(offset), 3):
                redraw_with('Input enabled', seconds=TEXT_SECONDS)

        def detach(service, running):
            before = routes(service, 'detach')
            offset = len(decoded)
            key(b'\x1d')
            wait(lambda: all(marker in frame(offset) for marker in service_screen_markers(service, 'Terminal')) and routes(service, 'detach') == before + 1)
            if api('/services/' + service)['summary']['running'] != running:
                raise RuntimeError('Terminal detach changed service running state')

        echo = 'echo-tui'
        stage = 'terminal stack readiness before keys'
        wait(lambda: current_stack_frame(terminal_frame()) and echo in terminal_frame()
             and observations_count('GET', '/api/operator/v2/discovery') > 0
             and observations_count('GET', '/api/operator/v2/services') > 0)
        select_service(echo, from_overview=True)
        attach(echo, 'Echo Service TUI')
        inputs, resizes = routes(echo, 'input', success=False), routes(echo, 'resize', success=False)
        key(b'e')
        key(b'\x16')
        key(b'q')
        resize(80, 24)
        pump(.3)
        if routes(echo, 'input', success=False) != inputs or routes(echo, 'resize', success=False) != resizes:
            raise RuntimeError('Read-only operator sent input or resize')
        viewport = (80, 24)
        checks.append({'journey': 'terminal', 'publishedEcho': True, 'readOnly': True, 'readOnlyInputPosts': 0, 'readOnlyResizePosts': 0, 'privateLauncherSession': local_launcher})

        def published_echo_events():
            # This path belongs to the native fixture. Keep only the count of
            # Echo's fixed event kind and never retain its log contents.
            file = args.terminal_echo_log
            if file.is_symlink() or not file.is_file():
                raise RuntimeError('Owned published Echo event log unavailable')
            with file.open('rb') as handle:
                content = handle.read(1024 * 1024 + 1)
            if len(content) > 1024 * 1024:
                raise RuntimeError('Owned published Echo event log exceeded its bound')
            return len(re.findall(rb'^\S+ \[tui-echo\] ', content, flags=re.MULTILINE))

        stage = 'published echo explicit input confirmation'
        confirm_input(echo)
        for event_index, size in enumerate([(80, 24), (120, 32)], 1):
            stage = 'published echo confirmed native viewport %dx%d' % size
            if viewport != size:
                viewport = size
                resize(*viewport)
            wait(lambda: native_viewport(echo, size))
            stage = 'published echo child input %dx%d' % size
            before_events = published_echo_events()
            offset = len(decoded)
            key(b'e')
            wait(lambda: routes(echo, 'input') == inputs + event_index
                 and published_echo_events() == before_events + 1, 20)
            if size == (120, 32):
                # Echo falls back to a wider frame when it cannot inspect the
                # child console. Check visible output in the wide attachment.
                stage = 'published echo child e output'
                wait(lambda: 'tui-echo' in frame(offset), 20)

        stage = 'published echo disable and detach'
        disabled = routes(echo, 'input/disable')
        key(b'\x1bOQ')
        wait(lambda: routes(echo, 'input/disable') == disabled + 1)
        key(b'e')
        if routes(echo, 'input', success=False) != inputs + 2:
            raise RuntimeError('Disabled terminal still dispatched input')
        detach(echo, 'yes')
        checks.append({'journey': 'terminal', 'separateConfirmation': True, 'echoInput': True,
                       'realChildEventAtBothSizes': True, 'disabledInput': True, 'detachLeavesServiceRunning': True})

        stage = 'native geometry and terminal sanitization'
        fixture = 'terminal-geometry-proof'
        select_service(fixture)
        attach(fixture, 'TERMINAL_FIXTURE_READY')
        wait(lambda: '界' in text())
        if any(marker in text() for marker in ['HOST_CLIPBOARD_CANARY', 'HOST_LINK_CANARY']):
            raise RuntimeError('Managed terminal control payload reached the host')
        stage = 'managed geometry read-only baseline at 80x24'
        viewport = (80, 24)
        resize(*viewport)
        redraw_with('Read-only')
        stage = 'managed geometry confirmed native baseline'
        confirm_input(fixture)

        def child_geometry_reply(outer, reply):
            wait(lambda: native_viewport(fixture, outer))
            posts = routes(fixture, 'input')
            offset = len(decoded)
            key(b'g')
            expected = 'GEOMETRY_REPLY_%d:%dx%d;' % (reply, outer[0]-2, outer[1]-6)
            wait(lambda: routes(fixture, 'input') == posts + 1 and expected in frame(offset))

        child_geometry_reply((80, 24), 1)
        for reply, size in enumerate([(120, 32), (80, 24)], 2):
            stage = 'observed managed terminal geometry %dx%d' % size
            before = routes(fixture, 'resize')
            resize(*size)
            viewport = size
            wait(lambda: routes(fixture, 'resize') > before)
            child_geometry_reply(size, reply)
            checks.append({'journey': 'terminal', 'outerColumns': size[0], 'outerRows': size[1],
                           'nativeColumns': size[0]-2, 'nativeRows': size[1]-6, 'childReply': reply})

        stage = 'native terminal final frames'
        offset = len(decoded)
        key(b'\x16')
        key(b'q')
        wait(lambda: 'TERMINAL_FIXTURE_FINAL' in frame(offset) and 'Closed · final output' in frame(offset))
        wait(lambda: api('/services/' + fixture)['summary']['running'] == 'no')
        detach(fixture, 'no')
        checks.append({'journey': 'terminal', 'splitUnicode': True, 'hostControlContained': True,
                       'finalOutput': True, 'cleanServiceExit': True})

    def verify_terminal_local_state():
        forbidden = [b'TERMINAL_FIXTURE_READY', b'TERMINAL_FIXTURE_FINAL', b'tui-echo',
                     connection['token'].encode(), child_credential.encode()]
        for directory in ['config', 'roaming', 'local', 'Library']:
            for file in (args.output / directory).rglob('*'):
                if file.is_symlink():
                    raise RuntimeError('Unexpected link under owned terminal configuration')
                if not file.is_file():
                    continue
                with file.open('rb') as stored:
                    content = stored.read(1024 * 1024 + 1)
                if (file.name == 'operation-reconciliation.json' or len(content) > 1024 * 1024
                        or any(marker in content for marker in forbidden)):
                    raise RuntimeError('Managed terminal data or an operation entered persistent local state')
        checks.append({'journey': 'terminal', 'localStateRedacted': True})

    def run_denial():
        nonlocal selected_service, stage
        selected_service = 'operator-denial'
        stage = 'denial overview'
        wait(lambda: current_stack_frame(terminal_frame()) and 'operator-denial' in terminal_frame(), TEXT_SECONDS)
        stage = 'denial service details'
        key(b'\r')
        wait(lambda: frame_contains(*service_screen_markers(selected_service, 'Overview')), TEXT_SECONDS)
        stage = 'denial lifecycle'
        journey('lifecycle', 'lifecycle-availability', 'Start')
        frame = redraw_with('Start', 'permission denied', seconds=TEXT_SECONDS)
        if 'Start' not in frame or 'permission denied' not in frame:
            raise RuntimeError('Core lifecycle denial was not rendered')
        stage = 'denial draft refused'
        def mutation_posts():
            # The Core fixture's own startup probes are not TUI traffic; only service mutations count.
            return sum(1 for row in observation_rows(required=True) if row.get('method') == 'POST'
                       and str(row.get('pathname', '')).startswith('/api/operator/v2/services/'))
        posts_before = mutation_posts()
        offset = len(decoded)
        key(b'\x1b[H')
        key(b'\r')
        pump(1.5)
        if DRAFT_STATUS.search(ANSI.sub('', decoded[offset:])):
            raise RuntimeError('a denied lifecycle action opened a draft')
        if mutation_posts() != posts_before or posts_before != 0:
            raise RuntimeError('the denied identity dispatched a mutation from the TUI')
        checks.append({'journey': 'permission-denial', 'authMode': 'oauth-bearer', 'scopes': ['service-lasso:read'],
                       'lifecycleDenialRendered': True, 'draftRefused': True, 'tuiMutationPosts': 0})

    try:
        if args.mode == 'cancel':
            run_cancel()
        elif args.mode == 'denial':
            run_denial()
        elif args.mode == 'parity':
            run_parity()
        elif args.mode == 'fleet':
            run_fleet()
        elif args.mode == 'admin':
            run_admin()
        elif args.mode == 'shipped':
            run_shipped()
        elif args.mode == 'terminal':
            run_terminal()
        else:
            wait(lambda: current_stack_frame(terminal_frame()) and 'operator-e2e' in terminal_frame())
            stage = 'service details'
            key(b'\r')
            wait(lambda: frame_contains(*service_screen_markers(selected_service, 'Overview')))
            # Prove L2 return restores the selected L1 row and Enter loads it
            # again, using fresh Core observations rather than a stale frame.
            detail_before = reads('')
            key(b'\x1b')
            redraw_with('Stack › Services', 'Inspector · operator-e2e', 'operator-e2e')
            key(b'\r')
            wait(lambda: reads('') > detail_before)
            redraw_with(*service_screen_markers(selected_service, 'Overview'))
            checks.append({'journey': 'navigation', 'levelOneObservedRowEntered': True,
                           'levelTwoReturnRestoredRow': True, 'freshDetailRead': True})
            for width, height in [(120, 32), (80, 24)]:
                viewport = (width, height)
                stage = 'forms %dx%d' % (width, height)
                resize(*viewport)
                for name, suffix, marker in FORMS:
                    journey(name, suffix, marker)
                    checks.append({'journey': name, 'columns': width, 'rows': height, 'typedRead': True, 'renderedData': True})
            viewport = (120, 32)
            resize(*viewport)
            stage = 'setup operation'
            journey('setup', 'setup-form', 'write-marker')
            executions_before = execute_count()
            key(b'\r')
            wait(lambda: draft_status_label('setup_step_run', 'write-marker') in text())
            key(b'\r')
            wait(lambda: 'Confirmation phrase:' in text())
            key(b'\x1b')
            if execute_count() != executions_before:
                raise RuntimeError('cancelled preview dispatched an operation')
            cancel_offset = len(decoded)
            key(b'\r')
            key(b'\r')
            wait(lambda: 'Confirmation phrase:' in ANSI.sub('', decoded[cancel_offset:]))
            phrase = re.findall(r'Confirmation phrase:(?:[\s│|]+|[^\n]*\n[^\n]*?)(confirm [a-z-]+ [a-f0-9]{32})', text())[-1].strip()
            key(b'\x15')
            key(phrase.encode('utf-8'))
            key(b'\r')
            wait(lambda: 'setup_step_run succeeded/' in text(), 30)
            if execute_count() != executions_before + 1:
                raise RuntimeError('setup operation was not submitted exactly once')
            checks.append({'journey': 'setup', 'previewCancelled': True, 'confirmedOperationReadback': True})
            lifecycle('service_start')
            lifecycle('service_reload')
            lifecycle('service_restart')
            lifecycle('service_stop')
            stage = 'config history seed backup'
            original_document = request_json('/api/services/operator-e2e/config')
            original_content = original_document['content']
            changed_manifest = json.loads(original_content)
            changed_manifest['description'] = 'Operator E2E changed for config history'
            changed_content = json.dumps(changed_manifest, indent=2) + '\n'
            seeded = request_json('/api/services/operator-e2e/config', method='PUT',
                                  body={'content': changed_content, 'actor': 'config-history-e2e',
                                        'reason': 'seed config history'})
            if not isinstance(seeded, dict) or seeded.get('serviceId') != 'operator-e2e' or not seeded.get('hash'):
                raise RuntimeError('config history fixture save was not accepted')
            backups_before_restore = request_json('/api/operator/v2/services/operator-e2e/config/backups')['data']
            backup = next((row for row in backups_before_restore['revisions']
                           if row.get('reason') == 'seed config history'), None)
            if backup is None:
                raise RuntimeError('seeded config history backup missing from a fresh GET')
            revision_id = backup['revisionId']

            stage = 'config history open'
            key(b'x')
            wait(lambda: 'x clear settled' not in terminal_frame())
            journey('config', 'config-form', CONFIG_COLUMNS)
            backup_reads = reads('config/backups', required=True)
            key(b'b')
            wait(lambda: reads('config/backups', required=True) > backup_reads, 20)
            redraw_with('Drift:', wrapped_text_pattern(revision_id))

            stage = 'config history diff'
            diff_resource = 'config/backups/' + revision_id + '/diff'
            diff_reads = reads(diff_resource, required=True)
            key(b'\x1b[H')
            for _ in range(3):
                key(b'\x1b[B')
            key(b'\r')
            wait(lambda: reads(diff_resource, required=True) > diff_reads, 20)
            diff_frame = redraw_with('Diff backup ' + revision_id)
            if ('Owned ordinary form fixture' not in diff_frame
                    or 'Operator E2E changed for config history' not in diff_frame):
                raise RuntimeError('config history diff did not show the changed backup line')

            stage = 'config history declined restore'
            executes_before = execute_count()
            key(b'B')
            wait(lambda: 'Restore preview: backup ' + revision_id in ANSI.sub('', decoded).replace('\r', ''), 20)
            redraw_with('Restore preview: backup ' + revision_id, 'Changes: +')
            if execute_count() != executes_before:
                raise RuntimeError('config restore executed before confirmation')
            key(b'\x1b')
            pump(.2)
            if execute_count() != executes_before:
                raise RuntimeError('declined config restore dispatched an execute')

            stage = 'config history confirmed restore'
            key(b'\x1b[H')
            for _ in range(3):
                key(b'\x1b[B')
            key(b'B')
            wait(lambda: 'Restore preview: backup ' + revision_id in ANSI.sub('', decoded).replace('\r', ''), 20)
            preview_frame = redraw_with('Confirmation phrase:')
            phrase = re.findall(r'Confirmation phrase:(?:[\s│|]+|[^\n]*\n[^\n]*?)(confirm service-configure [a-f0-9]{32})',
                                preview_frame)[-1].strip()
            history_reads_before = reads('config/backups', required=True)
            key(b'\x15')
            key(phrase.encode('utf-8'))
            key(b'\r')
            wait(lambda: 'service_configure succeeded/' in ANSI.sub('', decoded).replace('\r', ''), 45)
            if execute_count() != executes_before + 1:
                raise RuntimeError('config restore was not submitted exactly once')

            stage = 'config history restore readback'
            wait(lambda: json.loads(request_json('/api/services/operator-e2e/config')['content'])
                 == json.loads(original_content), 20)

            def current_backups():
                return request_json('/api/operator/v2/services/operator-e2e/config/backups')['data']

            wait(lambda: any(row.get('reason') == 'restore ' + revision_id
                             for row in current_backups()['revisions']), 20)
            after_backups = current_backups()
            if len(after_backups['revisions']) != len(backups_before_restore['revisions']) + 1:
                raise RuntimeError('config restore did not create exactly one new backup')
            new_row = next(row for row in after_backups['revisions']
                           if row.get('reason') == 'restore ' + revision_id)
            wait(lambda: reads('config/backups', required=True) > history_reads_before, 20)
            redraw_with(wrapped_text_pattern(new_row['revisionId']))
            checks.append({'journey': 'config-history', 'backupRowVerified': True,
                           'diffChangedLine': True, 'declinedPreview': True,
                           'confirmedOperationReadback': True, 'singleExecute': True,
                           'contentRestored': True, 'newBackupRow': True})
            stage = 'logs fixture start'
            logs_token = 'logs-search-target'
            service_action(logs_service, 'start')
            logs_started = True
            wait(lambda: get_document('/api/operator/v2/services/' + logs_service)['data']['summary']['running'] == 'yes', 15)
            wait(lambda: any(logs_token in row.get('text', '') for row in
                             get_document('/api/operator/v2/services/' + logs_service + '/logs?limit=25&stream=combined')['data']['rows']), 15)
            stage = 'logs fixture selection'
            key(b'x')
            overview_before_logs = observations_count('GET', '/api/operator/v2/services', required=True)
            navigate('overview')
            wait(lambda: observations_count('GET', '/api/operator/v2/services', required=True) > overview_before_logs, 20)
            rows = get_document('/api/operator/v2/services?limit=25&filter=all')['data']['rows']
            index = next(i for i, row in enumerate(rows) if row['serviceId'] == logs_service)
            key(b'\x1b[H')
            for _ in range(index):
                key(b'\x1b[B')
            selected_service = logs_service
            key(b'\r')
            wait(lambda: reads('') > 0)
            wait(lambda: frame_contains(*service_screen_markers(selected_service, 'Overview')))
            stage = 'logs first page'
            before = reads('logs', required=True)
            offset = len(decoded)
            key(b'l')
            wait(lambda: reads('logs', required=True) > before)
            wait(lambda: logs_token in ANSI.sub('', decoded[offset:]).replace('\r', ''), 10)
            checks.append({'journey': 'logs', 'realRowRendered': True})
            stage = 'logs default follow'
            before = reads('logs', required=True)
            offset = len(decoded)
            wait(lambda: 'follow 1s' in text())
            wait(lambda: reads('logs', required=True) > before, 8)
            wait(lambda: 'logs-follow-line' in ANSI.sub('', decoded[offset:]).replace('\r', ''), 6)
            checks.append({'journey': 'logs', 'defaultFollow': True,
                           'followRead': True, 'followRowRendered': True})
            stage = 'logs focused viewer'
            wait(lambda: frame_contains(*service_screen_markers(selected_service, 'Logs')))
            # Help exposes the actual enabled binding; its overlay pauses follow.
            key(b'?')
            wait(lambda: logs_viewer_ready(terminal_frame(), selected_service))
            # Close Help and send one Enter in the same write, with no pump/retry.
            key(b'?\r')
            wait(lambda: frame_contains(*service_screen_markers(selected_service, 'Logs'), 'L3 · Logs viewer'))
            pause_offset = len(decoded)
            key(b'f')
            pause_markers = (*service_screen_markers(selected_service, 'Logs'), 'L3 · Logs viewer', 'paused')
            def current_paused_row():
                return paused_frame_row(terminal_frame(), pause_markers)
            # Incremental PTY output can expose the paused header before a row
            # delta. The current composed screen retains unchanged cells; do not
            # mix two artificial resize geometries or parse an unfinished delta.
            stable_row = wait(current_paused_row)
            stable_reads = reads('logs', required=True)
            pause_before = observation_rows(required=True)
            composed_before = terminal_frame()
            stopped = ANSI.sub('', decoded[pause_offset:])
            pause_offset = len(decoded)
            pump(1.5)
            selected = wait(current_paused_row)
            paused = ANSI.sub('', decoded[pause_offset:])
            logs_pause_observation = pause_observation(
                stopped, paused, composed_before, terminal_frame(), pause_before,
                observation_rows(required=True),
                '/api/operator/v2/services/' + selected_service + '/logs', viewport)
            logs_pause_observation['admission'] = 'current-composed-fixed-geometry'
            if not unchanged_pause(stable_row, selected, stable_reads, reads('logs', required=True)):
                raise RuntimeError('paused focused viewer changed its selected row or issued a read')
            key(b'w')
            key(b'T')
            stage = 'logs local highlighted search'
            key(b'/')
            key(logs_token.encode('utf-8'))
            key(b'\r')
            redraw_with(re.compile(r'\b[1-9]\d* match(?:es)? · [1-9]\d*/[1-9]\d* rows · / ' + re.escape(logs_token)),
                        re.compile(r'(?m)^│[^│]*│\s*> .*' + re.escape(logs_token + ' initial observation') + r'.*│\s*$'))
            if reads('logs', required=True) != stable_reads:
                raise RuntimeError('local viewer search dispatched a runtime read')
            key(b'n')
            key(b'N')
            copy_offset = len(decoded)
            key(b'y')
            wait(lambda: '\x1b]52;c;' in decoded[copy_offset:], 8)
            checks.append({'journey': 'logs', 'focusedViewer': True, 'localMatches': True,
                           'osc52Emitted': True, 'followStopped': True, 'selectedRowRetained': True})
            key(b'\x1b')
            wait(lambda: frame_contains(*service_screen_markers(selected_service, 'Logs')) and 'L3 · Logs viewer' not in terminal_frame())
            stage = 'logs search'
            before = reads('logs', required=True)
            offset = len(decoded)
            key(b'/')
            key(logs_token.encode('utf-8'))
            key(b'\r')
            wait(lambda: reads('logs', required=True) > before, 10)
            # The filtered page must keep the matching row and drop every
            # follow line, proving the search reached Core rather than the
            # previous page still being on screen.
            pump(.5)
            filtered = redraw_with(logs_token)
            if 'logs-follow-line' in filtered:
                raise RuntimeError('log search did not filter the rendered rows')
            checks.append({'journey': 'logs', 'searchFilteredRow': True})
            stage = 'logs fixture stop'
            service_action(logs_service, 'stop')
            logs_started = False
            stage = 'empty declaration'
            key(b'x')
            # Select by the authoritative service order. Pressing End used to
            # land on operator-empty, but #208 appends the disposable removal
            # fixture after it, so the empty journey must resolve its own row.
            overview_before_empty = observations_count('GET', '/api/operator/v2/services', required=True)
            navigate('overview')
            wait(lambda: observations_count('GET', '/api/operator/v2/services', required=True) > overview_before_empty, 20)
            wait(lambda: current_stack_frame(terminal_frame()), 20)
            rows = get_document('/api/operator/v2/services?limit=25&filter=all')['data']['rows']
            empty_id = 'operator-empty'
            index = next(i for i, row in enumerate(rows) if row['serviceId'] == empty_id)
            key(b'\x1b[H')
            for _ in range(index):
                key(b'\x1b[B')
            selected_service = empty_id
            wait(lambda: current_stack_frame(terminal_frame(), selected_service, viewport[0]))
            detail_before_enter = reads('', required=True)
            key(b'\r')
            wait(lambda: reads('', required=True) > detail_before_enter)
            wait(lambda: frame_contains(*service_screen_markers(selected_service, 'Overview')))
            empty_markers = {'setup': 'No setup steps declared.', 'declared_actions': 'No declared actions reported.'}
            for name, suffix, marker in FORMS:
                journey(name, suffix, empty_markers.get(name, marker))
                checks.append({'journey': name, 'service': selected_service, 'emptyDeclaration': True, 'typedRead': True})

            stage = 'select removal fixture'
            overview_before_selection = observations_count('GET', '/api/operator/v2/services', required=True)
            navigate('overview')
            wait(lambda: observations_count('GET', '/api/operator/v2/services', required=True) > overview_before_selection, 20)
            wait(lambda: current_stack_frame(terminal_frame()), 20)
            rows = get_document('/api/operator/v2/services?limit=25&filter=all')['data']['rows']
            removal_id = 'operator-removal'
            index = next(i for i, row in enumerate(rows) if row['serviceId'] == removal_id)
            key(b'\x1b[H')
            for _ in range(index):
                key(b'\x1b[B')
            selected_service = removal_id
            wait(lambda: current_stack_frame(terminal_frame(), selected_service, viewport[0]))
            detail_before_enter = reads('', required=True)
            key(b'\r')
            wait(lambda: reads('', required=True) > detail_before_enter)
            wait(lambda: frame_contains(*service_screen_markers(selected_service, 'Overview')))
            removal_executions = execute_count()
            if sys.platform == 'win32':
                stage = 'removal platform unavailable'
                journey('removal', 'removal-form', 'Removal unavailable')
                frame = redraw_with('Removal unavailable')
                if 'Form: unsupported on this platform' not in frame:
                    raise RuntimeError('Windows removal reason was not shown')
                key(b'\r')
                key(b'\r')
                pump(.3)
                if execute_count() != removal_executions:
                    raise RuntimeError('unavailable Windows removal dispatched an execute')
                checks.append({'journey': 'removal', 'platformUnavailable': True, 'executePosts': 0})
            else:
                stage = 'removal decline without execute'
                journey('removal', 'removal-form', 'runtime_artifacts')
                offset = len(decoded)
                key(b'\r')
                wait(lambda: draft_status_label('service_remove_retain_data') in ANSI.sub('', decoded[offset:]))
                key(b'\r')
                wait(lambda: 'Confirmation phrase:' in ANSI.sub('', decoded[offset:]), 20)
                preview = ANSI.sub('', decoded[offset:]).replace('\r', '')
                if removal_id not in preview or 'detach_registration' not in preview or 'retain_data' not in preview:
                    raise RuntimeError('removal preview did not disclose Core targets and effects')
                key(b'\x1b')
                pump(.2)
                if execute_count() != removal_executions:
                    raise RuntimeError('declined removal dispatched an execute')

                stage = 'removal confirmed operation'
                offset = len(decoded)
                key(b'\r')
                wait(lambda: draft_status_label('service_remove_retain_data') in ANSI.sub('', decoded[offset:]))
                key(b'\r')
                wait(lambda: 'Confirmation phrase:' in ANSI.sub('', decoded[offset:]), 20)
                phrase = re.findall(r'Confirmation phrase:(?:[\s│|]+|[^\n]*\n[^\n]*?)(confirm service-remove-retain-data [a-f0-9]{32})',
                                    ANSI.sub('', decoded[offset:]).replace('\r', ''))[-1].strip()
                overview_before = observations_count('GET', '/api/operator/v2/services', required=True)
                key(b'\x15')
                key(phrase.encode('utf-8'))
                key(b'\r')
                # The TUI switches back to a fresh Services read only after the
                # durable removal operation settles successfully.
                wait(lambda: observations_count('GET', '/api/operator/v2/services', required=True) > overview_before, 45)
                if execute_count() != removal_executions + 1:
                    raise RuntimeError('removal was not submitted exactly once')
                wait(lambda: not any(row['serviceId'] == removal_id for row in
                                     get_document('/api/operator/v2/services?limit=25&filter=all')['data']['rows']), 20)
                installed = get_document('/api/operator/v2/installed')['data']['rows']
                if any(row.get('serviceId') == removal_id for row in installed):
                    raise RuntimeError('removed service remained in the installed projection')
                checks.append({'journey': 'removal', 'declinedPreview': True, 'confirmedOperationReadback': True,
                               'serviceRemoved': True, 'servicesRefreshed': True})
        quit_terminal()
        if args.mode == 'shipped':
            run_shipped_themes()
        if args.mode == 'terminal':
            stage = 'terminal local state redaction'
            verify_terminal_local_state()
    except BaseException as error:
        failure = str(error) if isinstance(error, RuntimeError) else type(error).__name__
        if args.mode != 'admin':
            # Only the investigated Forms lifecycle and Logs publish a composed
            # diagnostic. Managed terminal output stays in private evidence.
            if args.mode == 'forms' and (stage.startswith('lifecycle ') or stage.startswith('logs ')):
                screen_frame = re.sub(r'confirm\s+[a-z-]+\s+(?:[a-f0-9]\s*){32}', 'confirm [REDACTED]',
                                      terminal_frame().replace(connection['token'], '[REDACTED]').replace(child_credential, '[REDACTED]'))
                normalized = ''.join(screen_frame.split())
                if any(value and ''.join(value.split()) in normalized for value in (connection['token'], child_credential)):
                    screen_frame = '[omitted: wrapped credential detected]'
            # Terminal mode keeps the redacted tail too; the raw capture stays private.
            screen_tail = re.sub(r'confirm [a-z-]+ [a-f0-9]{1,32}', 'confirm [REDACTED]',
                                 text().replace(connection['token'], '[REDACTED]').replace(child_credential, '[REDACTED]'))[-2000:]
    finally:
        for name in ('relay2', 'relay3'):
            relay = shipped.get(name)
            if relay:
                try:
                    relay['close']()
                except Exception:
                    failure = failure or 'shipped relay cleanup failed'
        if logs_started:
            try:
                service_action(logs_service, 'stop')
            except Exception:
                failure = failure or 'logs fixture cleanup failed'
        if poll() is None:
            forced = True
            key(b'\x03')
            until = time.monotonic() + 8
            while poll() is None and time.monotonic() < until:
                pump()
        cleanup_error = close_transport()
        if cleanup_error:
            failure = failure or cleanup_error
        if args.mode not in ('terminal', 'admin'):
            capture = args.output / 'terminal.private.ansi'
            capture.write_bytes(raw)
            capture.chmod(0o600)
    leaked = any(value.encode() in raw for value in (connection['token'], child_credential))
    if args.mode == 'admin':
        # Inspect the entire capture, including sequences emitted before failures
        # or during teardown. Keep only closed proof fields.
        rendered = text()
        leaked = leaked or connection['token'] in rendered
        lower_text, lower_raw = rendered.lower(), raw.lower()
        private_leaked = any(marker in lower_text or marker.encode() in lower_raw
                             for marker in PRIVATE_CANARIES)
        if private_leaked:
            failure = failure or 'private Admin fixture material entered the terminal'
        checks.append({'journey': 'admin', 'privateFixtureMaterialLeaked': private_leaked})
    result = {'mode': args.mode, 'status': 'passed' if failure is None and not leaked and not forced else 'failed',
              'checks': checks, 'previewReadObservations': preview_observations, 'reason': failure, 'forcedCleanup': forced, 'exitCode': poll(), 'tokenLeaked': leaked,
              'failureStage': stage if failure is not None else None,
              'screenTail': screen_tail if failure is not None else None,
              'screenFrame': screen_frame if failure is not None else None}
    if logs_pause_observation is not None:
        result['logsPauseObservation'] = logs_pause_observation
    if args.mode == 'admin':
        result['transport'] = 'ConPTY' if conpty is not None else 'POSIX PTY'
    if args.mode == 'terminal' and failure is not None:
        # Closed counts distinguish navigation, authorization and presentation
        # failures without preserving a managed terminal frame.
        counts = {}
        for row in observation_rows():
            method, route, status_code = row.get('method'), row.get('pathname'), row.get('statusCode')
            if (route == '/api/operator/v2/discovery' or route == '/api/operator/v2/services'
                    or isinstance(route, str) and re.fullmatch(
                        r'/api/operator/v2/services/(echo-tui|terminal-geometry-proof)'
                        r'(/terminal(/(attach|output|input(/(preview|enable|disable))?|resize|detach))?)?', route)):
                if method in ['GET', 'POST'] and isinstance(status_code, int) and 100 <= status_code <= 599:
                    label = method + ' ' + route + ' ' + str(status_code)
                    counts[label] = counts.get(label, 0) + 1
        result['terminalCheckpoints'] = {
            'requests': counts,
            'stackVisible': 'Stack › Services' in text() and 'NAME' in text(),
            'detailVisible': any(all(marker in text() for marker in service_screen_markers(service, section))
                                 for service in ('echo-tui', 'terminal-geometry-proof')
                                 for section in ('Overview', 'Terminal')),
            'readOnlyVisible': 'Read-only' in text(),
            'echoVisible': 'Echo Service TUI' in text(),
        }
    (args.output / 'result.json').write_text(json.dumps(result, indent=2) + '\n')
    return 0 if result['status'] == 'passed' else 2


if __name__ == '__main__':
    raise SystemExit(main())
