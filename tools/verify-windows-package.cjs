/** Reject unexpected project files or mismatched native payloads before NSIS runs. */
const { getRawHeader } = require('@electron/asar');
const { Arch } = require('electron-builder');
const { existsSync } = require('node:fs');
const { join } = require('node:path');
const assert = require('node:assert/strict');

module.exports = ({ electronPlatformName, appOutDir, arch }) => {
  if (electronPlatformName !== 'win32') return;
  const target = Arch[arch];
  const archive = join(appOutDir, 'resources', 'app.asar');
  const entries = getRawHeader(archive).header.files;
  assert.deepEqual(Object.keys(entries).sort(), ['node_modules', 'out', 'package.json'],
    'Unexpected app.asar contents. Check the files allowlist before distributing.');
  const base = ['node_modules', 'onnxruntime-node', 'bin', 'napi-v3'];
  const platforms = base.reduce((files, key) => files[key].files, entries);
  assert.deepEqual(Object.keys(platforms), ['win32']);
  assert.deepEqual(Object.keys(platforms.win32.files), [target]);
  for (const file of ['onnxruntime_binding.node', 'onnxruntime.dll', 'DirectML.dll']) {
    assert.ok(existsSync(join(archive + '.unpacked', ...base, 'win32', target, file)), 'Missing ' + file);
  }
  console.log('[verify-windows-package] app.asar allowlist and win32/' + target + ' native files OK');
};
