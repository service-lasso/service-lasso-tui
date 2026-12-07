import { once } from 'node:events';
import { readFile } from 'node:fs/promises';
import { createServer, request as upstreamRequest } from 'node:http';

const securityRoute = '/api/operator/v2/security';
export const securityPrivacyCanary = 'SECURITY-E2E-PRIVATE-IDENTITY';
const ingress = Object.freeze({
  'x-service-lasso-internal-proxy': 'serviceadmin',
  'x-service-lasso-proxy': 'serviceadmin',
  'x-service-lasso-trusted-ingress': 'serviceadmin-loopback',
  'x-service-lasso-client-address': '192.0.2.1',
  'x-service-lasso-zitadel-user-id': securityPrivacyCanary,
});

// The owned loopback relay speaks the existing Service Admin ingress contract
// only for the Security read. It never manufactures a Core response or forwards
// a mutation. Owner and viewer reads, a cross-actor cursor and a denied actor
// all use Core's actual authorization and snapshot code.
export async function startSecurityFixture(connection, modeFile) {
  const backend = new URL(connection.url);
  if (backend.protocol !== 'http:' || backend.hostname !== '127.0.0.1' || !backend.port ||
      backend.username || backend.password || backend.pathname !== '/' || backend.search || backend.hash) {
    throw new Error('Security Core fixture must use its owned loopback listener');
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
      const mode = security ? (await readFile(modeFile, 'utf8')).trim() : 'owner';
      if (!['owner', 'viewer', 'denied'].includes(mode)) {
        res.writeHead(500).end();
        return;
      }
      const headers = mode === 'owner'
        ? { 'x-service-lasso-admin-token': connection.token }
        : { ...ingress, 'x-service-lasso-zitadel-roles': mode === 'viewer' ? 'viewer' : '' };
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
          if (security) observations.push({ mode, continuation: target.searchParams.has('cursor'), status: core.statusCode });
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
            return;
          }
          chunks.push(chunk);
        });
        core.once('end', () => {
          const raw = Buffer.concat(chunks);
          let code;
          try { code = JSON.parse(raw).error?.code; } catch { /* Status remains authoritative. */ }
          observations.push({ mode, continuation: target.searchParams.has('cursor'), status: core.statusCode,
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
      const count = (mode, continuation, status, code) => observations.filter(row =>
        row.mode === mode && row.continuation === continuation && row.status === status && row.code === code).length;
      if (attemptedWrites || count('owner', false, 200) < 2 || count('owner', true, 200) < 1 ||
          count('viewer', true, 409, 'binding_stale') !== 1 || count('viewer', false, 200) !== 1 ||
          count('denied', false, 403, 'permission_denied') !== 1) {
        throw new Error('Security fixture did not observe the expected Core reads and refusals');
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
