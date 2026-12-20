// Permission-denial proof against the Core fixture's guarded OAuth server
// (service-lasso/service-lasso#2138). The identity is a real, Core-verified,
// low-privilege bearer token (service-lasso:read only); nothing is relaxed.
// Proof: Core denies the lifecycle mutation (403 permission_denied), the TUI
// renders Core's denial and refuses a draft, and Core durably audits the denial.
import {readFile, rm, stat} from 'node:fs/promises';
import path from 'node:path';

export const DENIAL_SERVICE = 'operator-denial';
export const OBSERVER_SCOPES = Object.freeze(['service-lasso:read']);

export async function readGuardedIdentity(backendRoot, verifyPrivateFile) {
  const file = path.join(backendRoot, 'guarded-identity.json');
  const observed = await verifyPrivateFile(file);
  if (observed?.verified !== true) throw new Error('guarded identity privacy unverified');
  const info = await stat(file);
  if (!info.isFile() || (process.platform !== 'win32' && (info.mode & 0o077))) throw new Error('guarded identity must be private');
  const value = JSON.parse(await readFile(file, 'utf8'));
  const url = new URL(value.url);
  if (url.protocol !== 'http:' || url.hostname !== '127.0.0.1' || url.username || url.password || url.search || url.hash || url.pathname !== '/') throw new Error('guarded identity must be loopback');
  if (value.authMode !== 'oauth-bearer' || JSON.stringify(value.scopes) !== JSON.stringify(OBSERVER_SCOPES)) throw new Error('guarded identity must be read-only oauth-bearer');
  if (typeof value.token !== 'string' || !/^[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+$/.test(value.token)) throw new Error('guarded identity token malformed');
  if (typeof value.actorId !== 'string' || !value.actorId) throw new Error('guarded identity actor missing');
  return value;
}

export async function seedDenialService(backendRoot, privacy) {
  const root = path.join(backendRoot, 'services', DENIAL_SERVICE);
  await privacy.createPrivateDirectory(root);
  await privacy.writePrivateFile(path.join(root, 'service.json'), JSON.stringify({
    id: DENIAL_SERVICE, name: 'Operator Denial', description: 'Owned guarded permission-denial fixture',
    executable: process.execPath, args: ['-e', 'setInterval(() => {}, 1000)'],
    enabled: true, autostart: false, healthcheck: {type: 'process'},
  }, null, 2) + '\n');
  return root;
}

async function call(base, headers, method, resource, body) {
  const response = await fetch(new URL(resource, base), {method, headers: {...headers, ...(body ? {'content-type': 'application/json'} : {})},
    body: body ? JSON.stringify(body) : undefined, signal: AbortSignal.timeout(10000)});
  let value = null;
  try { value = await response.json(); } catch {}
  return {status: response.status, value};
}

async function deniedAuditEvents(connection, actorId) {
  const {status, value} = await call(connection.url, {'x-service-lasso-admin-token': connection.token}, 'GET', '/api/audit?limit=200');
  if (status !== 200 || !Array.isArray(value?.events)) throw new Error('Core audit unavailable');
  return value.events.filter(row => row?.action === 'mcp.action.denied' && row.actor === actorId && row.subject === 'service_start'
    && row.statusCode === 403 && row.outcome === 'failure');
}

// Direct Core proof with the same identity the TUI used: the mutation is denied and audited.
export async function proveCoreDenial(connection, identity) {
  const bearer = {authorization: `Bearer ${identity.token}`};
  const detail = await call(identity.url, bearer, 'GET', `/api/operator/v2/services/${DENIAL_SERVICE}`);
  const revision = detail.value?.data?.summary?.definitionRevision;
  if (detail.status !== 200 || typeof revision !== 'string') throw new Error('guarded identity cannot read the denial target');
  const auditedBefore = (await deniedAuditEvents(connection, identity.actorId)).length;
  const preview = await call(identity.url, bearer, 'POST', `/api/operator/v2/services/${DENIAL_SERVICE}/preview`,
    {actionId: 'service_start', definitionRevision: revision, expectedRevision: revision});
  if (preview.status !== 403 || preview.value?.error?.code !== 'permission_denied') throw new Error('Core did not deny the low-privilege lifecycle mutation');
  const unauthenticated = await call(identity.url, {}, 'POST', `/api/operator/v2/services/${DENIAL_SERVICE}/preview`,
    {actionId: 'service_start', definitionRevision: revision, expectedRevision: revision});
  if (unauthenticated.status !== 401) throw new Error('guarded Core admitted an unauthenticated mutation');
  const audited = await deniedAuditEvents(connection, identity.actorId);
  if (audited.length <= auditedBefore) throw new Error('lifecycle denial was not audited');
  const state = await call(connection.url, {'x-service-lasso-admin-token': connection.token}, 'GET', `/api/services/${DENIAL_SERVICE}`);
  const running = state.value?.service?.status?.running ?? state.value?.status?.running ?? state.value?.running;
  if (running === true) throw new Error('denied lifecycle mutation changed service state');
  return {coreStatus: preview.status, coreErrorCode: preview.value.error.code, unauthenticatedStatus: unauthenticated.status,
    auditAction: 'mcp.action.denied', auditSubject: 'service_start', auditedDenials: audited.length};
}

export async function runPermissionDenial({repo, python, binary, backendRoot, output, connection, privacy, env, run, timeout}) {
  const identity = await readGuardedIdentity(backendRoot, privacy.verifyPrivateFile);
  const serviceRoot = await seedDenialService(backendRoot, privacy);
  const modeOutput = path.join(output, 'denial');
  const connectionFile = path.join(output, 'denial-connection.private.json');
  try {
    await privacy.writePrivateJsonFile(connectionFile, {url: identity.url, token: identity.token, authMode: identity.authMode, scopes: identity.scopes});
    if (process.platform === 'win32') {
      await privacy.createPrivateDirectory(modeOutput);
      for (const name of ['terminal.private.ansi', 'result.json']) await privacy.writePrivateFile(path.join(modeOutput, name), Buffer.alloc(0));
    }
    let driverFailure;
    try {
      await run([python, '-B', path.join(repo, 'scripts', 'local-e2e-forms.py'), '--binary', binary, '--connection-file', connectionFile,
        '--output', modeOutput, '--mode', 'denial', '--observations', path.join(backendRoot, 'guarded-request-observations.json')],
      {cwd: repo, env, timeout, log: path.join(output, 'denial.private.log')});
    } catch (error) { driverFailure = error; }
    let result;
    try { result = JSON.parse(await readFile(path.join(modeOutput, 'result.json'), 'utf8')); }
    catch { return {stage: 'permission-denial', status: 'failed', reason: 'driver-produced-no-result', timedOut: driverFailure?.timedOut === true}; }
    const {screenTail, ...closed} = result;
    if (closed.status !== 'passed') return {stage: 'permission-denial', status: 'failed', reason: closed.reason ?? 'driver-failed', failureStage: closed.failureStage ?? null, ...(typeof screenTail === 'string' ? {screenTail} : {})};
    const tui = closed.checks.find(row => row?.journey === 'permission-denial');
    if (!tui?.lifecycleDenialRendered || !tui.draftRefused || tui.tuiMutationPosts !== 0) return {stage: 'permission-denial', status: 'failed', reason: 'tui-denial-unproven'};
    const core = await proveCoreDenial(connection, identity);
    const summary = JSON.stringify({tui, core});
    if (summary.includes(identity.token)) throw new Error('guarded credential entered the summary');
    return {stage: 'permission-denial', status: 'passed', identity: 'guarded-oauth-observer', authMode: 'oauth-bearer',
      scopes: [...OBSERVER_SCOPES], tuiRendered: true, tuiDraftRefused: true, ...core};
  } finally {
    await rm(connectionFile, {force: true});
    // Later journeys own their service rosters; the denial fixture leaves none behind.
    await rm(serviceRoot, {recursive: true, force: true});
  }
}
