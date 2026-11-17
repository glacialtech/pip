'use strict';
const fs = require('node:fs');
const path = require('node:path');
const { execFileSync } = require('node:child_process');
const root = path.resolve(__dirname, '..');
function sources(dir) {
  return fs.readdirSync(dir, { withFileTypes: true }).flatMap((entry) => {
    const file = path.join(dir, entry.name);
    return entry.isDirectory() ? sources(file) : /\.[cm]?js$/.test(entry.name) ? [file] : [];
  });
}
const files = [...sources(path.join(root, 'src')), ...fs.readdirSync(__dirname).filter((name) => /\.[cm]?js$/.test(name)).map((name) => path.join(__dirname, name))];
for (const file of files) {
  try { execFileSync(process.execPath, ['--check', file], { stdio: 'pipe', windowsHide: true }); }
  catch (err) { process.stderr.write(String(err.stderr || err.message)); process.exit(1); }
}
console.log(`Syntax checked ${files.length} JavaScript files.`);
