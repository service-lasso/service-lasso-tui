import { createHash, randomBytes } from 'node:crypto';
import { readFile, unlink, writeFile } from 'node:fs/promises';
import path from 'node:path';
import { pathToFileURL } from 'node:url';

const [coreDir, root, artifactSHA256] = process.argv.slice(2);
const privacy = await import(pathToFileURL(path.join(coreDir, 'scripts/operator-e2e-fixture-private.mjs')).href);
const workspace = path.join(root, 'workspace');
const services = path.join(root, 'services');
const connectionFile = path.join(root, 'connection.json');
const observationsFile = path.join(root, 'request-observations.json');
const closedFile = path.join(root, 'closed.json');

const stopped = new Promise(resolve => {
  process.stdin.once('data', resolve);
  process.stdin.once('end', resolve);
  process.once('SIGINT', resolve);
  process.once('SIGTERM', resolve);
});
const timer = setTimeout(() => process.stdin.emit('end'), 180_000);
let runtime, credentialWritten = false, writes = Promise.resolve(), requestLimit = false;
const observations = [];
let generation, closed = false;
try {
  await privacy.verifyPrivateDirectory(root);
  await privacy.verifyPrivateDirectory(services);
  await privacy.createPrivateDirectory(workspace);
  const artifact = path.join(coreDir, 'dist/server/index.js');
  if (createHash('sha256').update(await readFile(artifact)).digest('hex') !== artifactSHA256) {
    throw new Error('Selected Core runtime artifact changed');
  }
  const token = randomBytes(32).toString('base64url');
  process.env.SERVICE_LASSO_INSTANCE_REGISTRY_PATH = path.join(root, 'instances.json');
  process.env.SERVICE_LASSO_HOST_PORT_REGISTRY_PATH = path.join(root, 'ports.json');
  process.env.SERVICE_LASSO_LOCAL_ADMIN_TOKEN = token;
  const { startApiServer } = await import(pathToFileURL(artifact).href);
  runtime = await startApiServer({port: 0, host: '127.0.0.1', workspaceRoot: workspace,
    servicesRoot: services, autostart: false, monitor: false, updateScheduler: false});
  generation = runtime.generationId;
  if (runtime.ownerPid !== process.pid || typeof generation !== 'string' || generation.length < 1 ||
      !/^http:\/\/127\.0\.0\.1:[1-9][0-9]*$/.test(runtime.url)) {
    throw new Error('Production startup did not return an owned runtime');
  }
  if (process.platform === 'linux') {
    const { ensureTestSecretsBrokerReady } = await import(pathToFileURL(path.join(coreDir, 'tests/test-helpers.js')).href);
    const { writeLocalOperatorAuthState, acknowledgeLocalOperatorFirstRun } =
      await import(pathToFileURL(path.join(coreDir, 'dist/runtime/auth/local-auth-store.js')).href);
    const { requestLocalTuiSession } =
      await import(pathToFileURL(path.join(coreDir, 'dist/runtime/auth/local-tui-session.js')).href);
    const binding = {workspaceRoot: workspace, servicesRoot: services, generationId: generation, origin: runtime.url};
    let refused = false;
    try { await requestLocalTuiSession(binding); } catch { refused = true; }
    if (!refused) throw new Error('A session was issued before fixture acknowledgement');
    await ensureTestSecretsBrokerReady(workspace);
    await writeLocalOperatorAuthState(workspace, {
      token, password: randomBytes(24).toString('hex'), credentialsAcknowledged: false,
    });
    await acknowledgeLocalOperatorFirstRun(workspace);
  }
  await privacy.writePrivateJsonFile(observationsFile, []);
  runtime.server.on('request', (request, response) => {
    if (observations.length >= 1500) {
      requestLimit = true;
      return;
    }
    const row = {method: request.method, pathname: new URL(request.url, runtime.url).pathname, statusCode: null};
    observations.push(row);
    response.once('finish', () => {
      row.statusCode = response.statusCode;
      const snapshot = JSON.stringify(observations);
      writes = writes.then(() => writeFile(observationsFile, snapshot, {mode: 0o600}));
    });
  });
  await privacy.writePrivateJsonFile(connectionFile, {url: runtime.url, token});
  credentialWritten = true;
  process.stdout.write(JSON.stringify({ready: true, generation}) + '\n');
  await stopped;
} catch {
  process.stderr.write('Owned generational Core fixture failed.\n');
  process.exitCode = 1;
} finally {
  clearTimeout(timer);
  process.stdin.pause();
  try {
    if (runtime) await runtime.stop();
    await writes;
    if (credentialWritten) await unlink(connectionFile);
    delete process.env.SERVICE_LASSO_LOCAL_ADMIN_TOKEN;
    closed = Boolean(runtime && !runtime.server.listening && !requestLimit && credentialWritten);
    await privacy.writePrivateJsonFile(closedFile, {generation, runtimeClosed: closed, credentialRemoved: credentialWritten});
  } catch {
    process.stderr.write('Owned generational Core fixture cleanup failed.\n');
    process.exitCode = 1;
  }
  if (!closed) process.exitCode = 1;
}
