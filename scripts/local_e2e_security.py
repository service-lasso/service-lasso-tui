"""Read Security on real POSIX terminals and Windows ConPTY without saving frames."""

SECURITY_PATH = '/api/operator/v2/security'
PRIVATE_CANARY = 'SECURITY-E2E-PRIVATE-IDENTITY'


def run_security_journey(*, mode_file, key, wait, text, redraw_with,
                         set_stage, set_viewport, observations):
    def reads(status=None):
        return sum(row.get('method') == 'GET' and row.get('pathname') == SECURITY_PATH
                   and (status is None or row.get('statusCode') == status)
                   for row in observations(required=True))

    def enter_security():
        baseline = reads(200)
        key(b':')
        redraw_with('Command palette')
        key(b'Security')
        redraw_with('View Security')
        key(b'\r')
        wait(lambda: reads(200) == baseline + 1)

    def refresh_success():
        baseline = reads(200)
        key(b'r')
        wait(lambda: reads(200) == baseline + 1)
        key(b'\x1b[H')

    set_stage('security stack readiness')
    wait(lambda: 'Service Lasso' in text() and 'RUN UPTIME' in text())
    set_stage('security palette and owner read')
    enter_security()

    checks = []
    for width, height in ((120, 32), (80, 24)):
        set_stage('security owner policy and grants %dx%d' % (width, height))
        set_viewport(width, height)
        key(b'\x1b[H')
        view = redraw_with('Current actor: local-token')
        for marker in ('Runtime policy', 'Remote authentication required: no',
                       'Local token configured: yes', 'Effective grants', 'workspace:read'):
            if marker not in view:
                raise RuntimeError('Security owner policy or effective grants absent')
        checks.append({'journey': 'security', 'columns': width, 'rows': height,
                       'corePolicy': True, 'coreEffectiveGrants': True})

    set_stage('security read-only keys on owner')
    before = reads()
    key(b'\r')
    key(b'e')
    if reads() != before or 'Draft:' in redraw_with('Runtime policy'):
        raise RuntimeError('Security exposed an edit action')

    set_stage('security actual next page and permission catalogue')
    before = reads(200)
    key(b'n')
    wait(lambda: reads(200) == before + 1)
    key(b'\x1b[F')
    redraw_with('Permission: broker:resolve-scoped')
    checks.append({'journey': 'security', 'continuedCoreSnapshot': True, 'lastPermissionVisible': True})

    set_stage('security new owner snapshot before actor switch')
    refresh_success()
    redraw_with('Runtime policy')
    mode_file.write_text('viewer', encoding='utf-8')

    set_stage('security Core rejects another actor snapshot cursor')
    before = reads(409)
    key(b'n')
    wait(lambda: reads(409) == before + 1)
    redraw_with('Security snapshot is stale')
    before = reads()
    key(b'n')
    if reads() != before:
        raise RuntimeError('Security reused a stale cursor')

    set_stage('security actual scoped viewer policy')
    refresh_success()
    view = redraw_with('Current actor: zitadel')
    for marker in ('Remote authentication required: yes', 'SSO enabled: yes', 'audit:read'):
        if marker not in view:
            raise RuntimeError('Security viewer policy or scoped grants absent')
    if 'security:manage' in view:
        raise RuntimeError('The viewer inherited an owner grant')
    checks.append({'journey': 'security', 'coreRejectedForeignCursor': True, 'scopedActorVisible': True})

    set_stage('security actual permission denial clears previous rows')
    mode_file.write_text('denied', encoding='utf-8')
    before = reads(403)
    key(b'r')
    wait(lambda: reads(403) == before + 1)
    view = redraw_with('Security access denied')
    if any(marker in view for marker in ('Runtime policy', 'Current actor:', 'Effective grants', 'Built-in group:')):
        raise RuntimeError('Retained Security rows were visible after denial')
    if PRIVATE_CANARY in text():
        raise RuntimeError('A private Security identity entered the terminal')
    checks.append({'journey': 'security', 'corePermissionDenied': True, 'previousRowsHidden': True,
                   'identityRedacted': True})
    return checks
