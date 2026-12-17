"""Hermetic released-service registration journey shared by the POSIX PTY and ConPTY drivers.

Core serves the approved release from its owned loopback fixture (service-lasso/service-lasso#2138),
so the positive path needs no network or credentials. The journey proves the refusals first, then
runs preview -> decline (no execute) -> preview -> exact phrase -> one execute -> operation readback
-> the registered service is visible from Core.
"""
import json
import pathlib
import re
import time

PHRASE = re.compile(rb'Confirmation phrase: (confirm [a-z-]+ [a-f0-9]{16,64})')


def run_register_journey(*, send, mark, since, wait_for, operator_http, observed_rows, operator_reads, checks, fixture_file):
    fixture = json.loads(pathlib.Path(fixture_file).read_text())
    repo, tag = fixture['repo'], fixture['tag']
    commit, sha, service_id = fixture['expectedCommit'], fixture['expectedManifestSha256'], fixture['serviceId']
    if not (re.fullmatch(r'[a-f0-9]{40}', commit) and re.fullmatch(r'[a-f0-9]{64}', sha) and re.fullmatch(r'[a-z0-9-]{1,64}', service_id)):
        raise RuntimeError('register fixture selection malformed')

    status, availability = operator_http('GET', '/api/operator/v2/register/availability')
    if status != 200:
        raise RuntimeError('register availability unavailable')
    availability_data = availability.get('data', {}) if isinstance(availability, dict) else {}
    allowlist = [row.get('repo') for row in availability_data.get('allowlist', []) if isinstance(row, dict)]
    if not allowlist or not all(isinstance(item, str) and '/' in item for item in allowlist):
        raise RuntimeError('register allowlist missing')
    if repo not in allowlist:
        raise RuntimeError('register fixture repository is not Core-approved')
    repo_index = allowlist.index(repo)

    def settle(seconds=.4):
        # A bare Esc followed at once by another key is read as Alt+key; let it land alone.
        until = time.monotonic() + seconds
        wait_for(lambda: time.monotonic() >= until, seconds + 2, 'register-settle')

    def execute_posts():
        return sum(1 for row in observed_rows()
                   if row.get('method') == 'POST' and row.get('pathname') == '/api/operator/v2/register/execute')

    def preview_posts():
        return sum(1 for row in observed_rows()
                   if row.get('method') == 'POST' and row.get('pathname') == '/api/operator/v2/register/preview'
                   and row.get('statusCode') == 200)

    before = mark()
    send(':')
    wait_for(lambda: b'Command palette' in since(before), 3, 'register-palette-visible')
    send('regis')
    wait_for(lambda: '> regis▏'.encode('utf-8') in since(before)
             and '> L1 · Admin > Register'.encode('utf-8') in since(before),
             3, 'register-palette-selection-visible')
    send('\r')
    wait_for(lambda: any(str(row.get('pathname', '')) == '/api/operator/v2/register/availability' for row in operator_reads()), 10, 'register-read')
    wait_for(lambda: all(marker.encode('utf-8') in since(before) for marker in ('Admin › Register', '▌ 5 Admin', '› Register')), 5, 'register-location')
    wait_for(lambda: allowlist[0].encode() in since(before), 5, 'register-allowlist-rendered')

    # The L1 peer first opens its selected repository at L2, then its task.
    send('\r')
    wait_for(lambda: 'L2 · Admin > Register'.encode('utf-8') in since(before), 3, 'register-item-visible')
    # A malformed commit is refused locally before any Core request.
    send('\r')
    wait_for(lambda: b'Register released service' in since(before), 3, 'register-form-visible')
    send('\t')
    send('v1.0.0')
    send('\t')
    send('not-a-commit')
    send('\t')
    send('a' * 64)
    send('\r')
    wait_for(lambda: b'lowercase 40-character commit SHA' in since(before), 3, 'register-client-refusal')
    send('\x1b')
    settle()

    # Core refuses an unapproved repository even when the client is bypassed.
    refusal, _ = operator_http('POST', '/api/operator/v2/register/preview', {
        'expectedRevision': availability_data.get('expectedRevision'),
        'repo': 'service-lasso/not-approved', 'tag': 'v1.0.0',
        'expectedCommit': 'b' * 40, 'expectedManifestSha256': 'a' * 64,
    })
    if refusal not in (400, 403):
        raise RuntimeError('Core accepted an unapproved registration selection')
    if execute_posts() != 0:
        raise RuntimeError('registration refusals dispatched an execute')

    def fill_and_preview(label):
        start = mark()
        prior = preview_posts()
        send('\r')
        wait_for(lambda: b'Register released service' in since(start), 5, label + '-form-visible')
        for _ in range(repo_index):
            send('\x1b[B')
        wait_for(lambda: ('Repository: ' + repo).encode() in since(start), 5, label + '-repository-selected')
        send('\t')
        send(tag)
        send('\t')
        send(commit)
        send('\t')
        send(sha)
        send('\r')
        wait_for(lambda: preview_posts() > prior and PHRASE.search(since(start)) is not None
                 and ('Target service: ' + service_id).encode() in since(start), 20, label + '-preview-rendered')
        return PHRASE.findall(since(start))[-1].decode('ascii'), start

    _, _ = fill_and_preview('register-decline')
    send('\x1b')
    settle(.6)
    if execute_posts() != 0:
        raise RuntimeError('declined registration dispatched an execute')
    # Do not read the target before execute: an operator/v2 projection read would be
    # snapshotted and could mask the registration that follows.
    gone, _ = operator_http('GET', '/api/services/' + service_id)
    if gone == 200:
        raise RuntimeError('declined registration changed the services root')

    phrase, start = fill_and_preview('register-confirm')
    send(phrase)
    send('\r')
    wait_for(lambda: execute_posts() == 1, 20, 'register-execute')
    wait_for(lambda: b'service_registration succeeded/' in since(start), 30, 'register-operation-readback')
    registered = [None]

    def visible():
        registered[0], body = operator_http('GET', '/api/services/' + service_id)
        return registered[0] == 200 and isinstance(body, dict) and body.get('service', {}).get('id') == service_id
    wait_for(visible, 20, 'register-service-visible')
    # The observation file is rewritten while Core serves requests; a torn read
    # parses as no rows, so re-read until the settled count is observed.
    wait_for(lambda: execute_posts() == 1, 5, 'register-single-execute')
    checks.append({'journey': 'register', 'availabilityRendered': True, 'allowlistCount': len(allowlist),
                   'malformedRefused': True, 'coreRefusalStatus': refusal, 'declinedWithoutExecute': True,
                   'confirmedOperationReadback': True, 'executePosts': 1, 'registeredServiceId': service_id,
                   'hermeticReleaseSource': 'core-owned-loopback-fixture'})
