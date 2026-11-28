// Deterministic declarations inside the backend fixture's already-owned root.
import {lstat, mkdir, realpath, writeFile} from 'node:fs/promises';
import path from 'node:path';
export async function seedOperatorForms(backendRoot, connection, writePrivate) {
  const services = path.join(backendRoot, 'services');
  const info = await lstat(services);
  if (!info.isDirectory() || info.isSymbolicLink() || await realpath(services) !== services) throw new Error('owned services root required');
  const root = path.join(services, 'operator-e2e');
  await mkdir(root, {mode: 0o700});
  const manifest = {
    id: 'operator-e2e', name: 'Operator E2E', description: 'Owned ordinary form fixture',
    executable: process.execPath, args: ['-e', 'process.exit(0)'],
    enabled: true, autostart: false,
    setup: {steps: {'write-marker': {description: 'Write owned setup marker', executable: process.execPath,
      args: ['-e', "require('node:fs').writeFileSync('setup-marker.txt','operator-e2e')"], rerun: 'always', timeoutSeconds: 5}}},
    actions: {'inspect-marker': {description: 'Inspect owned setup marker', mode: 'command', command: process.execPath,
      args: ['-e', "console.log('operator-e2e action')"]}},
    updates: {enabled: false, mode: 'disabled'},
  };
  await writePrivate(path.join(root, 'service.json'), JSON.stringify(manifest, null, 2) + '\n');
  const headers = {'x-service-lasso-admin-token': connection.token};
  for (const action of ['install', 'config']) {
    const response = await fetch(new URL(`/api/services/operator-e2e/${action}`, connection.url), {
      method: 'POST', headers, signal: AbortSignal.timeout(15000),
    });
    const result = await response.json();
    if (!response.ok || result.ok !== true) throw new Error('owned form fixture preparation failed');
  }
  return {serviceId: manifest.id, marker: path.join(root, 'setup-marker.txt')};
}
