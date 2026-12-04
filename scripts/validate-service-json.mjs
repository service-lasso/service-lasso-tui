#!/usr/bin/env node
// Validate service.json files with Core's own manifest validator.
// Usage: node scripts/validate-service-json.mjs --core-dir <built Core checkout> [--stamped] <file>...
import { readFile } from 'node:fs/promises';
import path from 'node:path';
import { pathToFileURL } from 'node:url';

const args = process.argv.slice(2);
const coreIndex = args.indexOf('--core-dir');
if (coreIndex < 0 || !args[coreIndex + 1]) throw new Error('--core-dir <built Core checkout> is required');
const coreDir = path.resolve(args[coreIndex + 1]);
args.splice(coreIndex, 2);
const stamped = args.includes('--stamped');
const files = args.filter((value) => value !== '--stamped');
if (files.length === 0) throw new Error('at least one service.json path is required');

const { validateServiceManifest } = await import(pathToFileURL(path.join(coreDir, 'dist', 'runtime', 'discovery', 'validateManifest.js')).href);
const requiredPlatforms = ['win32-x64', 'linux-x64', 'linux-arm64', 'darwin-arm64', 'darwin-x64'];
for (const file of files) {
  const raw = JSON.parse(await readFile(file, 'utf8'));
  const manifest = validateServiceManifest(raw, file);
  const platforms = manifest.artifact?.platforms ?? {};
  for (const key of requiredPlatforms) {
    if (!platforms[key]) throw new Error(`${file}: missing artifact platform ${key}`);
    if (!platforms[key].command) throw new Error(`${file}: platform ${key} has no command`);
  }
  if (stamped) {
    if (!manifest.artifact.source.tag || manifest.artifact.source.channel) throw new Error(`${file}: stamped manifest must pin an exact tag`);
    for (const [key, entry] of Object.entries(platforms)) {
      if (entry.assetName.includes('{version}') || !entry.assetName.includes(manifest.version)) throw new Error(`${file}: ${key} asset is not stamped with ${manifest.version}`);
      if (!/^[a-f0-9]{64}$/.test(entry.sha256 ?? '')) throw new Error(`${file}: ${key} has no sha256`);
      if (entry.checksum?.assetName !== 'SHA256SUMS.txt') throw new Error(`${file}: ${key} has no SHA256SUMS.txt checksum reference`);
      if (!entry.assetUrl?.startsWith(`https://github.com/${manifest.artifact.source.repo}/releases/download/`)) throw new Error(`${file}: ${key} has no release asset URL`);
    }
  } else if (manifest.artifact.source.channel !== 'latest') throw new Error(`${file}: source template must use the latest channel`);
  process.stdout.write(`valid ${manifest.id} ${manifest.version} (${Object.keys(platforms).join(', ')}) ${file}\n`);
}
