import { createHash } from 'node:crypto';
import { chmod, lstat, readFile, realpath, unlink } from 'node:fs/promises';
import path from 'node:path';
import { pathToFileURL } from 'node:url';

const echoId = 'echo-tui';
const fixtureId = 'terminal-geometry-proof';
const echoTag = '2026.10.28-75d046b';
const echoAssets = {
  linux: '1ef3c0e61e7450d3eadfbbb62e87ecd50693b964b82e304fae014ce93425b078',
  darwin: '26a1434df861ca1de0a403f2d74dfda70d9b685cc1cce089716f534828230cd1',
  win32: '866a633a0d2c6e95a095a72db39f5b86504f4ae48fe925452def03a7c3a48481',
};

function samePath(a, b) {
  return process.platform === 'win32' ? a.toLowerCase() === b.toLowerCase() : a === b;
}

async function ownedDirectory(directory, privacy, mode) {
  try {
    const info = await lstat(directory);
    if (!info.isDirectory() || info.isSymbolicLink() || !samePath(await realpath(directory), directory)) {
      throw new Error('Owned terminal directory required');
    }
  } catch (error) {
    if (error.code !== 'ENOENT' || mode !== 'create') throw error;
    await privacy.createPrivateDirectory(directory);
  }
}

async function existingFile(file) {
  try {
    const info = await lstat(file);
    if (!info.isFile() || info.isSymbolicLink() || !samePath(await realpath(file), file)) {
      throw new Error('Regular native helper file required');
    }
    return await readFile(file);
  } catch (error) {
    if (error.code !== 'ENOENT') throw error;
    return null;
  }
}

const digest = bytes => createHash('sha256').update(bytes).digest('hex');

export async function prepareTerminalHelper(coreDir, privacy) {
  const { PTY_HELPER_RELEASE } = await import(pathToFileURL(path.join(coreDir, 'scripts/pty-helper-release.mjs')).href);
  const platform = `${process.platform}-${process.arch}`;
  const asset = PTY_HELPER_RELEASE.assets.find(row => row.platform === platform);
  if (!asset) throw new Error('No pinned native helper for this platform');
  const native = path.join(coreDir, 'native');
  const directory = path.join(native, 'pty');
  const platformDirectory = path.join(directory, platform);
  for (const entry of [native, directory, platformDirectory]) {
    await ownedDirectory(entry, privacy, 'create');
  }
  const executable = path.join(platformDirectory, asset.executable);
  const manifest = path.join(directory, 'checksums.json');
  const entry = `${platform}/${asset.executable}`;
  const priorBytes = await existingFile(executable);
  const priorManifest = await existingFile(manifest);
  if (priorBytes || priorManifest) {
    if (!priorBytes || digest(priorBytes) !== asset.sha256 ||
        !priorManifest || JSON.parse(priorManifest)[entry] !== asset.sha256) {
      throw new Error('Existing native helper differs from the exact Core release pin');
    }
    return { sha256: asset.sha256, cleanup: async () => {} };
  }

  const response = await fetch(`https://github.com/${PTY_HELPER_RELEASE.repository}/releases/download/${PTY_HELPER_RELEASE.tag}/${asset.name}`,
    { signal: AbortSignal.timeout(45_000) });
  if (!response.ok) throw new Error('Pinned native helper download failed');
  const data = Buffer.from(await response.arrayBuffer());
  if (digest(data) !== asset.sha256) throw new Error('Pinned native helper checksum mismatch');
  const exactManifest = JSON.stringify({ [entry]: asset.sha256 }) + '\n';
  const ownedFiles = [];
  async function remember(file, sha256) {
    const identity = await lstat(file, {bigint: true});
    if (identity.isSymbolicLink() || !identity.isFile()) throw new Error('Native helper output changed');
    ownedFiles.push({ file, sha256, dev: identity.dev, ino: identity.ino });
  }
  const cleanup = async () => {
    while (ownedFiles.length > 0) {
      const owned = ownedFiles.at(-1);
      const bytes = await existingFile(owned.file);
      const identity = await lstat(owned.file, {bigint: true});
      if (!bytes || digest(bytes) !== owned.sha256 || !identity.isFile() ||
          identity.dev !== owned.dev || identity.ino !== owned.ino) {
        throw new Error('Owned native helper output changed');
      }
      await unlink(owned.file);
      ownedFiles.pop();
    }
  };
  try {
    await privacy.writePrivateFile(executable, data);
    await remember(executable, asset.sha256);
    if (process.platform !== 'win32') await chmod(executable, 0o700);
    await privacy.writePrivateFile(manifest, exactManifest);
    await remember(manifest, digest(exactManifest));
  } catch (error) {
    await cleanup();
    throw error;
  }
  return { sha256: asset.sha256, cleanup };
}

async function terminalLifecycle(connection, service, action) {
  const response = await fetch(new URL(`/api/services/${service}/${action}`, connection.url), {
    method: 'POST',
    headers: {'x-service-lasso-admin-token': connection.token, 'content-type': 'application/json'},
    body: JSON.stringify({confirm: true}),
    signal: AbortSignal.timeout(30_000),
  });
  if (!response.ok) throw new Error(`Owned terminal fixture ${action} failed (${response.status})`);
  const result = await response.json();
  if (result.ok !== true || result.result?.ok === false) throw new Error(`Owned terminal fixture ${action} failed`);
}

async function fixtureRunning(connection, service) {
  const response = await fetch(new URL(`/api/operator/v2/services/${service}`, connection.url), {
    headers: {'x-service-lasso-admin-token': connection.token},
    signal: AbortSignal.timeout(5_000),
  });
  if (!response.ok) throw new Error('Owned terminal fixture readback failed');
  const value = (await response.json()).data?.summary;
  if (value?.serviceId !== service || !['yes', 'no'].includes(value.running)) {
    throw new Error('Owned terminal fixture running state was inconclusive');
  }
  return value.running === 'yes';
}

export async function stopTerminalFixtures(connection, started) {
  for (const id of started) {
    if (await fixtureRunning(connection, id)) await terminalLifecycle(connection, id, 'stop');
    if (await fixtureRunning(connection, id)) throw new Error('Owned terminal fixture cleanup failed');
  }
}

export async function prepareTerminalFixtures(coreDir, backendOutput, privacy) {
  const services = path.join(backendOutput, 'services');
  await ownedDirectory(services, privacy, 'create');
  const echo = JSON.parse(await readFile(path.join(coreDir, 'services', echoId, 'service.json'), 'utf8'));
  const echoPlatform = echo.artifact.platforms[process.platform];
  if (echo.id !== echoId || echo.artifact.source.repo !== 'service-lasso/lasso-echoservice' ||
      echo.artifact.source.tag !== echoTag || !echoPlatform || !echoAssets[process.platform]) {
    throw new Error('Exact published Echo service definition required');
  }
  echo.autostart = false;
  echo.terminal = { enabled: true, rows: 32, cols: 120 };
  echo.artifact.platforms[process.platform] = {
    ...echoPlatform,
    assetUrl: `https://github.com/service-lasso/lasso-echoservice/releases/download/${echoTag}/${echoPlatform.assetName}`,
    sha256: echoAssets[process.platform],
  };
  const echoRoot = path.join(services, echoId);
  await privacy.createPrivateDirectory(echoRoot);
  await privacy.writePrivateJsonFile(path.join(echoRoot, 'service.json'), echo);

  const fixtureRoot = path.join(services, fixtureId);
  await privacy.createPrivateDirectory(fixtureRoot);
  const executable = path.join(fixtureRoot, 'terminal-fixture.cjs');
  await privacy.writePrivateFile(executable, [
    "process.stdin.setRawMode(true);",
    "process.stdin.resume();",
    "process.stdout.write('TERMINAL_FIXTURE_READY\\r\\n');",
    "process.stdout.write('\\x1b]52;c;HOST_CLIPBOARD_CANARY\\x07\\x1b]8;;https://example.invalid/HOST_LINK_CANARY\\x1b\\\\');",
    "process.stdout.write(Buffer.from([0xe7]));",
    "setTimeout(() => process.stdout.write(Buffer.from([0x95,0x8c])), 50);",
    "let requests = 0;",
    "const geometry = (label) => process.stdout.write('\\r\\n' + label + ':' + process.stdout.columns + 'x' + process.stdout.rows + ';');",
    "process.stdout.on('resize', () => geometry('RESIZE'));",
    "process.stdin.on('data', bytes => {",
    "  if (bytes.includes(103)) geometry('GEOMETRY_REPLY_' + ++requests);",
    "  if (bytes.includes(113)) process.stdout.write('\\r\\nTERMINAL_FIXTURE_FINAL', () => process.exit(0));",
    "});",
  ].join('\n'));
  await privacy.writePrivateJsonFile(path.join(fixtureRoot, 'service.json'), {
    id: fixtureId, name: 'Native terminal geometry proof', description: 'Owned native terminal fixture',
    enabled: true, autostart: false, executable: process.execPath, args: [executable],
    terminal: { enabled: true, rows: 32, cols: 120 },
    healthcheck: { type: 'process' },
  });
  return { echoTag, echoAssetSHA256: echoAssets[process.platform] };
}

export async function startTerminalFixtures(connection, started) {
  for (const id of [echoId, fixtureId]) {
    for (const action of ['install', 'config', 'start']) {
      if (action === 'start') started.push(id);
      await terminalLifecycle(connection, id, action);
    }
  }
}
