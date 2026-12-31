"""Read-only owner categories for objects made by the unchanged Go owner."""
import ctypes
from ctypes import wintypes
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
from windows_native_arch import image, native
from windows_owned_job import OwnedJob

REPO = Path(__file__).resolve().parents[2]
DISPOSITION = "not-created"


def require(value, reason):
    if not value:
        raise ValueError(reason)


def owner_classes(paths, require_go_acl=False):
    kernel = ctypes.WinDLL('kernel32', use_last_error=True)
    security = ctypes.WinDLL('advapi32', use_last_error=True)
    handle = wintypes.HANDLE
    kernel.CreateFileW.argtypes = [wintypes.LPCWSTR, wintypes.DWORD, wintypes.DWORD, ctypes.c_void_p,
                                  wintypes.DWORD, wintypes.DWORD, handle]
    kernel.CreateFileW.restype = handle
    kernel.GetCurrentProcess.restype = handle
    kernel.CloseHandle.argtypes = [handle]; kernel.CloseHandle.restype = wintypes.BOOL
    kernel.LocalFree.argtypes = [ctypes.c_void_p]; kernel.LocalFree.restype = ctypes.c_void_p
    class FileInfo(ctypes.Structure):
        _fields_ = [('attributes', wintypes.DWORD), ('created', wintypes.FILETIME), ('accessed', wintypes.FILETIME),
                    ('written', wintypes.FILETIME), ('volume', wintypes.DWORD), ('sizeHigh', wintypes.DWORD),
                    ('sizeLow', wintypes.DWORD), ('links', wintypes.DWORD), ('indexHigh', wintypes.DWORD),
                    ('indexLow', wintypes.DWORD)]
    kernel.GetFileInformationByHandle.argtypes = [handle, ctypes.POINTER(FileInfo)]
    kernel.GetFileInformationByHandle.restype = wintypes.BOOL
    security.OpenProcessToken.argtypes = [handle, wintypes.DWORD, ctypes.POINTER(handle)]
    security.GetTokenInformation.argtypes = [handle, ctypes.c_int, ctypes.c_void_p, wintypes.DWORD, ctypes.POINTER(wintypes.DWORD)]
    security.GetSecurityInfo.argtypes = [handle, ctypes.c_int, wintypes.DWORD, ctypes.POINTER(ctypes.c_void_p),
                                         ctypes.c_void_p, ctypes.POINTER(ctypes.c_void_p), ctypes.c_void_p,
                                         ctypes.POINTER(ctypes.c_void_p)]
    security.ConvertSecurityDescriptorToStringSecurityDescriptorW.argtypes = [ctypes.c_void_p, wintypes.DWORD,
        wintypes.DWORD, ctypes.POINTER(ctypes.c_void_p), ctypes.POINTER(wintypes.DWORD)]
    security.GetSecurityDescriptorLength.argtypes = [ctypes.c_void_p]
    security.GetSecurityDescriptorLength.restype = wintypes.DWORD
    security.EqualSid.argtypes = [ctypes.c_void_p, ctypes.c_void_p]
    security.IsWellKnownSid.argtypes = [ctypes.c_void_p, ctypes.c_int]
    token = handle()
    require(security.OpenProcessToken(kernel.GetCurrentProcess(), 8, ctypes.byref(token)) != 0, 'token')
    try:
        def token_info(kind):
            length = wintypes.DWORD()
            security.GetTokenInformation(token, kind, None, 0, ctypes.byref(length))
            require(0 < length.value <= 65536, 'token information')
            data = ctypes.create_string_buffer(length.value)
            require(security.GetTokenInformation(token, kind, data, length, ctypes.byref(length)) != 0, 'token information')
            return data, ctypes.cast(data, ctypes.POINTER(ctypes.c_void_p))[0]
        user_buffer, user = token_info(1)
        owner_buffer, default_owner = token_info(4)
        require(user and default_owner, 'token identity')
        def classify(sid):
            return ('current-user' if security.EqualSid(sid, user) else
                    'administrators' if security.IsWellKnownSid(sid, 26) else 'other')
        elevation = wintypes.DWORD()
        elevation_size = wintypes.DWORD()
        elevation_ok = security.GetTokenInformation(token, 20, ctypes.byref(elevation),
                                                   ctypes.sizeof(elevation), ctypes.byref(elevation_size)) != 0
        level = ('elevated' if elevation.value else 'non-elevated') if elevation_ok else 'unavailable'
        token_default = classify(default_owner)
        result = {'tokenDefault': token_default, 'processElevation': level,
                  'ordinarySameUserSession': 'observed' if level == 'non-elevated' and token_default == 'current-user'
                  else 'not-observed'}
        evidence = {}
        for label, path in paths.items():
            file = kernel.CreateFileW(str(path), 0x20080, 7, None, 3, 0x02200000, None)
            require(file and file != ctypes.c_void_p(-1).value, 'object handle')
            descriptor, owner, dacl = ctypes.c_void_p(), ctypes.c_void_p(), ctypes.c_void_p()
            try:
                info = FileInfo()
                require(kernel.GetFileInformationByHandle(file, ctypes.byref(info)) != 0
                        and not (info.attributes & 0x400), 'object identity')
                status = security.GetSecurityInfo(file, 1, 1 | 4, ctypes.byref(owner), None,
                                                  ctypes.byref(dacl), None, ctypes.byref(descriptor))
                require(status == 0 and owner.value and descriptor.value, 'object owner')
                if require_go_acl:
                    rendered = ctypes.c_void_p()
                    require(security.ConvertSecurityDescriptorToStringSecurityDescriptorW(
                        descriptor, 1, 4, ctypes.byref(rendered), None) != 0 and rendered.value, 'Go descriptor')
                    try:
                        require(ctypes.wstring_at(rendered) == 'D:P(A;;FA;;;SY)(A;;FA;;;OW)', 'Go descriptor')
                    finally:
                        require(not kernel.LocalFree(rendered), 'descriptor release')
                size = security.GetSecurityDescriptorLength(descriptor)
                require(0 < size <= 65536, 'descriptor bounds')
                result[label] = classify(owner)
                evidence[label] = dict(identity=(info.volume, info.indexHigh, info.indexLow, info.attributes),
                                       descriptor=hashlib.sha256(ctypes.string_at(descriptor, size)).hexdigest())
            finally:
                if descriptor.value:
                    require(not kernel.LocalFree(descriptor), 'descriptor release')
                require(kernel.CloseHandle(file) != 0, 'object release')
        return result, evidence
    finally:
        require(kernel.CloseHandle(token) != 0, 'token release')


def parent_token_id():
    kernel = ctypes.WinDLL('kernel32', use_last_error=True)
    security = ctypes.WinDLL('advapi32', use_last_error=True)
    kernel.GetCurrentProcess.restype = wintypes.HANDLE
    kernel.CloseHandle.argtypes = [wintypes.HANDLE]
    security.OpenProcessToken.argtypes = [wintypes.HANDLE, wintypes.DWORD, ctypes.POINTER(wintypes.HANDLE)]
    security.GetTokenInformation.argtypes = [wintypes.HANDLE, ctypes.c_int, ctypes.c_void_p, wintypes.DWORD, ctypes.POINTER(wintypes.DWORD)]
    token = wintypes.HANDLE()
    require(security.OpenProcessToken(kernel.GetCurrentProcess(), 8, ctypes.byref(token)) != 0, 'token')
    try:
        size = wintypes.DWORD()
        security.GetTokenInformation(token, 10, None, 0, ctypes.byref(size))
        require(8 <= size.value <= 65536, 'token information')
        data = ctypes.create_string_buffer(size.value)
        require(security.GetTokenInformation(token, 10, data, size, ctypes.byref(size)) != 0, 'token information')
        low, high = (ctypes.c_uint32 * 2).from_buffer(data)
        return f'{high:08x}{low:08x}'
    finally:
        require(kernel.CloseHandle(token) != 0, 'token release')


def run_owned(argv, env, cwd, controlled=False):
    job = OwnedJob(argv, cwd=cwd, env=env, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    try:
        stdout, stderr = job.process.communicate(timeout=90)
        if controlled and job.process.returncode != 0:
            bounded = stdout[:65536] + stderr[:65536]
            reasons = {
                b'fixture token isolation unavailable': 'controlled isolation unavailable',
                b'fixture token unavailable': 'controlled token unavailable',
                b'fixture owner choice unavailable': 'controlled owner choice unavailable',
                b'fixture owner mismatch': 'controlled owner mismatch',
                b'fixture owner unavailable': 'controlled owner unavailable',
                b'token statistics unavailable': 'controlled statistics unavailable',
                b'token user unavailable': 'controlled user unavailable',
                b'native Go custody unavailable': 'Go custody unavailable',
                b'foreign original exclusion was bypassed': 'Go exclusion bypassed',
                b'exact reference read mismatch': 'Go reference mismatch',
            }
            raise ValueError(next((reason for marker, reason in reasons.items() if marker in bounded), 'controlled helper failure'))
        require(job.process.returncode == 0 and len(stdout) <= 65536 and len(stderr) <= 65536, 'owned helper')
        job.wait_empty([], 20)
        job.close(); job = None
        return stdout
    finally:
        if job is not None:
            job.abort([])


def main():
    global DISPOSITION
    require(len(sys.argv) == 2 and sys.argv[1] in ('x64', 'arm64'), 'target')
    target = sys.argv[1]
    go_arch = native(target)
    revision = subprocess.check_output(['git', 'rev-parse', 'HEAD'], cwd=REPO, text=True, timeout=20).strip()
    require(revision == os.environ['TEST_SOURCE_SHA'], 'source identity')
    require(not subprocess.check_output(['git', 'status', '--porcelain', '--untracked-files=all'], cwd=REPO, text=True), 'source drift')
    root = Path(tempfile.mkdtemp(prefix='tui374-go-owner-', dir=os.environ['RUNNER_TEMP']))
    DISPOSITION = 'ephemeral-not-exported'
    try:
        (root / '.owner-probe').write_bytes(b'generated-go-owner-probe-v1')
        overlay = root / 'overlay.json'
        overlay.write_text(json.dumps({'Replace': {str(REPO / 'internal/app/zz_rust_owner_probe_test.go'):
                                                   str(REPO / 'rust/tests/fixtures/go_owner_probe.go.txt')}}))
        reference = root / 'go-owner-reference.exe'
        env = dict(os.environ, GOOS='windows', GOARCH=go_arch, CGO_ENABLED='0', GOWORK='off')
        build = subprocess.run(['go', 'test', '-mod=readonly', '-overlay', str(overlay), '-c', '-o', str(reference),
                                './internal/app'], cwd=REPO, env=env, capture_output=True, timeout=900)
        require(build.returncode == 0, 'reference build')
        image(reference, target)
        child_env = {k: os.environ[k] for k in ('SystemRoot', 'WINDIR') if k in os.environ}
        child_env.update(PATH='', HOME=str(root), USERPROFILE=str(root), TEMP=str(root), TMP=str(root),
                         TUI374_GO_OWNER_ROOT=str(root))
        go_output = run_owned([str(reference), '-test.run=^TestNativeGoOwnerProbe$', '-test.v'], child_env, root)
        require(b'GO_OWNER_PROBE_OK' in go_output, 'Go owner probe')
        directory = root / 'service-lasso-tui'
        files = dict(custody=directory / 'operation-reconciliation.json.custody',
                     record=directory / 'operation-reconciliation.json')
        owners, evidence = owner_classes(dict(directory=directory, **files))
        before = {name: hashlib.sha256(path.read_bytes()).hexdigest() for name, path in files.items()}
        names = sorted(path.name for path in directory.iterdir())
        triple = {'x64': 'x86_64-pc-windows-msvc', 'arm64': 'aarch64-pc-windows-msvc'}[target]
        built = subprocess.run(['cargo', '+stable', 'build', '--locked', '--target', triple, '-p', 'lasso-core',
                                '--example', 'go_owner_read_probe', '--message-format=json'], cwd=REPO / 'rust',
                               capture_output=True, timeout=1200)
        require(built.returncode == 0 and len(built.stdout) <= 64 * 1024 * 1024, 'Rust probe build')
        artifacts = [json.loads(line)['executable'] for line in built.stdout.splitlines()
                     if json.loads(line).get('reason') == 'compiler-artifact'
                     and json.loads(line).get('target', {}).get('name') == 'go_owner_read_probe'
                     and json.loads(line).get('executable')]
        require(len(artifacts) == 1, 'Rust probe image')
        rust = Path(artifacts[0]).resolve(strict=True)
        require(rust.is_relative_to(Path(os.environ['CARGO_TARGET_DIR']).resolve(strict=True)), 'Rust probe image')
        image(rust, target)
        rust_output = run_owned([str(rust), str(root)], child_env, root)
        admission = json.loads(rust_output)
        require(admission in ({'admission': 'accepted'}, {'admission': 'refused'}), 'Rust admission')
        require((admission['admission'] == 'accepted') == all(owners[name] == 'current-user' for name in files | {'directory': None}),
                'owner admission')
        owners_after, evidence_after = owner_classes(dict(directory=directory, **files))
        require(before == {name: hashlib.sha256(path.read_bytes()).hexdigest() for name, path in files.items()}
                and names == sorted(path.name for path in directory.iterdir()) and owners == owners_after
                and evidence == evidence_after, 'Go state preservation')
        require(not subprocess.check_output(['git', 'status', '--porcelain', '--untracked-files=all'], cwd=REPO, text=True), 'source drift')
        require(subprocess.check_output(['git', 'rev-parse', 'HEAD'], cwd=REPO, text=True).strip() == revision, 'source identity')
        stock_receipt = dict(qualified=False, scope='unchanged-go-stock-owner-control', host=target,
                             sourceRevision=revision, ownerClasses=owners, rustAdmission=admission['admission'],
                             recordAndCustodyBytesUnchanged=True, directoryNamesUnchanged=True,
                             ownerClassesUnchanged=True, observedIdentitiesUnchanged=True,
                             observedDescriptorsUnchanged=True, goJobEmpty=True, rustJobEmpty=True,
                             fixtureDisposition='ephemeral-not-exported')
        (Path(os.environ['RUNNER_TEMP']) / 'go-owner-stock.json').write_text(json.dumps(stock_receipt), encoding='utf-8')
        controlled = root / 'controlled'
        controlled.mkdir()
        (controlled / '.owner-probe').write_bytes(b'generated-go-owner-probe-v1')
        parent_before, _ = owner_classes({})
        parent_id = parent_token_id()
        controlled_env = dict(child_env, TUI374_GO_OWNER_ROOT=str(controlled), TUI374_CONTROLLED_OWNER='1',
                              TUI374_PARENT_TOKEN_ID=parent_id)
        controlled_output = run_owned([str(reference), '-test.run=^TestNativeGoOwnerProbe$', '-test.v'], controlled_env, controlled, controlled=True)
        require(b'GO_OWNER_PROBE_OK' in controlled_output and b'CONTROLLED_OWNER_ISOLATED' in controlled_output, 'controlled Go owner probe')
        parent_after, _ = owner_classes({})
        require(parent_token_id() == parent_id and parent_before == parent_after, 'parent token unchanged')
        controlled_dir = controlled / 'service-lasso-tui'
        controlled_files = dict(custody=controlled_dir / 'operation-reconciliation.json.custody',
                                record=controlled_dir / 'operation-reconciliation.json')
        controlled_owners, controlled_evidence = owner_classes(dict(directory=controlled_dir, **controlled_files), require_go_acl=True)
        require(all(controlled_owners[name] == 'current-user' for name in controlled_files | {'directory': None}), 'controlled object owner')
        controlled_before = {name: hashlib.sha256(path.read_bytes()).hexdigest() for name, path in controlled_files.items()}
        controlled_names = sorted(path.name for path in controlled_dir.iterdir())
        controlled_rust_output = run_owned([str(rust), str(controlled)], controlled_env, controlled)
        require(json.loads(controlled_rust_output) == {'admission': 'accepted'}, 'controlled Rust admission')
        controlled_owners_after, controlled_evidence_after = owner_classes(dict(directory=controlled_dir, **controlled_files), require_go_acl=True)
        require(controlled_before == {name: hashlib.sha256(path.read_bytes()).hexdigest() for name, path in controlled_files.items()}
                and controlled_names == sorted(path.name for path in controlled_dir.iterdir())
                and controlled_owners == controlled_owners_after and controlled_evidence == controlled_evidence_after,
                'controlled state preservation')
        require(not subprocess.check_output(['git', 'status', '--porcelain', '--untracked-files=all'], cwd=REPO, text=True), 'source drift')
        require(subprocess.check_output(['git', 'rev-parse', 'HEAD'], cwd=REPO, text=True).strip() == revision, 'source identity')
        digest = hashlib.sha256(reference.read_bytes()).hexdigest()
        shutil.rmtree(root)
        DISPOSITION = 'removed-after-success'
        print(json.dumps(dict(qualified=False, scope='unchanged-go-owner-diagnostic', host=target,
                              sourceRevision=revision, ownerClasses=owners, helperSha256=digest,
                              rustProbeSha256=hashlib.sha256(rust.read_bytes()).hexdigest(),
                              rustAdmission=admission['admission'], recordAndCustodyBytesUnchanged=True,
                              directoryNamesUnchanged=True, ownerClassesUnchanged=True,
                              observedIdentitiesUnchanged=True, observedDescriptorsUnchanged=True,
                              goJobEmpty=True, rustJobEmpty=True, controlledOwnerChoice='accepted',
                              controlledGoJobEmpty=True, controlledRustJobEmpty=True,
                              controlledOwnerAndGoDaclVerified=True, controlledParentUnchanged=True,
                              controlledOrdinarySessionCoverage=False, fixtureDisposition='removed-after-success'), separators=(',', ':')))
    finally:
        pass


if __name__ == '__main__':
    try:
        main()
    except BaseException as exc:
        allowed = {'target', 'source identity', 'source drift', 'reference build', 'Go owner probe', 'Rust probe build',
                   'Rust probe image', 'Rust admission', 'owner admission', 'Go state preservation', 'owned helper', 'token',
                   'token information', 'token identity', 'object handle', 'object identity', 'object owner',
                   'descriptor bounds', 'descriptor release', 'Go descriptor', 'controlled Go owner probe',
                   'controlled isolation unavailable', 'controlled token unavailable', 'controlled owner choice unavailable',
                   'controlled owner mismatch', 'controlled owner unavailable', 'controlled statistics unavailable',
                   'controlled user unavailable', 'controlled helper failure', 'Go custody unavailable',
                   'Go exclusion bypassed', 'Go reference mismatch',
                   'parent token unchanged', 'controlled object owner', 'controlled Rust admission', 'controlled state preservation',
                   'object release', 'token release', 'native Windows interpreter required', 'emulated or wrong native host',
                   'native Rust host required', 'native Go host required', 'native machine projection',
                   'PE image required', 'PE header required', 'native PE machine required'}
        reason = str(exc) if isinstance(exc, ValueError) and str(exc) in allowed else type(exc).__name__
        if reason not in allowed and reason not in {'OSError', 'TimeoutExpired', 'KeyError'}:
            reason = 'other'
        diagnostic = dict(qualified=False, scope='unchanged-go-owner-diagnostic-failure', reason=reason,
                          fixtureDisposition=DISPOSITION)
        if os.environ.get('RUNNER_TEMP'):
            (Path(os.environ['RUNNER_TEMP']) / 'go-owner-failure.json').write_text(json.dumps(diagnostic), encoding='utf-8')
        print(json.dumps(diagnostic), file=sys.stderr)
        raise SystemExit(1)
