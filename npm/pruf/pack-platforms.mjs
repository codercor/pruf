#!/usr/bin/env node
'use strict';

import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import crypto from 'node:crypto';
import os from 'node:os';
import { fileURLToPath } from 'node:url';

const SCRIPT_DIR = path.dirname(fileURLToPath(import.meta.url));
const NPM_ROOT = path.dirname(SCRIPT_DIR);

const TARGETS = [
  {
    rustTarget: 'aarch64-apple-darwin',
    pkg: 'pruf-eval-darwin-arm64',
    os: 'darwin',
    cpu: 'arm64',
    exe: false,
  },
  {
    rustTarget: 'x86_64-apple-darwin',
    pkg: 'pruf-eval-darwin-x64',
    os: 'darwin',
    cpu: 'x64',
    exe: false,
  },
  {
    rustTarget: 'x86_64-unknown-linux-musl',
    pkg: 'pruf-eval-linux-x64',
    os: 'linux',
    cpu: 'x64',
    exe: false,
  },
  {
    rustTarget: 'aarch64-unknown-linux-musl',
    pkg: 'pruf-eval-linux-arm64',
    os: 'linux',
    cpu: 'arm64',
    exe: false,
  },
  {
    rustTarget: 'x86_64-pc-windows-msvc',
    pkg: 'pruf-eval-win32-x64',
    os: 'win32',
    cpu: 'x64',
    exe: true,
  },
];

function parseArgs(argv) {
  const opts = {
    distDir: 'dist',
    outRoot: NPM_ROOT,
    version: null,
    fixtureBin: null,
    skipPackCheck: false,
  };
  for (let i = 0; i < argv.length; i++) {
    const a = argv[i];
    if (a === '--dist-dir') opts.distDir = argv[++i];
    else if (a === '--out-dir') opts.outRoot = argv[++i];
    else if (a === '--version') opts.version = argv[++i];
    else if (a === '--fixture-bin') opts.fixtureBin = argv[++i];
    else if (a === '--skip-pack-check') opts.skipPackCheck = true;
    else {
      process.stderr.write(`pack-platforms: unknown argument ${a}\n`);
      process.exit(2);
    }
  }
  return opts;
}

function sha256File(filePath) {
  const h = crypto.createHash('sha256');
  h.update(fs.readFileSync(filePath));
  return h.digest('hex');
}

function verifyChecksum(archivePath) {
  const sumPath = `${archivePath}.sha256`;
  if (!fs.existsSync(sumPath)) return true;
  const expected = fs
    .readFileSync(sumPath, 'utf8')
    .trim()
    .split(/\s+/)[0]
    .toLowerCase();
  const actual = sha256File(archivePath);
  if (expected !== actual) {
    process.stderr.write(
      `pack-platforms: checksum mismatch for ${archivePath}: expected ${expected}, got ${actual}\n`
    );
    return false;
  }
  return true;
}

function extractArchive(archivePath, destDir) {
  fs.mkdirSync(destDir, { recursive: true });
  if (archivePath.endsWith('.zip')) {
    let r = spawnSync('tar', ['-xf', archivePath, '-C', destDir]);
    if (r.status !== 0) {
      r = spawnSync('unzip', ['-o', archivePath, '-d', destDir]);
    }
    return r.status === 0;
  }
  const r = spawnSync('tar', ['-xf', archivePath, '-C', destDir]);
  if (r.status !== 0) {
    process.stderr.write(
      `pack-platforms: failed to extract ${archivePath}: ${r.stderr ? r.stderr.toString().trim() : 'unknown error'}\n`
    );
  }
  return r.status === 0;
}

function findNestedBinary(extractDir, rustTarget, exe) {
  const binName = exe ? 'pruf.exe' : 'pruf';
  const nested = path.join(extractDir, `pruf-cli-${rustTarget}`, binName);
  if (fs.existsSync(nested)) return nested;
  const flat = path.join(extractDir, binName);
  if (fs.existsSync(flat)) return flat;
  return null;
}

function locateBinary(distDir, entry) {
  const base = `pruf-cli-${entry.rustTarget}`;
  const tarPath = path.join(distDir, `${base}.tar.xz`);
  const zipPath = path.join(distDir, `${base}.zip`);
  for (const archivePath of [tarPath, zipPath]) {
    if (!fs.existsSync(archivePath)) continue;
    if (!verifyChecksum(archivePath)) return { error: 'checksum' };
    const extractDir = fs.mkdtempSync(path.join(fs.realpathSync(os.tmpdir()), 'pruf-pack-'));
    try {
      if (!extractArchive(archivePath, extractDir)) return { error: 'extract' };
      const bin = findNestedBinary(extractDir, entry.rustTarget, entry.exe);
      if (bin) {
        const stagingDir = fs.mkdtempSync(
          path.join(fs.realpathSync(os.tmpdir()), 'pruf-bin-')
        );
        const staged = path.join(stagingDir, path.basename(bin));
        fs.copyFileSync(bin, staged);
        return { bin: staged };
      }
    } finally {
      fs.rmSync(extractDir, { recursive: true, force: true });
    }
    return { error: 'archive-layout' };
  }
  const dir = path.join(distDir, base);
  if (fs.existsSync(dir) && fs.statSync(dir).isDirectory()) {
    const bin = findNestedBinary(dir, entry.rustTarget, entry.exe);
    if (bin) return { bin };
    return { error: 'dir-layout' };
  }
  return { error: 'missing' };
}

function writePlatformPackage(outRoot, entry, version, binSource) {
  const pkgDir = path.join(outRoot, entry.pkg);
  const binDir = path.join(pkgDir, 'bin');
  fs.rmSync(pkgDir, { recursive: true, force: true });
  fs.mkdirSync(binDir, { recursive: true });
  const destBin = path.join(binDir, entry.exe ? 'pruf.exe' : 'pruf');
  fs.copyFileSync(binSource, destBin);
  fs.chmodSync(destBin, 0o755);
  const manifest = {
    name: entry.pkg,
    version,
    description: `pruf binary for ${entry.os}-${entry.cpu} (${entry.rustTarget})`,
    license: 'MIT',
    os: [entry.os],
    cpu: [entry.cpu],
    files: ['bin/'],
    repository: {
      type: 'git',
      url: 'git+https://github.com/codercor/pruf.git',
    },
  };
  fs.writeFileSync(
    path.join(pkgDir, 'package.json'),
    `${JSON.stringify(manifest, null, 2)}\n`
  );
  return pkgDir;
}

function npmPackDryRun(pkgDir) {
  const r = spawnSync('npm', ['pack', '--dry-run'], {
    cwd: pkgDir,
    encoding: 'utf8',
  });
  return r.status === 0;
}

function main() {
  const opts = parseArgs(process.argv.slice(2));
  const version =
    opts.version !== null ? opts.version : '0.1.0';

  if (opts.fixtureBin !== null && !fs.existsSync(opts.fixtureBin)) {
    process.stderr.write(
      `pack-platforms: fixture binary not found: ${opts.fixtureBin}\n`
    );
    process.exit(1);
  }

  const results = [];
  const cleanupDirs = [];
  for (const entry of TARGETS) {
    let binSource;
    if (opts.fixtureBin !== null) {
      binSource = opts.fixtureBin;
    } else {
      const loc = locateBinary(path.resolve(opts.distDir), entry);
      if (loc.error) {
        results.push({ entry, status: `fail:${loc.error}` });
        continue;
      }
      binSource = loc.bin;
      cleanupDirs.push(path.dirname(loc.bin));
    }
    const pkgDir = writePlatformPackage(
      path.resolve(opts.outRoot),
      entry,
      version,
      binSource
    );
    let packOk = null;
    if (!opts.skipPackCheck) {
      packOk = npmPackDryRun(pkgDir);
    }
    results.push({ entry, status: packOk === false ? 'fail:pack' : 'ok', pkgDir });
  }

  const failures = results.filter((r) => r.status !== 'ok');
  for (const r of results) {
    if (r.status === 'ok') {
      console.log(`ok    ${r.entry.pkg} (${r.entry.rustTarget})`);
    } else {
      console.error(`FAIL  ${r.entry.pkg} (${r.entry.rustTarget}): ${r.status}`);
    }
  }
  if (failures.length > 0) {
    for (const dir of cleanupDirs) fs.rmSync(dir, { recursive: true, force: true });
    process.exit(1);
  }
  for (const dir of cleanupDirs) fs.rmSync(dir, { recursive: true, force: true });

  console.log('\nPublish commands (from npm/):');
  console.log('  npm publish pruf-eval-darwin-arm64/');
  console.log('  npm publish pruf-eval-darwin-x64/');
  console.log('  npm publish pruf-eval-linux-x64/');
  console.log('  npm publish pruf-eval-linux-arm64/');
  console.log('  npm publish pruf-eval-win32-x64/');
  console.log('  npm publish pruf/');
}

main();
