// Deterministic declarations inside the backend fixture's already-owned root.
import {lstat, realpath} from 'node:fs/promises';
import path from 'node:path';
export async function seedOperatorForms(backendRoot, connection, privacy) {
  const {createPrivateDirectory, writePrivateFile: writePrivate} = privacy;
  const services = path.join(backendRoot, 'services');
  const info = await lstat(services);
  const resolved = await realpath(services);
  const samePath = process.platform === 'win32' ? path.normalize(resolved).toLowerCase() === path.normalize(services).toLowerCase() : resolved === services;
  if (!info.isDirectory() || info.isSymbolicLink() || !samePath) throw new Error('owned services root required');
  const root = path.join(services, 'operator-e2e');
  await createPrivateDirectory(root);
  const manifest = {
    id: 'operator-e2e', name: 'Operator E2E', description: 'Owned ordinary form fixture',
    executable: process.execPath, args: ['-e', 'setInterval(() => {}, 1000)'],
    enabled: true, autostart: false, healthcheck: {type: 'process'},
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
      method: 'POST', headers: { ...headers, 'content-type': 'application/json' },
      body: JSON.stringify({ confirm: true }), signal: AbortSignal.timeout(15000),
    });
    const result = await response.json();
    if (!response.ok || result.ok !== true) throw new Error('owned form fixture preparation failed');
  }
  const empty = path.join(services, 'operator-empty');
  await createPrivateDirectory(empty);
  await writePrivate(path.join(empty, 'service.json'), JSON.stringify({
    id: 'operator-empty', name: 'Operator Empty', description: 'Owned empty declaration fixture',
    executable: process.execPath, args: ['-e', 'process.exit(0)'], enabled: true, autostart: false,
  }, null, 2) + '\n');
  return {serviceId: manifest.id, marker: path.join(root, 'setup-marker.txt')};
}

export async function verifyOperatorForms(connection) {
  const forms = {};
  for (const suffix of ['config', 'setup', 'action', 'update', 'removal']) {
    const response = await fetch(new URL(`/api/operator/v2/services/operator-e2e/${suffix}-form`, connection.url), {
      headers: {'x-service-lasso-admin-token': connection.token}, signal: AbortSignal.timeout(5000),
    });
    const envelope = await response.json();
    if (!response.ok || envelope.contractVersion !== 'service-lasso-operator.v2' || envelope.data?.serviceId !== 'operator-e2e') {
      throw new Error('real typed form unavailable');
    }
    forms[suffix] = envelope.data;
  }
  const enabled = forms.config.fields.find(field => field.selector === 'enabled');
  if (enabled?.value !== true || enabled.type !== 'boolean' || enabled.readonly !== true ||
      !forms.setup.steps.some(step => step.stepId === 'write-marker' && step.availability.available) ||
      !forms.action.actions.some(action => action.actionId === 'inspect-marker' && !action.availability.available) ||
      forms.update.mode !== 'disabled' || forms.update.availability.available ||
      forms.removal.categories.length !== 6 || !forms.removal.categories.some(category => category.code === 'userdata' && category.disposition === 'retain')) {
    throw new Error('real form fixture facts disagree');
  }
  return {stage: 'form-contract', status: 'passed', scalarValueVerified: true, declaredSetupVerified: true,
    declaredActionUnavailable: true, updatesDisabled: true, retainedDataVerified: true};
}
