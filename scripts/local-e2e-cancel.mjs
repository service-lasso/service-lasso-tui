import { once } from 'node:events';
import { createHash } from 'node:crypto';
import { createServer, request as relayRequest } from 'node:http';
import path from 'node:path';
import { setTimeout as delay } from 'node:timers/promises';

const releasePath = '/repos/service-lasso/cancel-fixture/releases/latest';
const assetPath = '/downloads/cancel.zip';
const cancelPath = /^\/api\/operator\/v2\/operations\/([^/]+)\/cancel$/;
const downloadPath = /^\/api\/operator\/v2\/services\/[^/]+\/execute$/;
// A single README.txt in a deterministic ZIP. Core downloads and validates it.
const archive = Buffer.from('UEsDBBQAAAAAAAAAIQCCXs/fHAAAABwAAAAKAAAAUkVBRE1FLnR4dE93bmVkIGNhbmNlbGxhdGlvbiBmaXh0dXJlLgpQSwECFAMUAAAAAAAAACEAgl7P3xwAAAAcAAAACgAAAAAAAAAAAAAAgAEAAAAAUkVBRE1FLnR4dFBLBQYAAAAAAQABADgAAABEAAAAAAA=', 'base64');
const archiveDigest = 'sha256:' + createHash('sha256').update(archive).digest('hex');

async function listen(server) {
  server.listen(0, '127.0.0.1');
  await once(server, 'listening');
  return 'http://127.0.0.1:' + server.address().port;
}

async function close(server) {
  if (!server.listening) return;
  const closed = once(server, 'close');
  server.close();
  server.closeAllConnections();
  await closed;
}

export async function startCancelFixture(backendRoot, connection, privacy) {
  const { createPrivateDirectory, writePrivateFile } = privacy;
  const downloads = [];
  let releaseUrl;
  let setupResponse;
  const cancellations = [];
  // Core serializes mutating HTTP requests and a guarded execute holds that
  // coordination until it settles. A cancel POST therefore cannot overtake a
  // running download. Cancel instead while the operation's own preflight read
  // is still held: the operation record exists and is cancellable, and the
  // guarded execute has not yet entered the coordinated mutation section.
  let executePosts = 0;
  let holdPreflight = false;
  let preflightReads = 0;
  let heldPreflight = null;
  let preflightHeld = false;
  const releaseMetadata = () => {
    if (!heldPreflight) return false;
    const held = heldPreflight;
    heldPreflight = null;
    preflightHeld = false;
    held.writeHead(200, { 'content-type': 'application/json' }).end(JSON.stringify({
      tag_name: '2026.12.3-test',
      assets: [{ name: 'cancel.zip', browser_download_url: releaseUrl + assetPath, size: archive.length, digest: archiveDigest }],
    }));
    return true;
  };
  const release = createServer((req, res) => {
    if (req.url === releasePath && req.method === 'GET') {
      if (holdPreflight) {
        preflightReads += 1;
        if (preflightReads === 2) {
          heldPreflight = res;
          preflightHeld = true;
          res.once('close', () => {
            if (heldPreflight === res) { heldPreflight = null; preflightHeld = false; }
          });
          return;
        }
      }
      res.writeHead(200, { 'content-type': 'application/json' }).end(JSON.stringify({
        tag_name: '2026.12.3-test',
        assets: [{ name: 'cancel.zip', browser_download_url: releaseUrl + assetPath, size: archive.length, digest: archiveDigest }],
      }));
    } else if (req.url === assetPath && req.method === 'GET') {
      const read = { finished: false, aborted: false, res };
      res.once('close', () => { read.aborted = !read.finished; });
      downloads.push(read);
    } else if (req.url === '/hold-setup' && req.method === 'GET') {
      setupResponse = res;
    } else {
      res.writeHead(404).end();
    }
  });
  const backend = new URL(connection.url);
  const headers = { 'x-service-lasso-admin-token': connection.token };
  const readOperation = async resource => {
    const response = await fetch(new URL(resource, backend), { headers, signal: AbortSignal.timeout(5000) });
    if (!response.ok) throw new Error('Core operation read failed');
    return (await response.json()).data.operation;
  };
  const releasePreflightAfterCancellation = async operationId => {
    const deadline = Date.now() + 10000;
    for (;;) {
      let operation;
      try { operation = await readOperation('/api/operator/v2/operations/' + operationId); } catch { operation = undefined; }
      if (operation && (operation.status === 'cancelling' || operation.outcome !== null)) break;
      if (Date.now() >= deadline) break;
      await delay(25);
    }
    releaseMetadata();
  };
  const relay = createServer(async (req, res) => {
    try {
      if (req.url === '/fixture/ready' && req.method === 'GET' && req.headers['x-service-lasso-admin-token'] === connection.token) {
        res.writeHead(200, { 'content-type': 'application/json' }).end(JSON.stringify({
          downloadsStarted: downloads.length, setupStarted: Boolean(setupResponse), preflightHeld,
        }));
        return;
      }
      if (req.url === '/fixture/finish-setup' && req.method === 'POST' && req.headers['x-service-lasso-admin-token'] === connection.token) {
        if (!setupResponse) throw new Error('Setup never reached the fixture gate');
        setupResponse.writeHead(204).end();
        res.writeHead(204).end();
        return;
      }
      if (req.method === 'POST' && downloadPath.test(req.url)) {
        executePosts += 1;
        if (executePosts === 1) {
          holdPreflight = true;
          preflightReads = 0;
        }
      }
      const match = req.method === 'POST' ? cancelPath.exec(req.url) : null;
      if (match && cancellations.length === 0 && preflightHeld) {
        void releasePreflightAfterCancellation(decodeURIComponent(match[1]));
      }
      if (match && cancellations.length === 1) {
        const pending = downloads[0];
        if (!pending || pending.aborted || pending.finished) throw new Error('Download was not held');
        pending.finished = true;
        pending.res.writeHead(200, { 'content-type': 'application/zip', 'content-length': archive.length }).end(archive);
        const deadline = Date.now() + 10000;
        while (!(await readOperation('/api/operator/v2/operations/' + match[1])).outcome) {
          if (Date.now() >= deadline) throw new Error('Held Core operation did not settle');
          await delay(40);
        }
      }
      const forwarded = relayRequest({
        hostname: backend.hostname, port: backend.port, method: req.method, path: req.url,
        headers: { ...req.headers, host: backend.host }, timeout: 30000,
      }, upstream => {
        if (match) {
          let raw = '';
          upstream.setEncoding('utf8');
          upstream.on('data', chunk => { raw += chunk; });
          upstream.on('end', () => {
            try {
              const data = JSON.parse(raw).data;
              if (!data || !['requested', 'too_late'].includes(data.status) || data.operationId !== decodeURIComponent(match[1])) {
                throw new Error('Unexpected cancellation response');
              }
              cancellations.push(data.status);
              res.writeHead(upstream.statusCode, { 'content-type': 'application/json' }).end(raw);
            } catch {
              res.writeHead(502).end();
            }
          });
        } else {
          res.writeHead(upstream.statusCode, upstream.headers);
          upstream.pipe(res);
        }
      });
      forwarded.on('timeout', () => forwarded.destroy());
      forwarded.on('error', () => { if (!res.headersSent) res.writeHead(502); res.end(); });
      req.pipe(forwarded);
    } catch {
      res.writeHead(502).end();
    }
  });
  try {
    releaseUrl = await listen(release);
    const relayUrl = await listen(relay);
    const base = {
      enabled: true, autostart: false, executable: process.execPath, args: ['-e', 'process.exit(0)'],
    };
    const manifests = [{
      ...base, id: 'operator-cancel', name: 'Operator Cancel', description: 'Held release metadata preflight',
      artifact: {
        kind: 'archive', source: {
          type: 'github-release', repo: 'service-lasso/cancel-fixture', tag: '2026.12.2-test', api_base_url: releaseUrl,
        },
        platforms: { default: { assetName: 'cancel.zip', archiveType: 'zip', command: 'node' } },
      },
      updates: { enabled: true, mode: 'notify', track: 'latest' },
    }, {
      ...base, id: 'operator-no-cancel', name: 'Operator No Cancel', description: 'Held non-cancellable setup step',
      setup: { steps: { hold: { description: 'Wait for the owned test gate', executable: process.execPath,
        args: ['-e', `fetch('${releaseUrl}/hold-setup').then(r => { if (!r.ok) process.exitCode = 1; }).catch(() => { process.exitCode = 1; })`],
        rerun: 'always', timeoutSeconds: 30 } } },
    }];
    for (const manifest of manifests) {
      const root = path.join(backendRoot, 'services', manifest.id);
      await createPrivateDirectory(root);
      await writePrivateFile(path.join(root, 'service.json'), JSON.stringify(manifest));
    }
    for (const action of ['install', 'config']) {
      const response = await fetch(new URL('/api/services/operator-no-cancel/' + action, backend), {
        method: 'POST', headers: { ...headers, 'content-type': 'application/json' },
        body: JSON.stringify({ confirm: true }), signal: AbortSignal.timeout(15000),
      });
      if (!response.ok || !(await response.json()).ok) throw new Error('Cancellation setup fixture preparation failed');
    }
    return {
      url: relayUrl,
      verify() {
        if (cancellations.join(',') !== 'requested,too_late' || downloads.length !== 1 ||
            !downloads[0].finished || downloads[0].aborted || !setupResponse?.writableEnded) {
          throw new Error('Real Core cancellation evidence incomplete');
        }
      },
      async stop() { await Promise.all([close(relay), close(release)]); },
    };
  } catch (error) {
    await Promise.all([close(relay), close(release)]);
    throw error;
  }
}
