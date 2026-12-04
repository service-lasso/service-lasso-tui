#!/usr/bin/env node
// Stamp the source service.json template into the release manifest published
// beside the archives: exact version and tag, concrete asset names and URLs,
// per-archive SHA-256 and the release SHA256SUMS.txt checksum reference.
import { createHash } from 'node:crypto';
import { readFile, writeFile } from 'node:fs/promises';
import path from 'node:path';
import { pathToFileURL } from 'node:url';

function options(argv) {
  const out = {};
  for (let i = 0; i < argv.length; i += 2) {
    const name = argv[i]?.replace(/^--/, '');
    if (!['template', 'version', 'tag', 'asset-dir', 'output'].includes(name) || argv[i + 1] === undefined) throw new Error(`unknown or incomplete option ${argv[i]}`);
    out[name] = argv[i + 1];
  }
  for (const name of ['version', 'tag', 'asset-dir']) if (!out[name]) throw new Error(`--${name} is required`);
  out.template ??= 'service.json';
  out.output ??= path.join(out['asset-dir'], 'service.json');
  return out;
}

export async function stamp({ template, version, tag, assetDir }) {
  const manifest = JSON.parse(await readFile(template, 'utf8'));
  const source = manifest.artifact?.source;
  if (source?.type !== 'github-release' || typeof source.repo !== 'string') throw new Error('service.json artifact.source must be a github-release');
  manifest.version = version;
  manifest.artifact.source = { type: 'github-release', repo: source.repo, tag };
  for (const [platform, entry] of Object.entries(manifest.artifact.platforms ?? {})) {
    if (typeof entry.assetName !== 'string') throw new Error(`platform ${platform} has no assetName`);
    const assetName = entry.assetName.replaceAll('{version}', version);
    const bytes = await readFile(path.join(assetDir, assetName));
    manifest.artifact.platforms[platform] = {
      ...entry,
      assetName,
      assetUrl: `https://github.com/${source.repo}/releases/download/${encodeURIComponent(tag)}/${encodeURIComponent(assetName)}`,
      sha256: createHash('sha256').update(bytes).digest('hex'),
      checksum: { algorithm: 'sha256', assetName: 'SHA256SUMS.txt' },
    };
  }
  return manifest;
}

if (process.argv[1] && import.meta.url === pathToFileURL(path.resolve(process.argv[1])).href) {
  const opts = options(process.argv.slice(2));
  const manifest = await stamp({ template: opts.template, version: opts.version, tag: opts.tag, assetDir: opts['asset-dir'] });
  await writeFile(opts.output, JSON.stringify(manifest, null, 2) + '\n');
  process.stdout.write(`${opts.output}\n`);
}
