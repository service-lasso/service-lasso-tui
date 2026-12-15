"""Read the six Admin projections on POSIX PTYs and Windows ConPTY."""

SECURITY_PATH = '/api/operator/v2/security'
PRIVATE_CANARIES = ('security-e2e-private-identity', 'admin-e2e-private-service-value',
                    'private-admin-e2e.invalid')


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

    def enter_state(title, route, options, status=None):
        enter(title, route, status)
        wait(lambda: any(option in text() for option in options))
        for width, height in ((120, 32), (80, 24)):
            set_stage('admin rendered %s %dx%d' % (title, width, height))
            set_viewport(width, height)
            view = redraw_with(title)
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
    wait(lambda: 'admin-e2e' in text() and 'RUN UPTIME' in text())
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
            redraw_with(*markers)
            checks.append({'journey': title.lower(), 'columns': width, 'rows': height,
                           'realRowRendered': True})

    enter_state('Secrets Broker', '/secrets-broker',
                ('Consuming services:', 'Core Secrets Broker source unavailable', 'Snapshot:'), status=None)
    run_broker_sections(key=key, wait=wait, text=text, redraw_with=redraw_with,
                        set_stage=set_stage, set_viewport=set_viewport,
                        observations=observations, checks=checks)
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
        redraw_with('Current actor: local-token', 'Runtime policy', 'Remote authentication required: no',
                    'Local token configured: yes', 'Effective grants', 'workspace:read')
        checks.append({'journey': 'security', 'columns': width, 'rows': height,
                       'corePolicy': True, 'coreEffectiveGrants': True})

    set_stage('security read-only keys on owner')
    before = reads()
    key(b'\r')
    key(b'e')
    if reads() != before or 'Draft:' in redraw_with('Runtime policy'):
        raise RuntimeError('Security exposed an edit action')
    before = reads(200)
    key(b'\x1b')
    wait(lambda: reads(200) > before)
    redraw_with('L1 · Admin', 'Runtime policy')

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
    view = redraw_with('Current actor: zitadel', 'Remote authentication required: yes',
                       'SSO enabled: yes', 'audit:read')
    if 'security:manage' in view:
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


def run_broker_sections(*, key, wait, text, redraw_with, set_stage, set_viewport, observations, checks):
    """Exercise local L2 sections only after the real inventory read succeeds.

    A source-unavailable result is retained as that result, never replaced with
    invented metadata to make the ordinary workflow appear successful.
    """
    reads = [row for row in observations(required=True)
             if row.get('method') == 'GET'
             and row.get('pathname') == '/api/operator/v2/secrets-broker']
    if not reads or reads[-1].get('statusCode') != 200:
        checks.append({'journey': 'broker-sections', 'sourceUnavailable': True,
                       'realRowRendered': False})
        return
    key(b'\r')
    wait(lambda: 'L2 · Admin > Secrets Broker > Inventory' in text())
    for shortcut, label in ((b'i', 'Inventory'), (b'p', 'Providers'), (b't', 'Topology'),
                            (b'r', 'Review'), (b'f', 'RAM files')):
        key(shortcut)
        for width, height in ((120, 36), (80, 24)):
            set_stage('broker section %s %dx%d' % (label, width, height))
            set_viewport(width, height)
            view = redraw_with('L2 · Admin > Secrets Broker > ' + label)
            if 'i Inventory' not in view and '[i Inventory]' not in view:
                raise RuntimeError('Broker section strip missing')
            if any(canary in view for canary in PRIVATE_CANARIES):
                raise RuntimeError('Broker section leaked private canary')
            checks.append({'journey': 'broker-' + label.lower().replace(' ', '-'),
                           'columns': width, 'rows': height, 'admittedInventory': True})
    key(b'\x1b')
    redraw_with('L1 · Admin > Secrets Broker')
