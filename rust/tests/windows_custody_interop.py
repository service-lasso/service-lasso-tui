"""Actual Windows-only generated storage interoperability; no product Go dependency."""
import hashlib
import json
import os
from pathlib import Path
import queue
import shutil
import subprocess
import tempfile
import threading
import sys

from windows_native_arch import native, image
from windows_owned_job import OwnedJob
from windows_go_owner_probe import parent_token_id, owner_classes, run_owned
from windows_generated_private import create as private_create

REPO = Path(__file__).resolve().parents[2]
MARKER = b'generated-tui374-native-owner-v1'
_evidence_dir = None
_evidence_next = 0
SCENARIO = 'setup'
PHASE = 'setup'
LEGACY = b'{ "version":2,"operationId":"legacy-root","connectionName":"profile","reconciliationContext":"slrc1_aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa" }'


def require(ok, label):
    if not ok:
        raise ValueError(label)


def record(root):
    return json.dumps(dict(version=3, operationId=root, serviceId='app', actionId='service_start',
                          context={k: 'slrc_' + c * 64 for k, c in zip(
                              ['instanceBinding', 'workspaceBinding', 'actorBinding', 'clientBinding'],
                              'abcd')}), separators=(',', ':')).encode()


def capture(stdout, stderr=b''):
    global _evidence_next
    if _evidence_dir is not None:
        _evidence_next += 1
        (_evidence_dir / f'helper-{_evidence_next}.log').write_bytes(stdout + b'\n' + stderr)


def checked(args, **kwargs):
    try:
        result = subprocess.run(args, capture_output=True, timeout=300, **kwargs)
    except subprocess.TimeoutExpired as error:
        capture(error.stdout or b'', error.stderr or b'')
        raise
    capture(result.stdout, result.stderr)
    require(result.returncode == 0 and len(result.stdout) + len(result.stderr) <= 1048576,
            'owned helper command failed')
    return result.stdout


class Held:
    def __init__(self, args, env, cwd):
        self.job = OwnedJob(args, env=env, cwd=cwd, stdin=subprocess.PIPE,
                            stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
        self.proc = self.job.process
        self.lines, self.queue = [], queue.Queue()
        def consume():
            while line := self.proc.stdout.readline(65537):
                if len(line) > 65536 or sum(map(len, self.lines)) + len(line) > 65536:
                    self.queue.put(ValueError('bounded helper output'))
                    return
                self.lines.append(line)
                self.queue.put(line)
        self.thread = threading.Thread(target=consume, daemon=True)
        self.thread.start()

    def expect(self, predicate):
        while True:
            value = self.queue.get(timeout=20)
            if isinstance(value, Exception):
                raise value
            if predicate(value.strip()):
                return

    def release(self, marker):
        self.proc.stdin.write(b'x')
        self.proc.stdin.flush()
        self.proc.stdin.close()
        require(self.proc.wait(timeout=20) == 0, 'positive helper release')
        self.job.wait_empty([], 20)
        self.job.close()
        self.job = None
        self.thread.join(timeout=5)
        require(not self.thread.is_alive() and marker in b''.join(self.lines), 'release receipt')
        self.proc.stdout.close()

    def close(self):
        if self.job is not None:
            self.job.abort([])
            self.job = None
        self.proc.wait(timeout=10)
        if not self.proc.stdin.closed:
            self.proc.stdin.close()
        self.thread.join(timeout=5)
        capture(b''.join(self.lines))
        self.proc.stdout.close()


def main():
    global _evidence_dir
    require(len(sys.argv) <= 2 and (len(sys.argv) == 1 or sys.argv[1] in ['x64', 'arm64']), 'target')
    target = sys.argv[1] if len(sys.argv) == 2 else 'x64'
    go_arch = native(target)
    expected = os.environ.get('TEST_SOURCE_SHA')
    def source():
        revision = subprocess.check_output(['git', 'rev-parse', 'HEAD'], cwd=REPO, text=True, timeout=15).strip()
        require(len(revision) == 40 and all(c in '0123456789abcdef' for c in revision), 'source revision')
        if expected is not None:
            require(revision == expected, 'source identity')
            dirty = subprocess.check_output(['git', 'status', '--porcelain', '--untracked-files=all'], cwd=REPO, text=True, timeout=20)
            require(not dirty, 'source drift')
        return revision
    revision = source()
    root = Path(tempfile.mkdtemp(prefix='tui374-owned-interop-')).resolve()
    passed = False
    _evidence_dir = root
    try:
        overlay = root / 'overlay.json'
        overlay.write_text(json.dumps({'Replace': {
            str(REPO / 'internal/app/zz_rust_custody_interop_test.go'):
            str(REPO / 'rust/tests/fixtures/custody_interop.go.txt'),
            str(REPO / 'internal/app/zz_rust_owner_probe_test.go'):
            str(REPO / 'rust/tests/fixtures/go_owner_probe.go.txt')}}))
        reference = root / 'go-reference.exe'
        checked(['go', 'test', '-mod=readonly', '-overlay', str(overlay), '-c', '-o', str(reference),
                 './internal/app'], cwd=REPO, env=dict(os.environ, GOOS='windows', GOARCH=go_arch,
                                                        CGO_ENABLED='0', GOWORK='off'))
        example_artifacts = checked(['cargo', '+stable', 'build', '--locked', '-p', 'lasso-core',
                                     '--example', 'custody_owner_probe', '--message-format=json'],
                                    cwd=REPO / 'rust')
        examples = [json.loads(line)['executable'] for line in example_artifacts.splitlines()
                    if json.loads(line).get('reason') == 'compiler-artifact'
                    and json.loads(line).get('target', {}).get('name') == 'custody_owner_probe'
                    and json.loads(line).get('executable')]
        require(len(examples) == 1, 'exact native Rust example executable')
        artifacts = checked(['cargo', '+stable', 'test', '--locked', '-p', 'lasso-core', '--lib',
                             '--no-run', '--message-format=json'], cwd=REPO / 'rust')
        tests = [json.loads(line)['executable'] for line in artifacts.splitlines()
                 if json.loads(line).get('reason') == 'compiler-artifact'
                 and json.loads(line).get('executable')]
        require(len(tests) == 1, 'exact native SDK test executable')
        tui_artifacts = checked(['cargo', '+stable', 'test', '--locked', '-p', 'service-lasso-tui-rs',
                                 '--bin', 'service-lasso-tui-rs', '--no-run', '--message-format=json'], cwd=REPO / 'rust')
        tui_tests = [json.loads(line)['executable'] for line in tui_artifacts.splitlines()
                     if json.loads(line).get('reason') == 'compiler-artifact'
                     and json.loads(line).get('target', {}).get('name') == 'service-lasso-tui-rs'
                     and json.loads(line).get('executable')]
        require(len(tui_tests) == 1, 'exact native TUI test executable')
        rust = Path(examples[0])
        for executable in (reference, rust, Path(tests[0]), Path(tui_tests[0])):
            image(executable, target)
        # Native children have neither a Go toolchain nor ambient credentials.
        base = {k: os.environ[k] for k in ['SystemRoot', 'WINDIR'] if k in os.environ}
        (root / '.owned-private-root').write_bytes(b'generated-private-root-v1')
        (root / 'appdata').mkdir()
        parent_id = parent_token_id()
        parent_before, _ = owner_classes({})
        base.update(PATH='', TEMP=str(root), TMP=str(root), HOME=str(root),
                    USERPROFILE=str(root), APPDATA=str(root / 'appdata'))
        def fixture(name, raw=None):
            global SCENARIO, PHASE
            SCENARIO = name
            PHASE = 'fixture'
            directory = root / name
            private_create(root, directory)
            (directory / '.owned-private-root').write_bytes(b'generated-private-root-v1')
            (directory / '.owned-custody-fixture').write_bytes(MARKER)
            if raw is not None:
                private_create(directory, directory / 'operation-reconciliation.json', raw)
                (directory / 'expected-record').write_bytes(raw)
            return directory
        def go(directory, mode, absent=False):
            env = dict(base, TUI374_INTEROP_ROOT=str(directory), TUI374_INTEROP_MODE=mode,
                       TUI374_INTEROP_ABSENT='1' if absent else '0',
                       TUI374_CONTROLLED_OWNER='1', TUI374_PARENT_TOKEN_ID=parent_id)
            return [reference, '-test.run=^TestRustCustodyInterop$', '-test.v'], env
        def go_once(directory, mode, absent=False):
            global PHASE
            PHASE = 'go-' + mode
            args, env = go(directory, mode, absent)
            out = run_owned(args, env, root, controlled=True)
            require(b'CONTROLLED_OWNER_ISOLATED' in out, 'controlled Go owner')
            require((b'CUSTODY-BUSY' if mode == 'busy' else b'CUSTODY-RELEASED') in out,
                    'actual Go reference receipt')
        def rust_hold(directory, mode):
            global PHASE
            PHASE = 'rust-' + mode
            go_once(directory, 'read', absent=not (directory / 'operation-reconciliation.json').exists())
            PHASE = 'rust-' + mode
            held = Held([rust, directory, mode], base, root)
            try:
                held.expect(lambda line: json.loads(line) == (
                    {'prepared': True, 'recordApplied': False} if mode != 'record-read'
                    else {'recordPresent': True, 'publicationQualified': False}))
                go_once(directory, 'busy')
                held.release(b'"released":true')
            finally:
                held.close()
        for name, initial in [('absent', None), ('legacy', LEGACY), ('v3', record('go-owned-root'))]:
            directory = fixture(name, initial)
            if initial is not None:
                args, env = go(directory, 'hold')
                # A positive free Rust read precedes the Go-held exclusion test.
                PHASE = 'rust-free'
                free = Held([rust, directory, 'record-read'], base, root)
                try:
                    free.expect(lambda line: json.loads(line) == {'recordPresent': True, 'publicationQualified': False})
                    free.release(b'"released":true')
                finally:
                    free.close()
                PHASE = 'go-hold'
                held = Held(args, env, root)
                try:
                    held.expect(lambda line: line == b'CUSTODY-HELD')
                    require(b'CONTROLLED_OWNER_ISOLATED' in b''.join(held.lines), 'controlled Go owner')
                    PHASE = 'rust-busy'
                    require(json.loads(run_owned([rust, directory, 'busy'], base, root)) == {'busy': True},
                            'actual Rust exclusion refusal')
                    held.release(b'CUSTODY-RELEASED')
                finally:
                    held.close()
            rust_hold(directory, 'publish')
            raw = (directory / 'operation-reconciliation.json').read_bytes()
            require(raw == record('planned-owned-root'), 'exact Rust replacement bytes')
            (directory / 'expected-record').write_bytes(raw)
            go_once(directory, 'read')
            rust_hold(directory, 'record-read')
        for name, initial in [('rollback-legacy', LEGACY), ('rollback-v3', record('original-rollback-root'))]:
            directory = fixture(name, initial)
            rust_hold(directory, 'rollback')
            require((directory / 'operation-reconciliation.json').read_bytes() == initial,
                    'exact restored rollback preimage')
            go_once(directory, 'read')
            rust_hold(directory, 'record-read')
        directory = fixture('go-published')
        raw = record('go-published-root')
        (directory / 'replacement-record').write_bytes(raw)
        go_once(directory, 'publish', absent=True)
        require((directory / 'operation-reconciliation.json').read_bytes() == raw,
                'exact Go publication bytes')
        (directory / 'expected-record').write_bytes(raw)
        rust_hold(directory, 'record-read')
        rust_hold(directory, 'prepare')
        go_once(directory, 'read')
        # Deliberately terminate only the owned, already-observed read holder.
        # Job emptiness and the original process exit precede every reopen.
        crash_raw = record('crash-reader-root')
        directory = fixture('crash-reader', crash_raw)
        PHASE = 'crash-reader-hold'
        held = Held([rust, directory, 'record-read'], base, root)
        try:
            held.expect(lambda line: json.loads(line) == {'recordPresent': True, 'publicationQualified': False})
            held.job.terminate_observed_holder()
            held.job = None
        finally:
            held.close()
        require((directory / 'operation-reconciliation.json').read_bytes() == crash_raw, 'crashed reader preimage')
        go_once(directory, 'read')
        rust_hold(directory, 'record-read')
        for phase in ('crash-captured', 'crash-applied'):
            crash_raw = record('crash-write-root')
            directory = fixture(phase, crash_raw)
            PHASE = 'crash-writer-hold'
            held = Held([rust, directory, phase], base, root)
            try:
                held.expect(lambda line: json.loads(line) == {'prepared': True, 'recordApplied': False})
                held.proc.stdin.write(b'x')
                held.proc.stdin.flush()
                held.expect(lambda line: json.loads(line) == {'captured': True, 'replacementApplied': phase == 'crash-applied'})
                held.job.terminate_observed_holder()
                held.job = None
            finally:
                held.close()
            PHASE = 'crash-snapshot'
            marker = directory / 'operation-reconciliation.json.publication'
            require(marker.is_dir(), 'crash publication marker')
            def frozen():
                result = {}
                for path in directory.rglob('*'):
                    require(not (path.lstat().st_file_attributes & 0x400), 'crash fixture links')
                    name = str(path.relative_to(directory))
                    if path.is_file():
                        result[name] = ('file', hashlib.sha256(path.read_bytes()).hexdigest())
                    elif path.is_dir():
                        result[name] = ('directory', None)
                    else:
                        raise ValueError('crash fixture type')
                return result
            before = frozen()
            captured_hashes = [entry[1] for name, entry in before.items()
                               if entry[0] == 'file' and name.startswith('.operation-reconciliation-')
                               and '/' not in name and '\\' not in name]
            require(hashlib.sha256(crash_raw).hexdigest() in captured_hashes, 'crash original preserved')
            current = directory / 'operation-reconciliation.json'
            if phase == 'crash-captured':
                require(not current.exists(), 'crash capture namespace')
            else:
                require(current.read_bytes() == record('planned-owned-root'), 'crash replacement bytes')
            PHASE = 'crash-reopen'
            require(json.loads(run_owned([rust, directory, 'busy'], base, root)) == {'busy': True}, 'crash reopen refused')
            PHASE = 'crash-reducer'
            out = run_owned([tui_tests[0], '--exact', 'durable::windows_tests::child_refuses_crashed_publication',
                             '--nocapture'], dict(base, TUI374_CRASH_ROOT=str(directory)), root)
            require(b'CRASHED_PUBLICATION_BLOCKED' in out and b'1 passed; 0 failed; 0 ignored;' in out,
                    'crash reducer blocked')
            require(marker.is_dir() and frozen() == before, 'crash fixture unchanged')
        SCENARIO = 'guarded-clear'
        PHASE = 'guarded-clear'
        clear = root / 'guarded-clear'
        clear.mkdir()
        (clear / '.owned-publication').write_bytes(b'generated-publication-v1')
        out = run_owned([str(tests[0]), '--exact',
                       'custody::windows_native::preparation::publication::tests::child_guarded_clear',
                       '--nocapture', '--test-threads=1'], dict(base,
                       TUI374_WINDOWS_CLEAR_ROOT=str(clear), TUI374_WINDOWS_CLEAR_MODE='fresh'), root)
        require(b'1 passed' in out, 'actual SDK guarded clear helper')
        directory = clear / 'service-lasso-tui'
        (directory / '.owned-custody-fixture').write_bytes(MARKER)
        go_once(directory, 'read', absent=True)
        parent_after, _ = owner_classes({})
        require(parent_id == parent_token_id() and parent_before == parent_after, 'parent token unchanged')
        require(source() == revision, 'source drift')
        passed = True
        print(json.dumps(dict(host='windows-' + target, sourceRevision=revision, qualified=False, scope='generated-storage-interop',
                              rustToGo=3, goToRust=1, rollbackToGo=2, mutualExclusion=True, guardedClearToGo=True,
                              nativeHelperPathEmpty=True, nativeUI=False, controlledOwnerChoice=True,
                              helperCwdOutsideStore=True, freeGoReadBeforeExclusion=True,
                              freeRustReadBeforeExclusion=True,
                              crashedReaderReopen=True, crashDuringWrite=True,
                              crashWritePhases=['captured', 'replacement-applied'],
                              crashRefusedWithoutRepair=True, crashedReducerBlocked=True, crashHttpReplayTested=False,
                              ordinarySessionCoverage=False, fixtureDisposition="removed-after-success",
                              helperHashes={p.name: hashlib.sha256(p.read_bytes()).hexdigest()
                                            for p in [reference, rust, Path(tests[0]), Path(tui_tests[0])]})))
    finally:
        if passed:
            shutil.rmtree(root)
        else:
            print('Generated interop fixture is ephemeral and not exported')


if __name__ == '__main__':
    try:
        main()
    except BaseException as exc:
        allowed = {'target', 'source revision', 'source identity', 'source drift', 'owned helper command failed',
                   'exact native Rust example executable', 'exact native SDK test executable', 'exact native TUI test executable', 'controlled Go owner',
                   'actual Go reference receipt', 'actual Rust exclusion refusal', 'exact Rust replacement bytes',
                   'exact restored rollback preimage', 'exact Go publication bytes', 'actual SDK guarded clear helper',
                   'parent token unchanged', 'crashed reader preimage', 'crash publication marker', 'crash fixture links', 'crash fixture type',
                   'crash original preserved', 'crash reducer blocked', 'crash capture namespace', 'crash replacement bytes', 'crash reopen refused', 'crash fixture unchanged', 'owned crash holder not live', 'owned crash exit mismatch', 'positive helper release', 'release receipt', 'owned helper',
                   'private token', 'private descriptor', 'private directory create', 'private file create',
                   'generated root required', 'controlled isolation unavailable', 'controlled token unavailable',
                   'controlled owner choice unavailable', 'controlled owner mismatch', 'controlled owner unavailable',
                   'controlled statistics unavailable', 'controlled user unavailable', 'controlled helper failure',
                   'Go custody unavailable', 'Go exclusion bypassed', 'Go reference mismatch'}
        reason = str(exc) if isinstance(exc, ValueError) and str(exc) in allowed else type(exc).__name__
        if reason not in allowed and reason not in {'OSError', 'TimeoutExpired', 'Empty', 'JSONDecodeError'}:
            reason = 'other'
        scenarios = {'setup', 'absent', 'legacy', 'v3', 'rollback-legacy', 'rollback-v3', 'go-published',
                     'crash-reader', 'crash-captured', 'crash-applied', 'guarded-clear'}
        phases = {'setup', 'fixture', 'crash-reader-hold', 'crash-writer-hold', 'crash-snapshot',
                  'crash-reopen', 'crash-reducer', 'go-busy', 'go-hold', 'go-read', 'go-publish', 'rust-publish', 'rust-rollback',
                  'rust-prepare', 'rust-record-read', 'rust-free', 'rust-busy', 'guarded-clear'}
        diagnostic = dict(qualified=False, scope='generated-storage-interop-failure', reason=reason,
                          scenario=SCENARIO if SCENARIO in scenarios else 'other',
                          phase=PHASE if PHASE in phases else 'other', fixtureDisposition='ephemeral-not-exported' if _evidence_dir else 'not-created')
        if os.environ.get('RUNNER_TEMP'):
            (Path(os.environ['RUNNER_TEMP']) / 'interop-failure.json').write_text(json.dumps(diagnostic), encoding='utf-8')
        print(json.dumps(diagnostic), file=sys.stderr)
        raise SystemExit(1)
