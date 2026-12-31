"""Exact-source native workspace test custody; outputs closed evidence only."""
import hashlib
import json
import os
import re
from pathlib import Path
import subprocess
import sys
from windows_native_arch import image, native

REPO = Path(__file__).resolve().parents[2]
LAST = {}
SECURITY = {}
TRIPLES = {'x64': 'x86_64-pc-windows-msvc', 'arm64': 'aarch64-pc-windows-msvc'}
DRIVER = 'custody::windows_native::preparation::driver::tests::'
ADAPTER = 'durable::windows_tests::'
SELECTED = {
    'lasso_core': [DRIVER + name for name in (
        'native_driver_publishes_absent_v2_and_v3_once_and_reopens_current_record',
        'native_driver_refuses_clear_and_previously_settled_manual_intent',
        'native_driver_refuses_manual_capture_without_reusing_its_success',
        'zero_selection_and_wrong_role_cannot_supply_native_driver_completion',
        'native_driver_caches_actual_success_reported_error_without_retry_or_release')] +
        ['custody::windows_native::security_check::tests::native_private_descriptor_controls_preserve_generated_bytes',
         'custody::windows_native::security_check::tests::native_store_refuses_nonprivate_existing_directory_without_mutation',
         'custody::windows_native::security_check::tests::native_created_store_uses_verified_current_user_owner',
         'custody::windows_native::security_check::tests::native_local_path_gate_rejects_remote_and_device_names_without_io'],
    'service-lasso-tui-rs': [ADAPTER + name for name in (
        'windows_config_selection_matches_go_and_rejects_nonabsolute',
        'native_shared_store_first_absence_publication_exclusion_and_reopen',
        'acknowledged_metadata_requires_the_original_held_admission',
        'lost_acknowledgement_retains_exclusion_without_inventing_a_root',
        'new_saved_metadata_is_observed_before_admission_and_never_overwritten',
        'actual_stale_preimage_failure_retains_acknowledged_root_and_foreign_bytes',
        'malformed_saved_bytes_remain_private_and_untouched',
        'native_shared_store_migrates_only_exact_legacy_root',
        'native_shared_store_clear_consumes_fresh_exact_root_permit',
        'native_shared_store_never_clears_unknown_root')],
}


def require(value, reason):
    if not value:
        raise ValueError(reason)


def source():
    revision = subprocess.check_output(['git', 'rev-parse', 'HEAD'], cwd=REPO, text=True, timeout=20).strip()
    require(revision == os.environ['TEST_SOURCE_SHA'], 'source identity')
    dirty = subprocess.check_output(['git', 'status', '--porcelain', '--untracked-files=all'], cwd=REPO, text=True, timeout=20)
    require(not dirty, 'source drift')
    return revision


def checked(args, *, cwd=REPO / 'rust', timeout=2400):
    stage = ('compile' if '--no-run' in args else 'doctest' if '--doc' in args else
             'test-list' if '--list' in args else 'selected-test' if '--exact' in args else 'workspace-tests')
    LAST.clear()
    LAST.update(stage=stage, compilerCodes=[], failedSelected=[], failedNative=[], otherFailures=False, privateRefusals=[], privateObjects=[], failureDetails=[], tokenOwner='unavailable', genericError=False, outputHash=None)
    result = subprocess.run(args, cwd=cwd, stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=timeout)
    raw = result.stdout + b'\n' + result.stderr
    LAST['outputHash'] = hashlib.sha256(raw).hexdigest()
    text = raw.decode('utf-8', 'replace')
    LAST['compilerCodes'] = sorted(set(re.findall(r'error\[(E[0-9]{4})\]', text)))[:16]
    known = [name for group in SELECTED.values() for name in group]
    LAST['failedSelected'] = sorted(name for name in known if re.search(r'test ' + re.escape(name) + r' \.\.\. FAILED', text))
    failed = set(re.findall(r'test ([A-Za-z0-9_:]+) \.\.\. FAILED', text))
    LAST['failedNative'] = sorted(name for name in failed if name.startswith(('custody::windows_native::', 'durable::windows_tests::')))[:64]
    LAST['otherFailures'] = any(name not in LAST['failedNative'] for name in failed)
    refusal_allowed = {'token-open', 'token-query', 'token-information', 'token-user-invalid', 'query-access-denied', 'query-failed',
                       'descriptor-invalid', 'owner-mismatch', 'null-dacl', 'acl-invalid', 'ace-query',
                       'ace-unsupported', 'ace-sid-invalid', 'foreign-sensitive-grant', 'query-release-uncertain'}
    object_allowed = {'created-in-call', 'existing-open', 'held-directory', 'held-custody', 'held-record', 'held-replacement'}
    LAST['privateRefusals'] = sorted(set(re.findall(r'TUI_PRIVATE_REFUSAL=([a-z-]+)', text)) & refusal_allowed)
    LAST['privateObjects'] = sorted(set(re.findall(r'TUI_PRIVATE_OBJECT=([a-z-]+)', text)) & object_allowed)
    owner_values = re.findall(r'\bCONTROL_TOKEN_OWNER=([a-z-]+)', text)
    if len(owner_values) == 1 and owner_values[0] in {'current-user', 'administrators', 'other'}:
        LAST['tokenOwner'] = owner_values[0]
    blocks = re.split(r'(?m)^---- ([A-Za-z0-9_:]+) stdout ----\s*$', text)
    for index in range(1, len(blocks) - 1, 2):
        name, block = blocks[index], blocks[index + 1]
        if name not in LAST['failedNative']:
            continue
        allowed_files = {'windows_private_fixture.rs', 'windows_native.rs', 'windows_security.rs',
                         'windows_prepare.rs', 'windows_publish.rs', 'windows_driver.rs', 'windows_rollback.rs',
                         'durable_windows_tests.rs'}
        matches = re.findall(r'([A-Za-z0-9_]+\.rs):([0-9]{1,5}):[0-9]+', block)
        locations = sorted({(file, int(line)) for file, line in matches if file in allowed_files and int(line) <= 10000})
        kind = ('unwrap-error' if 'called `Result::unwrap()` on an `Err` value' in block else
                'assertion' if 'assertion failed' in block else 'panic' if 'panicked at' in block else 'unavailable')
        LAST['failureDetails'].append(dict(test=name,
            refusals=sorted(set(re.findall(r'TUI_PRIVATE_REFUSAL=([a-z-]+)', block)) & refusal_allowed),
            objects=sorted(set(re.findall(r'TUI_PRIVATE_OBJECT=([a-z-]+)', block)) & object_allowed),
            panicKind=kind, locations=[dict(file=file, line=line) for file, line in locations[:8]]))
    LAST['failureDetails'] = LAST['failureDetails'][:64]
    LAST['genericError'] = 'error:' in text or 'FAILED' in text
    require(result.returncode == 0 and len(result.stdout) <= 64 * 1024 * 1024
            and len(result.stderr) <= 16 * 1024 * 1024, 'test command')
    return result.stdout


def main():
    require(len(sys.argv) == 2 and sys.argv[1] in TRIPLES, 'target')
    target = sys.argv[1]
    native(target)
    revision = source()
    target_root = Path(os.environ['CARGO_TARGET_DIR'])
    target_root.mkdir(parents=True, exist_ok=True)
    target_root = target_root.resolve(strict=True)
    command = ['cargo', '+stable', 'test', '--locked', '--workspace', '--tests', '--target', TRIPLES[target]]
    artifacts = checked(command + ['--no-run', '--message-format=json'])
    binaries = {}
    hashes = {}
    for line in artifacts.splitlines():
        row = json.loads(line)
        if row.get('reason') != 'compiler-artifact' or not row.get('executable'):
            continue
        path = Path(row['executable']).resolve(strict=True)
        require(path.is_relative_to(target_root), 'test image location')
        image(path, target)
        hashes[str(path)] = hashlib.sha256(path.read_bytes()).hexdigest()
        name = row['target']['name']
        if row['profile']['test'] and name in SELECTED:
            require(name not in binaries, 'test executable ambiguity')
            binaries[name] = path
    require(set(binaries) == set(SELECTED) and hashes, 'test executable selection')
    for name, selected in SELECTED.items():
        listed = checked([str(binaries[name]), '--list'], timeout=60).decode('utf-8').splitlines()
        available = {line[:-6] for line in listed if line.endswith(': test')}
        require(all(test in available for test in selected), 'required test missing')
    security_name = 'custody::windows_native::security_check::tests::native_private_descriptor_controls_preserve_generated_bytes'
    security_output = checked([str(binaries['lasso_core']), '--exact', security_name,
                               '--test-threads=1', '--nocapture'], timeout=300).decode('utf-8')
    require('test result: ok. 1 passed; 0 failed; 0 ignored;' in security_output, 'required test result')
    labels = ('CONTROL_OBJECT_ACE', 'CONTROL_OWNER_MISMATCH', 'CONTROL_FIXTURE', 'CONTROL_TOKEN_OWNER')
    values = {label: re.findall(r'\b' + label + r'=([a-z-]+)', security_output) for label in labels}
    require(all(len(values[label]) == 1 for label in labels)
            and values[labels[0]][0] in {'passed', 'unavailable'}
            and values[labels[1]][0] in {'passed', 'unavailable'}
            and values[labels[2]][0] in {'removed', 'ephemeral-not-exported'}
            and values[labels[3]][0] in {'current-user', 'administrators', 'other'}, 'security control result')
    SECURITY.update({label: values[label][0] for label in labels})
    checked(command)
    doctests = checked(['cargo', '+stable', 'test', '--locked', '--workspace', '--doc', '--target', TRIPLES[target]])
    require(b'test result: ok. 9 passed; 0 failed; 0 ignored;' in doctests, 'required doctest result')
    for name, selected in SELECTED.items():
        executable = binaries[name]
        for test in selected:
            if test == security_name:
                continue
            output = checked([str(executable), '--exact', test, '--test-threads=1', '--nocapture'], timeout=300).decode('utf-8')
            require('test result: ok. 1 passed; 0 failed; 0 ignored;' in output, 'required test result')
    require(all(hashlib.sha256(Path(path).read_bytes()).hexdigest() == digest for path, digest in hashes.items()),
            'test image drift')
    require(source() == revision, 'source drift')
    print(json.dumps(dict(qualified=False, scope='windows-native-generated-workspace', host=target,
                          sourceRevision=revision, rustHost=TRIPLES[target], verifiedPeImages=len(hashes),
                          driverTests=5, securityTests=4, securityControls=SECURITY,
                          adapterTests=len(SELECTED['service-lasso-tui-rs']), docTests=9,
                          testImageHashes=sorted(hashes.values()), nativeUI=False), separators=(',', ':')))


if __name__ == '__main__':
    try:
        main()
    except BaseException as exc:
        allowed = {'target', 'source identity', 'source drift', 'test command', 'test image location',
                   'test executable ambiguity', 'test executable selection', 'required test missing',
                   'required test result', 'required doctest result', 'security control result', 'test image drift', 'native Windows interpreter required',
                   'emulated or wrong native host', 'native Rust host required', 'native Go host required',
                   'native machine projection', 'PE image required', 'PE header required', 'native PE machine required'}
        reason = str(exc) if isinstance(exc, ValueError) and str(exc) in allowed else type(exc).__name__
        if reason not in allowed and reason not in {'OSError', 'TimeoutExpired', 'KeyError'}:
            reason = 'other'
        diagnostic = dict(qualified=False, scope='windows-native-workspace-failure', reason=reason,
                          stage=LAST.get('stage', 'setup'), compilerCodes=LAST.get('compilerCodes', []),
                          failedSelected=LAST.get('failedSelected', []), failedNative=LAST.get('failedNative', []),
                          otherFailures=LAST.get('otherFailures', False), privateRefusals=LAST.get('privateRefusals', []),
                          privateObjects=LAST.get('privateObjects', []), failureDetails=LAST.get('failureDetails', []),
                          tokenOwner=LAST.get('tokenOwner', 'unavailable'), securityControls=SECURITY,
                          genericError=LAST.get('genericError', False),
                          outputHash=LAST.get('outputHash'), fixtureDisposition='ephemeral-not-exported')
        destination = os.environ.get('RUNNER_TEMP')
        if destination:
            (Path(destination) / 'workspace-failure.json').write_text(json.dumps(diagnostic), encoding='utf-8')
        print(json.dumps(diagnostic), file=sys.stderr)
        raise SystemExit(1)
