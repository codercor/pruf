#!/usr/bin/env node
'use strict';

const { spawn } = require('child_process');

const { platform, arch } = process;
const combos = {
  'darwin+arm64': 'pruf-eval-darwin-arm64',
  'darwin+x64': 'pruf-eval-darwin-x64',
  'linux+arm64': 'pruf-eval-linux-arm64',
  'linux+x64': 'pruf-eval-linux-x64',
  'win32+x64': 'pruf-eval-win32-x64',
};
const pkg = combos[`${platform}+${arch}`];
const optional = require('../package.json').optionalDependencies || {};
if (pkg === undefined || !(pkg in optional)) {
  process.stderr.write(
    `pruf: unsupported platform ${platform}-${arch} (supported: darwin arm64/x64, linux arm64/x64, win32 x64)\n`
  );
  process.exit(1);
}

const executable = platform === 'win32' ? 'pruf.exe' : 'pruf';
let bin;
try {
  bin = require.resolve(`${pkg}/bin/${executable}`);
} catch {
  process.stderr.write(
    `pruf: platform package ${pkg} is not installed; rerun 'npm install pruf-eval' so npm fetches it. pruf never downloads binaries itself.\n`
  );
  process.exit(1);
}

spawn(bin, process.argv.slice(2), { stdio: 'inherit' }).on('close', (code) => {
  process.exit(code === null ? 1 : code);
});
