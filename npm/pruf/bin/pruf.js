#!/usr/bin/env node
'use strict';

const { spawn } = require('child_process');
const path = require('path');
const fs = require('fs');

function platformPackageName(platform, arch) {
  if (platform === 'darwin') {
    return arch === 'arm64' ? 'pruf-eval-darwin-arm64' : 'pruf-eval-darwin-x64';
  }
  if (platform === 'linux') {
    return arch === 'arm64' ? 'pruf-eval-linux-arm64' : 'pruf-eval-linux-x64';
  }
  if (platform === 'win32' && arch === 'x64') {
    return 'pruf-eval-win32-x64';
  }
  return null;
}

function resolveBinary(pkgName) {
  const pkgJsonPath = require.resolve(`${pkgName}/package.json`);
  const binDir = path.join(path.dirname(pkgJsonPath), 'bin');
  const exeName = process.platform === 'win32' ? 'pruf.exe' : 'pruf';
  const binPath = path.join(binDir, exeName);
  if (fs.existsSync(binPath)) {
    return binPath;
  }
  return null;
}

function main() {
  const { platform, arch } = process;
  const pkgName = platformPackageName(platform, arch);
  if (pkgName === null) {
    process.stderr.write(
      `pruf: unsupported platform ${platform}-${arch}. ` +
        'Supported: darwin-arm64, darwin-x64, linux-x64, linux-arm64, win32-x64.\n'
    );
    process.exit(1);
  }

  let binPath = null;
  try {
    binPath = resolveBinary(pkgName);
  } catch (_err) {
    binPath = null;
  }
  if (binPath === null) {
    process.stderr.write(
      `pruf: platform package '${pkgName}' is not installed. ` +
        "Reinstall pruf-eval with 'npm install pruf-eval' so npm fetches the " +
        'optional dependency for this platform. ' +
        'pruf never downloads binaries at invocation time.\n'
    );
    process.exit(1);
  }

  const args = process.argv.slice(2);
  const child = spawn(binPath, args, { stdio: 'inherit' });
  child.on('error', (err) => {
    process.stderr.write(`pruf: failed to launch ${binPath}: ${err.message}\n`);
    process.exit(1);
  });
  child.on('close', (code, signal) => {
    if (signal) {
      process.kill(process.pid, signal);
      process.exit(1);
    }
    process.exit(code === null ? 1 : code);
  });
}

main();
