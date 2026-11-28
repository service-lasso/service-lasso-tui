import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';
import {spawn, execFileSync} from 'node:child_process';
import {mkdir, readFile, writeFile, rm} from 'node:fs/promises';
import path from 'node:path';
import {fileURLToPath, pathToFileURL} from 'node:url';

const tuiRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
export function parsePinnedReleaseOptions(argv) {
  const result = {};
  const allowed = new Set(['core-dir', 'expected-core-revision', 'output-dir', 'python', 'go']);
  for (let index = 0; index < argv.length; index += 2) {
    const key = argv[index]?.replace(/^--/, '');
    if (!allowed.has(key) || !argv[index + 1] || Object.hasOwn(result, key)) throw new Error('Invalid pinned release E2E arguments.');
    result[key] = argv[index + 1];
  }
  if (!result['core-dir'] || !result['output-dir'] || !/^[a-f0-9]{40}$/.test(result['expected-core-revision'] ?? '')) throw new Error('An exact Core checkout, revision and new output directory are required.');
  return result;
}
async function run(command, args, options = {}) {
  return await new Promise((resolve, reject) => {
    const child = spawn(command, args, {...options, stdio: ['ignore', 'pipe', 'pipe']});
    const chunks = [];
    let size = 0;
    let escalation;
    const timer = setTimeout(() => {
      child.kill('SIGTERM');
      escalation = setTimeout(() => child.kill('SIGKILL'), 2_000);
    }, 240_000);
    for (const stream of [child.stdout, child.stderr]) stream.on('data', chunk => {
      size += chunk.length;
      if (size > 1024 * 1024) child.kill('SIGTERM'); else chunks.push(chunk);
    });
    child.once('error', reject);
    child.once('close', code => {
      clearTimeout(timer);
      clearTimeout(escalation);
      if (code !== 0 || size > 1024 * 1024) reject(new Error('Pinned release E2E child failed.'));
      else resolve(Buffer.concat(chunks).toString('utf8'));
    });
  });
}
export async function runPinnedReleaseE2e(options) {
  assert.equal(process.platform, 'linux', 'This test requires the Linux private local session and POSIX terminal.');
  const coreRoot = path.resolve(options['core-dir']);
  const revision = execFileSync('git', ['rev-parse', 'HEAD'], {cwd: coreRoot, encoding: 'utf8'}).trim();
  assert.equal(revision, options['expected-core-revision']);
  const output = path.resolve(options['output-dir']);
  await mkdir(output, {mode: 0o700});
  const binary = path.join(output, 'service-lasso-tui');
  const buildEnv = {...Object.fromEntries(Object.entries(process.env).filter(([key]) => !key.startsWith('SERVICE_LASSO_'))), GOWORK: 'off', GOFLAGS: ''};
  const tuiRevision = execFileSync('git', ['rev-parse', 'HEAD'], {cwd: tuiRoot, encoding: 'utf8'}).trim();
  assert.equal(execFileSync('git', ['status', '--porcelain'], {cwd: tuiRoot, encoding: 'utf8'}), '', 'The TUI source checkout must be clean.');
  // Go's VCS detector requires a physical .git directory. Build an exact local
  // checkout so managed worktrees receive the same provenance as CI checkouts.
  const buildRoot = path.join(output, 'source');
  try {
    await run('git', ['init', '--quiet', buildRoot], {env: buildEnv});
    await run('git', ['-c', 'core.autocrlf=false', 'fetch', '--quiet', '--no-tags', '--depth=1', tuiRoot, tuiRevision], {cwd: buildRoot, env: buildEnv});
    await run('git', ['-c', 'core.autocrlf=false', 'checkout', '--quiet', '--detach', tuiRevision], {cwd: buildRoot, env: buildEnv});
    assert.equal(execFileSync('git', ['rev-parse', 'HEAD'], {cwd: buildRoot, encoding: 'utf8'}).trim(), tuiRevision);
    assert.equal(execFileSync('git', ['status', '--porcelain'], {cwd: buildRoot, encoding: 'utf8'}), '');
    await run(options.go ?? 'go', ['build', '-mod=readonly', '-buildvcs=true', '-o', binary, './cmd/service-lasso-tui'], {cwd: buildRoot, env: buildEnv});
  } finally {
    await rm(buildRoot, {recursive: true, force: true});
  }
  const sourceProvenance = execFileSync(options.go ?? 'go', ['version', '-m', binary], {encoding: 'utf8'});
  assert.ok(sourceProvenance.includes('vcs.revision=' + tuiRevision));
  assert.ok(sourceProvenance.includes('vcs.modified=false'));
  const {startPinnedReleaseE2eStack} = await import(pathToFileURL(path.join(coreRoot, 'scripts/pinned-release-e2e-stack.mjs')));
  const {discoverServices} = await import(pathToFileURL(path.join(coreRoot, 'dist/runtime/discovery/discoverServices.js')));
  const {resolveActivatedOperatorExecutable} = await import(pathToFileURL(path.join(coreRoot, 'dist/runtime/updates/pinned-operator-release.js')));
  const previous = 'candidate-2026.11.27-6a057bc';
  const stack = await startPinnedReleaseE2eStack({previousTuiTag: previous, portRange: {start: 43000, end: 50000}});
  let receipt;
  try {
    const candidate = await stack.request('/api/services/%40tui/pinned-release/check', {});
    assert.equal(candidate.status, 'update_available');
    assert.equal(candidate.currentTag, previous);
    assert.ok(candidate.candidateTag && candidate.candidateTag !== previous);
    const drive = async action => {
      const raw = await run(options.python ?? 'python3', ['-B', path.join(tuiRoot, 'scripts/pinned-release-pty.py'),
        '--binary', binary, '--action', action, '--current', previous, '--candidate', candidate.candidateTag,
        '--output', path.join(output, action)], {cwd: tuiRoot, env: stack.env});
      const result = JSON.parse(raw);
      assert.equal(result.action, action);
      assert.equal(result.exitCode, 0);
      return result;
    };
    const cancelled = await drive('cancel');
    assert.equal((await stack.request('/api/services/%40tui/pinned-release/check', {})).currentTag, previous);
    const manifestPath = path.join(stack.servicesRoot, '@tui', 'service.json');
    assert.deepEqual(await readFile(manifestPath), stack.originalTuiManifest);
    const installed = await drive('install');
    const current = await stack.request('/api/services/%40tui/pinned-release/check', {});
    assert.equal(current.status, 'current');
    assert.equal(current.currentTag, candidate.candidateTag);
    assert.deepEqual(await readFile(manifestPath), stack.originalTuiManifest);
    const provider = (await discoverServices(stack.servicesRoot)).find(service => service.manifest.id === '@tui');
    const active = await resolveActivatedOperatorExecutable(provider);
    assert.ok(active);
    const provenance = execFileSync(options.go ?? 'go', ['version', '-m', active], {encoding: 'utf8'});
    assert.ok(provenance.includes('vcs.modified=false'));
    assert.ok(provenance.includes('vcs.revision=' + candidate.candidateTag.slice(-7)));
    const health = await stack.verifyHealthy();
    assert.equal(health.generationId, stack.generationId);
    receipt = {scope: 'source-tui-real-core-pinned-release', coreRevision: revision,
      tuiRevision,
      previousTag: previous, installedTag: candidate.candidateTag, cancelled, installed,
      activeExecutableSha256: createHash('sha256').update(await readFile(active)).digest('hex'),
      originalManifestRetained: true, ...health};
  } finally {
    await stack.close();
  }
  receipt.cleanShutdown = true;
  await writeFile(path.join(output, 'receipt.json'), JSON.stringify(receipt, null, 2) + '\n', {mode: 0o600});
  return receipt;
}
if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  runPinnedReleaseE2e(parsePinnedReleaseOptions(process.argv.slice(2))).then(result => console.log(JSON.stringify(result))).catch(() => {
    console.error('Pinned release terminal E2E failed. Inspect the private output directory.');
    process.exitCode = 1;
  });
}
