'use strict';
const fs = require('node:fs');
const path = require('node:path');
const { execFileSync } = require('node:child_process');

const root = path.resolve(__dirname, '..');
const SKIP_DIRS = new Set(['.venv', 'models', '__pycache__', 'target', '.git']);

function sources(dir) {
  if (!fs.existsSync(dir)) return [];
  return fs.readdirSync(dir, { withFileTypes: true }).flatMap((entry) => {
    if (SKIP_DIRS.has(entry.name)) return [];
    const file = path.join(dir, entry.name);
    return entry.isDirectory() ? sources(file) : /\.[cm]?js$/.test(entry.name) ? [file] : [];
  });
}

const files = [
  ...sources(path.join(root, 'frontend', 'renderer')),
  ...sources(path.join(root, 'src-tauri', 'shim')),
  ...sources(path.join(root, 'browser-extension')),
  ...sources(path.join(root, 'scripts')),
];

for (const file of files) {
  try {
    execFileSync(process.execPath, ['--check', file], { stdio: 'pipe', windowsHide: true });
  } catch (err) {
    process.stderr.write(String(err.stderr || err.message));
    process.exit(1);
  }
}
console.log(`Syntax checked ${files.length} JavaScript files.`);
