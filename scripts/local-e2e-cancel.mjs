import { once } from 'node:events';
import { createServer, request as relayRequest } from 'node:http';
import path from 'node:path';
import { setTimeout as delay } from 'node:timers/promises';

const releasePath = '/repos/service-lasso/cancel-fixture/releases/latest';
const updateExecutionPath = '/api/operator/v2/services/operator-cancel/execute';
const cancelPath = /^\/api\/operator\/v2\/operations\/([^/]+)\/cancel$/;

function answerRelease(res) {
  res.writeHead(200, { 'content-type': 'application/json' }).end(JSON.stringify({
    tag_name: '2026.12.3-test', assets: [{ name: 'cancel.zip' }],
  }));
}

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
  const metadata = [];
  let holdNextCheck = false;
  let setupResponse;
  const cancellations = [];
  const release = createServer((req, res) => {
    if (req.url === releasePath && req.method === 'GET') {
      if (!holdNextCheck) {
        answerRelease(res);
        return;
      }
      holdNextCheck = false;
      const read = { finished: false, aborted: false, res };
      res.once('close', () => { read.aborted = !read.finished; });
      metadata.push(read);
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
  const relay = createServer(async (req, res) => {
    try {
      if (req.url === '/fixture/ready' && req.method === 'GET' && req.headers['x-service-lasso-admin-token'] === connection.token) {
        res.writeHead(200, { 'content-type': 'application/json' }).end(JSON.stringify({
          checksStarted: metadata.length, setupStarted: Boolean(setupResponse),
        }));
        return;
      }
      if (req.url === '/fixture/finish-setup' && req.method === 'POST' && req.headers['x-service-lasso-admin-token'] === connection.token) {
        if (!setupResponse) throw new Error('Setup never reached the fixture gate');
        setupResponse.writeHead(204).end();
        res.writeHead(204).end();
        return;
      }
      const match = req.method === 'POST' ? cancelPath.exec(req.url) : null;
      if (match && cancellations.length === 1) {
        const second = metadata[1];
        if (!second || second.aborted || second.finished) throw new Error('Second check was not held');
        second.finished = true;
        answerRelease(second.res);
        const deadline = Date.now() + 10000;
        while (!(await readOperation('/api/operator/v2/operations/' + match[1])).outcome) {
          if (Date.now() >= deadline) throw new Error('Held Core operation did not settle');
          await delay(40);
        }
      }
      if (req.method === 'POST' && req.url === updateExecutionPath) holdNextCheck = true;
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
    const releaseUrl = await listen(release);
    const relayUrl = await listen(relay);
    const base = {
      enabled: true, autostart: false, executable: process.execPath, args: ['-e', 'process.exit(0)'],
    };
    const manifests = [{
      ...base, id: 'operator-cancel', name: 'Operator Cancel', description: 'Held release metadata check',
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
        if (cancellations.join(',') !== 'requested,too_late' || metadata.length !== 2 ||
            !metadata[0].aborted || !metadata[1].finished || !setupResponse?.writableEnded) {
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
