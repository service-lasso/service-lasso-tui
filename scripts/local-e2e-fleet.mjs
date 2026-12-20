import { lstat, readdir, readFile, realpath, rename } from 'node:fs/promises';
import path from 'node:path';

const ids = ['z-fleet-dependency', 'a-fleet-dependent'];
const previousFixtures = new Set(['operator-e2e', 'operator-empty', 'operator-cancel', 'operator-no-cancel', 'operator-parity', 'parity-dependency', 'operator-logs']);
// #208 adds a disposable removal fixture. It is absent after a successful
// POSIX removal and leaves Core's private custody directory in its place;
// Windows keeps the fixture because removal stays unavailable there.
// #236: the shipped-path catalog install leaves the owned `catalog-e2e`
// service from Core's offline fixture catalog.
// #239: the v2 driver registers `register-e2e` from Core's loopback release fixture.
const optionalRemovalFixtures = new Set(['operator-removal', '.service-lasso-removed', 'catalog-e2e', 'register-e2e']);
const custodyDirectory = '.service-lasso-removed';

export async function ownedDirectory(directory) {
  const info = await lstat(directory);
  const resolved = await realpath(directory);
  const canonical = process.platform === 'win32' ? value => path.normalize(value).toLowerCase() : value => value;
  if (!info.isDirectory() || info.isSymbolicLink() || canonical(resolved) !== canonical(directory)) {
    throw new Error('Owned fleet fixture directory required');
  }
}

async function runtimeRequest(connection, resource, body) {
  const response = await fetch(new URL(resource, connection.url), {
    headers: {'x-service-lasso-admin-token': connection.token, 'content-type': 'application/json'},
    ...(body === undefined ? {} : {method: 'POST', body: JSON.stringify(body)}),
    signal: AbortSignal.timeout(15_000),
  });
  if (!response.ok) throw new Error('Owned fleet fixture request failed');
  return response.json();
}

export async function seedOperatorFleet(backendRoot, connection, privacy, priorFixturesExpected = true) {
  const services = path.join(backendRoot, 'services');
  await ownedDirectory(services);
  if (priorFixturesExpected) {
    // Earlier modes use different owned/generated definitions. Park those
    // fixtures intact so that the complete fleet under test contains just
    // the declared dependency pair.
    const parking = path.join(backendRoot, 'fleet-prior-fixtures');
    await privacy.createPrivateDirectory(parking);
    const entries = await readdir(services);
    const allowed = new Set([...previousFixtures, ...optionalRemovalFixtures]);
    if (entries.some(id => !allowed.has(id)) || [...previousFixtures].some(id => !entries.includes(id))) {
      throw new Error('Fleet fixture inventory did not match earlier test-owned definitions');
    }
    for (const id of entries) {
      const directory = path.join(services, id);
      await ownedDirectory(directory);
      if (id === custodyDirectory) {
        await rename(directory, path.join(parking, 'removed-custody'));
        continue;
      }
      const manifest = path.join(directory, 'service.json');
      const file = await lstat(manifest);
      if (!file.isFile() || file.isSymbolicLink() || JSON.parse(await readFile(manifest, 'utf8')).id !== id) {
        throw new Error('Earlier fixture identity changed');
      }
      await rename(directory, path.join(parking, id));
    }
  } else if ((await readdir(services)).length > 0) {
    throw new Error('Fleet-only fixture requires an empty owned catalog');
  }

  const orderFile = path.join(backendRoot, 'fleet-process-order.txt');
  const doctorFile = path.join(backendRoot, 'fleet-doctor-count.txt');
  await privacy.writePrivateFile(orderFile, '');
  await privacy.writePrivateFile(doctorFile, '');
  for (const [index, id] of ids.entries()) {
    const serviceRoot = path.join(services, id);
    await privacy.createPrivateDirectory(serviceRoot);
    const serviceScript = path.join(serviceRoot, 'fleet-process.cjs');
    await privacy.writePrivateFile(serviceScript, [
      "const fs = require('node:fs');",
      `const marker = ${JSON.stringify(orderFile)};`,
      `fs.appendFileSync(marker, ${JSON.stringify('start:' + id + '\n')});`,
      'const timer = setInterval(() => {}, 1000);',
      'function stop() {',
      `  fs.appendFileSync(marker, ${JSON.stringify('stop:' + id + '\n')});`,
      '  clearInterval(timer);',
      '  process.exit(0);',
      '}',
      "process.on('SIGTERM', stop); process.on('SIGINT', stop);",
    ].join('\n'));
    const doctorScript = path.join(serviceRoot, 'fleet-doctor.cjs');
    if (index > 0) {
      await privacy.writePrivateFile(doctorScript, [
        "const fs = require('node:fs');",
        `fs.appendFileSync(${JSON.stringify(doctorFile)}, 'ran\\n');`,
        "console.log('FLEET_DOCTOR_PRIVATE_CANARY');",
      ].join('\n'));
    }
    await privacy.writePrivateJsonFile(path.join(serviceRoot, 'service.json'), {
      id, name: index === 0 ? 'Fleet Dependency' : 'Fleet Dependent', description: 'Owned fleet fixture',
      executable: process.execPath, args: [serviceScript], enabled: true, autostart: false,
      depend_on: index === 0 ? [] : [ids[0]], healthcheck: {type: 'process'},
      ...(index > 0 ? {doctor: {enabled: true, steps: [{name: 'Owned doctor', command: process.execPath, args: [doctorScript]}]}} : {}),
    });
  }
  for (const id of ids) {
    for (const action of ['install', 'config']) {
      const result = await runtimeRequest(connection, `/api/services/${id}/${action}`, {confirm: true});
      if (result.ok !== true) throw new Error('Fleet service preparation did not complete');
    }
  }
  return {orderFile, doctorFile, staleExecutable: path.join(services, ids[1], 'fleet-process.cjs')};
}

// Called even when keyboard proof fails, so a failed assertion does not
// leave the test-owned daemons running under the ordinary fixture listener.
export async function stopOwnedFleet(connection) {
  const result = await runtimeRequest(connection, '/api/runtime/actions/stopAll', {confirm: true});
  if (result.ok !== true) throw new Error('Owned fleet did not stop');
}
