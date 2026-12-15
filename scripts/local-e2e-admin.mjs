import { once } from 'node:events';
import { readFile } from 'node:fs/promises';
import { createServer, request as upstreamRequest } from 'node:http';
import path from 'node:path';
import { ownedDirectory } from './local-e2e-fleet.mjs';

const securityRoute = '/api/operator/v2/security';
const projections = ['security', 'mcp', 'network', 'installed', 'routes', 'telemetry', 'secrets-broker', 'catalog', 'instances', 'stack-runtime'];
const securityPrivacyCanary = 'SECURITY-E2E-PRIVATE-IDENTITY';
const servicePrivacyCanary = 'ADMIN-E2E-PRIVATE-SERVICE-VALUE';
const ingress = Object.freeze({
  'x-service-lasso-internal-proxy': 'serviceadmin',
  'x-service-lasso-proxy': 'serviceadmin',
  'x-service-lasso-trusted-ingress': 'serviceadmin-loopback',
  'x-service-lasso-client-address': '192.0.2.1',
  'x-service-lasso-zitadel-user-id': securityPrivacyCanary,
});

export async function seedAdminService(backendRoot, privacy) {
  const servicesRoot = path.join(backendRoot, 'services');
  await ownedDirectory(servicesRoot);
  const serviceRoot = path.join(servicesRoot, 'admin-e2e');
  await privacy.createPrivateDirectory(serviceRoot);
  await privacy.writePrivateJsonFile(path.join(serviceRoot, 'service.json'), {
    id: 'admin-e2e', name: 'Admin E2E', description: 'Admin projection fixture',
    version: '4.5.6', enabled: true, autostart: false, executable: process.execPath,
    args: ['-e', '0'], env: { PRIVATE_TOKEN: servicePrivacyCanary },
    endpoints: [
      { id: 'web', label: 'Admin Web', kind: 'network', protocol: 'http',
        port: { default: 18387, strategy: 'fixed' }, exposure: 'public' },
      { id: 'private-url', label: 'Private URL', kind: 'url',
        url: 'https://fixture:' + servicePrivacyCanary + '@private-admin-e2e.invalid/' },
    ],
  });
}

// The owned loopback relay forwards Core reads and changes the existing Service
// Admin ingress identity only for explicit Security cases. Other screens use
// the fixture's local token and untouched Core responses.
export async function startAdminRelay(connection, modeFile) {
  const backend = new URL(connection.url);
  if (backend.protocol !== 'http:' || backend.hostname !== '127.0.0.1' || !backend.port ||
      backend.username || backend.password || backend.pathname !== '/' || backend.search || backend.hash) {
    throw new Error('Admin Core fixture must use its owned loopback listener');
  }
  let attemptedWrites = 0;
  const observations = [];
  const relay = createServer(async (req, res) => {
    try {
      if (req.headers['x-service-lasso-admin-token'] !== connection.token) {
        res.writeHead(401).end();
        return;
      }
      if (req.method !== 'GET') {
        attemptedWrites++;
        res.writeHead(405).end();
        return;
      }
      if (!req.url?.startsWith('/api/')) {
        res.writeHead(404).end();
        return;
      }
      const target = new URL(req.url, backend);
      if (target.origin !== backend.origin ||
          !(target.pathname === '/api/health' || target.pathname.startsWith('/api/operator/v2/'))) {
        res.writeHead(404).end();
        return;
      }
      const security = target.pathname === securityRoute;
      const projection = projections.find(name => target.pathname === '/api/operator/v2/' + name);
      const mode = security ? (await readFile(modeFile, 'utf8')).trim() : 'owner';
      if (!['owner', 'viewer', 'denied'].includes(mode)) {
        res.writeHead(500).end();
        return;
      }
      const headers = mode === 'owner'
        ? { 'x-service-lasso-admin-token': connection.token }
        : { ...ingress, 'x-service-lasso-zitadel-roles': mode === 'viewer' ? 'viewer' : 'service-identity' };
      const upstream = upstreamRequest(target, { method: 'GET', headers, timeout: 5_000 });
      upstream.once('timeout', () => upstream.destroy());
      upstream.once('error', () => {
        if (res.headersSent) res.destroy();
        else res.writeHead(502).end();
      });
      upstream.once('response', core => {
        const responseHeaders = {
          'content-type': core.headers['content-type'] ?? 'application/json',
          'cache-control': 'no-store',
        };
        core.once('error', () => res.destroy());
        if (!security || core.statusCode === 200) {
          if (projection) observations.push({ projection, mode, continuation: target.searchParams.has('cursor'), status: core.statusCode });
          res.writeHead(core.statusCode, responseHeaders);
          core.pipe(res);
          return;
        }
        const chunks = [];
        let size = 0;
        core.on('data', chunk => {
          size += chunk.length;
          if (size > 8192) {
            core.destroy();
            res.destroy();
            return;
          }
          chunks.push(chunk);
        });
        core.once('end', () => {
          const raw = Buffer.concat(chunks);
          let code;
          try { code = JSON.parse(raw).error?.code; } catch { /* Status remains authoritative. */ }
          observations.push({ projection, mode, continuation: target.searchParams.has('cursor'), status: core.statusCode,
            code: ['permission_denied', 'binding_stale', 'authentication_required'].includes(code) ? code : undefined });
          res.writeHead(core.statusCode, responseHeaders).end(raw);
        });
      });
      res.once('close', () => upstream.destroy());
      upstream.end();
    } catch {
      if (res.headersSent) res.destroy();
      else res.writeHead(500).end();
    }
  });

  relay.listen(0, '127.0.0.1');
  await once(relay, 'listening');
  return {
    url: 'http://127.0.0.1:' + relay.address().port,
    verify() {
      const count = (projection, mode, continuation, status, code) => observations.filter(row =>
        row.projection === projection && row.mode === mode && row.continuation === continuation &&
        row.status === status && row.code === code).length;
      const securityCount = (...args) => count('security', ...args);
      const requiredReads = projections.filter(name => !['secrets-broker', 'catalog'].includes(name));
      const sourceStates = count('secrets-broker', 'owner', false, 200) + count('secrets-broker', 'owner', false, 503) +
        count('catalog', 'owner', false, 200) + count('catalog', 'owner', false, 503);
      if (attemptedWrites || requiredReads.some(name => count(name, 'owner', false, 200) < 1) ||
          count('secrets-broker', 'owner', false, 200) + count('secrets-broker', 'owner', false, 503) < 1 ||
          count('catalog', 'owner', false, 200) + count('catalog', 'owner', false, 503) < 1 || sourceStates < 2 ||
          securityCount('owner', false, 200) < 2 || securityCount('owner', true, 200) < 1 ||
          // Visible observation/retry GETs may repeat first-page reads. The stale
          // continuation is still exactly one explicit cursor witness.
          securityCount('viewer', true, 409, 'binding_stale') !== 1 || securityCount('viewer', false, 200) < 1 ||
          securityCount('denied', false, 403, 'permission_denied') < 1) {
        throw new Error('Admin fixture did not observe the expected read-only Core traffic');
      }
      return { readOnly: true, coreCursorBindingStale: true, corePermissionDenied: true };
    },
    async stop() {
      const closed = once(relay, 'close');
      relay.close();
      relay.closeAllConnections();
      await closed;
    },
  };
}
