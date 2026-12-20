import assert from 'node:assert/strict';
import {mkdtemp, writeFile, rm} from 'node:fs/promises';
import {tmpdir} from 'node:os';
import path from 'node:path';
import test from 'node:test';
import {readGuardedIdentity, OBSERVER_SCOPES} from './local-e2e-denial.mjs';

const verified = async () => ({verified: true});
const valid = {url: 'http://127.0.0.1:4321', authMode: 'oauth-bearer', token: 'aGVhZGVy.cGF5bG9hZA.c2ln', actorId: 'operator-e2e-observer', scopes: [...OBSERVER_SCOPES]};

async function withIdentity(value, fn) {
  const root = await mkdtemp(path.join(tmpdir(), 'tui-denial-'));
  try {
    await writeFile(path.join(root, 'guarded-identity.json'), JSON.stringify(value), {mode: 0o600});
    return await fn(root);
  } finally { await rm(root, {recursive: true, force: true}); }
}

test('the guarded identity must be a private loopback read-only oauth-bearer token', async () => {
  await withIdentity(valid, async root => assert.equal((await readGuardedIdentity(root, verified)).actorId, 'operator-e2e-observer'));
  for (const change of [
    {url: 'http://localhost:4321'}, {url: 'https://127.0.0.1:4321'}, {url: 'http://127.0.0.1:4321/x'},
    {authMode: 'local-admin'}, {scopes: ['service-lasso:read', 'service-lasso:lifecycle:write']}, {scopes: []},
    {token: 'not-a-jwt'}, {actorId: ''},
  ]) {
    await withIdentity({...valid, ...change}, async root => assert.rejects(readGuardedIdentity(root, verified), undefined, JSON.stringify(change)));
  }
  await withIdentity(valid, async root => assert.rejects(readGuardedIdentity(root, async () => ({verified: false})), /privacy/));
});
