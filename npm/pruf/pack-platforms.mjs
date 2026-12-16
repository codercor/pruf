#!/usr/bin/env node
import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import crypto from 'node:crypto';

const { version } = JSON.parse(fs.readFileSync(new URL('package.json', import.meta.url)));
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
const sums = new Map();
for (const line of fs.readFileSync(path.join(dir, 'SHA256SUMS'), 'utf8').split('\n')) {
  const [digest, file] = line.trim().split(/\s+\*?/);
  if (file) sums.set(file, digest);
}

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
  const pkgDir = path.join(dir, 'npm', pkg);
  fs.mkdirSync(path.join(pkgDir, 'bin'), { recursive: true });
  const binary = path.join(pkgDir, 'bin', binName);
  const fd = fs.openSync(binary, 'w', 0o755);
  try {
    const options = { stdio: ['ignore', fd, 'inherit'] };
    const result = exe
      ? spawnSync('unzip', ['-p', archive, binName], options)
      : spawnSync('tar', ['-xOf', archive, `pruf-cli-${rustTarget}/${binName}`], options);
    if (result.status !== 0 || !fs.fstatSync(fd).size) {
      throw new Error(`Failed to extract ${binName} from ${archive}`);
    }
  } finally {
    fs.closeSync(fd);
  }
  fs.copyFileSync(new URL('../../LICENSE', import.meta.url), path.join(pkgDir, 'LICENSE'));
  const manifest = { name: pkg, version, os: [os], cpu: [cpu], license: 'MIT', files: ['bin/'] };
  fs.writeFileSync(path.join(pkgDir, 'package.json'), JSON.stringify(manifest, null, 2) + '\n');
  console.log(`ok ${pkg}`);
}
