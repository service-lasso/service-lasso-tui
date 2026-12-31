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

REPO = Path(__file__).resolve().parents[2]
DISPOSITION = "not-created"


def require(value, reason):
    if not value:
        raise ValueError(reason)


def owner_classes(paths):
    kernel = ctypes.WinDLL('kernel32', use_last_error=True)
    security = ctypes.WinDLL('advapi32', use_last_error=True)
    handle = wintypes.HANDLE
    kernel.CreateFileW.argtypes = [wintypes.LPCWSTR, wintypes.DWORD, wintypes.DWORD, ctypes.c_void_p,
                                  wintypes.DWORD, wintypes.DWORD, handle]
    kernel.CreateFileW.restype = handle
    kernel.GetCurrentProcess.restype = handle
    kernel.CloseHandle.argtypes = [handle]; kernel.CloseHandle.restype = wintypes.BOOL
    kernel.LocalFree.argtypes = [ctypes.c_void_p]; kernel.LocalFree.restype = ctypes.c_void_p
    security.OpenProcessToken.argtypes = [handle, wintypes.DWORD, ctypes.POINTER(handle)]
    security.GetTokenInformation.argtypes = [handle, ctypes.c_int, ctypes.c_void_p, wintypes.DWORD, ctypes.POINTER(wintypes.DWORD)]
    security.GetSecurityInfo.argtypes = [handle, ctypes.c_int, wintypes.DWORD, ctypes.POINTER(ctypes.c_void_p),
                                         ctypes.c_void_p, ctypes.c_void_p, ctypes.c_void_p, ctypes.POINTER(ctypes.c_void_p)]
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
        result = {'tokenDefault': classify(default_owner)}
        for label, path in paths.items():
            file = kernel.CreateFileW(str(path), 0x20000, 7, None, 3, 0x02200000, None)
            require(file and file != ctypes.c_void_p(-1).value, 'object handle')
            descriptor, owner = ctypes.c_void_p(), ctypes.c_void_p()
            try:
                status = security.GetSecurityInfo(file, 1, 1, ctypes.byref(owner), None, None, None, ctypes.byref(descriptor))
                require(status == 0 and owner.value and descriptor.value, 'object owner')
                result[label] = classify(owner)
            finally:
                if descriptor.value:
                    require(not kernel.LocalFree(descriptor), 'descriptor release')
                require(kernel.CloseHandle(file) != 0, 'object release')
        return result
    finally:
        require(kernel.CloseHandle(token) != 0, 'token release')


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
        result = subprocess.run([str(reference), '-test.run=^TestNativeGoOwnerProbe$', '-test.v'],
                                env=child_env, capture_output=True, timeout=60)
        require(result.returncode == 0 and b'GO_OWNER_PROBE_OK' in result.stdout and len(result.stdout) < 65536, 'Go owner probe')
        directory = root / 'service-lasso-tui'
        owners = owner_classes(dict(directory=directory, custody=directory / 'operation-reconciliation.json.custody',
                                    record=directory / 'operation-reconciliation.json'))
        require(not subprocess.check_output(['git', 'status', '--porcelain', '--untracked-files=all'], cwd=REPO, text=True), 'source drift')
        require(subprocess.check_output(['git', 'rev-parse', 'HEAD'], cwd=REPO, text=True).strip() == revision, 'source identity')
        digest = hashlib.sha256(reference.read_bytes()).hexdigest()
        shutil.rmtree(root)
        DISPOSITION = 'removed-after-success'
        print(json.dumps(dict(qualified=False, scope='unchanged-go-owner-diagnostic', host=target,
                              sourceRevision=revision, ownerClasses=owners, helperSha256=digest,
                              fixtureDisposition='removed-after-success'), separators=(',', ':')))
    finally:
        pass


if __name__ == '__main__':
    try:
        main()
    except BaseException as exc:
        allowed = {'target', 'source identity', 'source drift', 'reference build', 'Go owner probe', 'token',
                   'token information', 'token identity', 'object handle', 'object owner', 'descriptor release',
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
