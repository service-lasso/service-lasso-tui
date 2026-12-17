"""Read the six Admin projections on POSIX PTYs and Windows ConPTY."""

import re

SECURITY_PATH = '/api/operator/v2/security'
DRAFT_STATUS = re.compile(
    r'\b(?:Editing(?=\s|$)|Review configuration changes|Review removal|Run declared action|'
    r'Run setup step|Edit metadata|(?:Start|Stop|Restart|Reload) service|Install|Configure|'
    r'Check updates|Download update|update install|inbox mark read|inbox set visibility|'
    r'queue defer|queue acknowledge|queue plan execute|runtime start all|runtime stop all|'
    r'runtime reload|runtime set autostart|service recovery doctor|service registration)\b')
PRIVATE_CANARIES = ('security-e2e-private-identity', 'admin-e2e-private-service-value',
                    'private-admin-e2e.invalid')


ADMIN_SCREEN_MARKERS = {
    'Security': ('Admin › Security', '▌ 5 Admin', '› Security'),
    'MCP': ('Admin › MCP', '▌ 5 Admin', '› MCP'),
    'Network': ('Admin › Network', '▌ 5 Admin', '› Network'),
    'Installed': ('Admin › Installed', '▌ 5 Admin', '› Installed'),
    'Routes': ('Admin › Routes', '▌ 5 Admin', '› Routes'),
    'Telemetry': ('Admin › Telemetry', '▌ 5 Admin', '› Telemetry'),
    'Secrets Broker': ('Admin › Secrets Broker', '▌ 5 Admin', '› Secrets'),
    'Register': ('Admin › Register', '▌ 5 Admin', '› Register'),
    'Catalog': ('▌ 4 Catalog',),
    'Instances': ('▌ 6 Instances',),
}


def admin_route_path(title, route=None):
    # Journeys may name their route with a leading slash for readability;
    # normalise it so observations always match the real Core pathname.
    return '/api/operator/v2/' + (route if route is not None else title.lower()).lstrip('/')


def set_mode(mode_file, value):
    # The parent owns the private file's ACL/mode; rewrite its bytes without
    # platform newline translation so Windows ConPTY sees the same identity.
    mode_file.write_text(value, encoding='utf-8', newline='')


def run_admin_journey(*, mode_file, key, wait, text, redraw_with,
                      set_stage, set_viewport, observations, checks):
    def reads(path, status=200):
        return sum(row.get('method') == 'GET' and row.get('pathname') == path
                   and (status is None or row.get('statusCode') == status)
                   for row in observations(required=True))

    def enter(title, route=None, status=200):
        path = admin_route_path(title, route)
        baseline = reads(path, status)
        set_stage('admin open palette for ' + title)
        key(b':')
        redraw_with('Command palette')
        key(title.encode('ascii'))
        redraw_with(('L1 · ' if title in ('Catalog', 'Instances') else 'L1 · Admin > ') + title)
        set_stage('admin Core read ' + title)
        key(b'\r')
        wait(lambda: reads(path, status) > baseline)
        wait(lambda: all(marker in text() for marker in ADMIN_SCREEN_MARKERS[title]))

    def enter_state(title, route, options, status=None):
        enter(title, route, status)
        wait(lambda: any(option in text() for option in options))
        for width, height in ((120, 32), (80, 24)):
            set_stage('admin rendered %s %dx%d' % (title, width, height))
            set_viewport(width, height)
            view = redraw_with(*ADMIN_SCREEN_MARKERS[title], title)
            if not any(option in view for option in options):
                view = text()
            if not any(option in view for option in options):
                raise RuntimeError('%s showed neither rows nor a real unavailable state' % title)
            for canary in PRIVATE_CANARIES:
                if canary in view:
                    raise RuntimeError('%s leaked a private canary' % title)
            checks.append({'journey': title.lower().replace(' ', '-'), 'columns': width, 'rows': height,
                           'realRowRendered': True})

    set_stage('admin stack readiness')
    wait(lambda: 'admin-e2e' in text() and 'Stack › Services' in text() and 'NAME' in text())
    run_security_journey(mode_file, enter, lambda status=None: reads(SECURITY_PATH, status),
                         key, wait, redraw_with, set_stage, set_viewport, checks)

    journeys = [
        ('MCP', '/mcp', ('MCP transport mode: read-only', 'Tool: service_lasso_list_services')),
        ('Network', '/network', ('admin-e2e: Admin Web (web)', 'port=18387')),
        ('Installed', '/installed', ('admin-e2e: Admin E2E [service]', '4.5.6', 'not installed')),
        ('Routes', '/routes', ('admin-e2e: Admin Web (web)', 'traefik port=18387', '[intent]')),
        ('Telemetry', '/telemetry', ('Exporter:', 'API requests:', 'HTTP 2xx:', 'Latency ')),
    ]
    for title, route, markers in journeys:
        enter(title, route)
        for width, height in ((120, 32), (80, 24)):
            set_stage('admin rendered %s %dx%d' % (title, width, height))
            set_viewport(width, height)
            redraw_with(*ADMIN_SCREEN_MARKERS[title], *markers)
            checks.append({'journey': title.lower(), 'columns': width, 'rows': height,
                           'realRowRendered': True})

    enter_state('Secrets Broker', '/secrets-broker',
                ('Consuming services:', 'Core Secrets Broker source unavailable', 'Snapshot:'), status=None)
    enter_state('Catalog', '/catalog',
                ('admin-e2e-package:', 'Core Catalog source unavailable', 'Snapshot:'), status=None)
    enter_state('Instances', '/instances',
                ('Service Lasso (sl_', 'Instances access denied', 'Core connection unavailable', 'Snapshot:'))


def run_security_journey(mode_file, enter, reads, key, wait, redraw_with, set_stage, set_viewport, checks):
    def refresh_success():
        baseline = reads(200)
        key(b'\x1b[15~')
        wait(lambda: reads(200) == baseline + 1)
        key(b'\x1b[H')

    enter('Security')

    for width, height in ((120, 32), (80, 24)):
        set_stage('security owner policy and grants %dx%d' % (width, height))
        set_viewport(width, height)
        key(b'\x1b[H')
        redraw_with(*ADMIN_SCREEN_MARKERS['Security'], 'Current actor: local-token', 'Runtime policy', 'Remote authentication required: no',
                    'Local token configured: yes', 'Effective grants', 'workspace:read')
        checks.append({'journey': 'security', 'columns': width, 'rows': height,
                       'corePolicy': True, 'coreEffectiveGrants': True})

    set_stage('security read-only keys on owner')
    before = reads()
    key(b'\r')
    key(b'e')
    if reads() != before:
        raise RuntimeError('Security exposed an edit action')
    if DRAFT_STATUS.search(redraw_with('Runtime policy')):
        raise RuntimeError('Security exposed an edit action')
    before = reads(200)
    key(b'\x1b')
    wait(lambda: reads(200) > before)
    redraw_with(*ADMIN_SCREEN_MARKERS['Security'], 'Runtime policy')

    set_stage('security actual next page and permission catalogue')
    before = reads(200)
    key(b'n')
    wait(lambda: reads(200) == before + 1)
    key(b'\x1b[F')
    redraw_with('Permission:', 'broker:resolve-scoped')
    checks.append({'journey': 'security', 'continuedCoreSnapshot': True, 'lastPermissionVisible': True})

    set_stage('security new owner snapshot before actor switch')
    refresh_success()
    redraw_with('Runtime policy')
    set_mode(mode_file, 'viewer')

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
    viewer_markers = ('Current actor: zitadel', 'Remote authentication required: yes',
                      'SSO enabled: yes', 'audit:read')
    view = redraw_with(*viewer_markers)
    if re.search(r'Current actor:\s*zitadel[^\n]*Effective grants:\s*audit:read', view) is None or 'Effective grants: security:manage' in view:
        # A resize can race the refresh response and concatenate the prior owner
        # frame with the viewer frame; require a fresh composed viewer frame.
        view = redraw_with(*viewer_markers)
    if re.search(r'Current actor:\s*zitadel[^\n]*Effective grants:\s*audit:read', view) is None:
        raise RuntimeError('The scoped viewer actor grants were not rendered')
    if 'Effective grants: security:manage' in view:
        raise RuntimeError('The viewer inherited an owner grant')
    checks.append({'journey': 'security', 'coreRejectedForeignCursor': True, 'scopedActorVisible': True})

    set_stage('security actual permission denial clears previous rows')
    set_mode(mode_file, 'denied')
    before = reads(403)
    key(b'\x1b[15~')
    wait(lambda: reads(403) == before + 1)
    view = redraw_with('Security access denied')
    if any(marker in view for marker in ('Runtime policy', 'Current actor:', 'Effective grants', 'Built-in group:')):
        raise RuntimeError('Retained Security rows were visible after denial')
    checks.append({'journey': 'security', 'corePermissionDenied': True, 'previousRowsHidden': True,
                   'readOnly': True})
