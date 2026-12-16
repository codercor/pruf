#!/usr/bin/env node
'use strict';

const { spawn } = require('child_process');

const { platform, arch } = process;
const pkg = `pruf-eval-${platform}-${arch}`;
if (!(pkg in require('../package.json').optionalDependencies)) {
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

const child = spawn(bin, process.argv.slice(2), { stdio: 'inherit' });
child.on('error', (error) => console.error(`pruf: ${error.message}`));
child.on('close', (code) => { process.exitCode = code ?? 1; });
