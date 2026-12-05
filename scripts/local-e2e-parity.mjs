import path from 'node:path';
import { pathToFileURL } from 'node:url';
import { lstat, realpath } from 'node:fs/promises';

export const parityService = 'operator-parity';

export async function seedOperatorParity(coreRoot, backendRoot, connection, privacy) {
  const servicesRoot = path.join(backendRoot, 'services');
  const workspaceRoot = path.join(backendRoot, 'workspace');
  for (const root of [servicesRoot, workspaceRoot]) {
    const info = await lstat(root);
    const actual = await realpath(root);
    const match = process.platform === 'win32' ? actual.toLowerCase() === root.toLowerCase() : actual === root;
    if (!info.isDirectory() || info.isSymbolicLink() || !match) throw new Error('Owned parity fixture roots required');
  }
  const loadCore = relative => import(pathToFileURL(path.join(coreRoot, 'dist', relative)).href);
  const [
    { recordServiceHealthTransition },
    { upsertOperatorInboxItem },
    { upsertOperatorActionItem },
    { appendAuditEvent },
  ] = await Promise.all([
    loadCore('runtime/health/history.js'),
    loadCore('runtime/operator/inbox.js'),
    loadCore('runtime/operator/action-queue.js'),
    loadCore('runtime/audit/store.js'),
  ]);
  const serviceRoot = path.join(servicesRoot, parityService);
  await privacy.createPrivateDirectory(serviceRoot);
  const supportRoot = path.join(servicesRoot, 'parity-dependency');
  await privacy.createPrivateDirectory(supportRoot);
  const base = { enabled: true, autostart: false, executable: process.execPath, args: ['-e', '0'] };
  const manifest = {
    ...base, id: parityService, name: 'Operator Parity', description: 'Real projection fixture',
    depend_on: ['parity-dependency'],
    env: { PARITY_NORMAL: 'fixture-setting', PARITY_API_TOKEN: 'fixture-projection-private-sentinel' },
    endpoints: [{ id: 'web', label: 'Parity Web', kind: 'network', protocol: 'http', bind: '127.0.0.1',
      port: { default: 43219, strategy: 'fixed' } }],
    setup: { steps: { parity: { description: 'Record parity setup history', executable: process.execPath,
      args: ['-e', '0'], rerun: 'always' } } },
  };
  await privacy.writePrivateFile(path.join(supportRoot, 'service.json'), JSON.stringify({
    ...base, id: 'parity-dependency', name: 'Parity Dependency', description: 'Projection edge target',
  }));
  await privacy.writePrivateFile(path.join(serviceRoot, 'service.json'), JSON.stringify(manifest));
  await recordServiceHealthTransition({ serviceRoot, manifest }, { healthy: true, type: 'process', detail: 'Fixture observation' });
  await upsertOperatorInboxItem(workspaceRoot, {
    dedupeKey: 'operator-parity-inbox', title: 'Parity Inbox', summary: 'Parity Inbox row',
    type: 'service', source: 'service', severity: 'info', relatedTarget: { serviceId: parityService },
  });
  await upsertOperatorActionItem(workspaceRoot, {
    dedupeKey: 'operator-parity-queue', title: 'Parity Queue', summary: 'Parity Queue row', severity: 'warning',
    source: { kind: 'manual', serviceId: parityService, reference: null },
  });
  await appendAuditEvent({
    workspaceRoot, source: 'runtime', action: 'parity.read', actor: 'parity-fixture', serviceId: parityService,
    outcome: 'success', statusCode: 200, summary: 'Parity Audit row',
  });
  for (const action of ['install', 'config', 'setup/run/parity']) {
    const response = await fetch(new URL(`/api/services/${parityService}/${action}`, connection.url), {
      method: 'POST', headers: { 'content-type': 'application/json', 'x-service-lasso-admin-token': connection.token },
      body: JSON.stringify({ confirm: true }), signal: AbortSignal.timeout(15000),
    });
    if (!response.ok || !(await response.json()).ok) throw new Error(`Core parity fixture ${action} failed`);
  }
}
