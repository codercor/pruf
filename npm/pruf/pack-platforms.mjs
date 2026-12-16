#!/usr/bin/env node
'use strict';

import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import crypto from 'node:crypto';

const SCRIPT_DIR = path.dirname(new URL(import.meta.url).pathname);
const VERSION = JSON.parse(
  fs.readFileSync(path.join(SCRIPT_DIR, 'package.json'), 'utf8')
).version;
const TARGETS = [
  ['aarch64-apple-darwin', 'pruf-eval-darwin-arm64', 'darwin', 'arm64'],
  ['x86_64-apple-darwin', 'pruf-eval-darwin-x64', 'darwin', 'x64'],
  ['x86_64-unknown-linux-musl', 'pruf-eval-linux-x64', 'linux', 'x64'],
  ['aarch64-unknown-linux-musl', 'pruf-eval-linux-arm64', 'linux', 'arm64'],
  ['x86_64-pc-windows-msvc', 'pruf-eval-win32-x64', 'win32', 'x64'],
];

const dir = process.argv[2];
if (dir === undefined) {
  process.stderr.write('usage: node pack-platforms.mjs <release-dir>\n');
  process.exit(2);
}
const sumsPath = path.join(dir, 'SHA256SUMS');
if (!fs.existsSync(sumsPath)) {
  process.stderr.write(`pack-platforms: ${sumsPath} not found\n`);
  process.exit(1);
}
const sums = new Map(
  fs
    .readFileSync(sumsPath, 'utf8')
    .trim()
    .split('\n')
    .map((line) => {
      const parts = line.trim().split(/\s+/);
      return [parts[2] ?? parts[1], parts[0].toLowerCase()];
    })
);

for (const [rustTarget, pkg, os, cpu] of TARGETS) {
  const exe = os === 'win32';
  const archive = path.join(dir, `pruf-cli-${rustTarget}.${exe ? 'zip' : 'tar.xz'}`);
  const expected = sums.get(path.basename(archive));
  const actual = crypto
    .createHash('sha256')
    .update(fs.readFileSync(archive))
    .digest('hex');
  if (expected === undefined || expected !== actual) {
    process.stderr.write(
      `pack-platforms: checksum mismatch for ${archive} (expected ${expected}, got ${actual})\n`
    );
    process.exit(1);
  }
  const binName = exe ? 'pruf.exe' : 'pruf';
  const entry = `pruf-cli-${rustTarget}/${binName}`;
  const r = exe
    ? spawnSync('unzip', ['-p', archive, entry])
    : spawnSync('tar', ['-xOf', archive, entry]);
  if (r.status !== 0 || r.stdout.length === 0) {
    process.stderr.write(
      `pack-platforms: failed to extract ${entry} from ${archive}\n`
    );
    process.exit(1);
  }
  const binDir = path.join(dir, 'npm', pkg, 'bin');
  fs.mkdirSync(binDir, { recursive: true });
  fs.writeFileSync(path.join(binDir, binName), r.stdout);
  fs.chmodSync(path.join(binDir, binName), 0o755);
  fs.copyFileSync(
    path.join(SCRIPT_DIR, '..', '..', 'LICENSE'),
    path.join(dir, 'npm', pkg, 'LICENSE')
  );
  fs.writeFileSync(
    path.join(dir, 'npm', pkg, 'package.json'),
    `${JSON.stringify(
      {
        name: pkg,
        version: VERSION,
        os: [os],
        cpu: [cpu],
        license: 'MIT',
        files: ['bin/', 'LICENSE'],
      },
      null,
      2
    )}\n`
  );
  console.log(`ok ${pkg}`);
}
