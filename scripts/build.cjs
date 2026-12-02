'use strict';
const fs = require('node:fs');
const path = require('node:path');
const { execFileSync } = require('node:child_process');

const ROOT = path.resolve(__dirname, '..');
const r = (...p) => path.join(ROOT, ...p);

const RUNTIME_SCRIPTS = [
  'voice-input.py',
  'whisper-server/server.py',
  'whisper-server/requirements.txt',
  'audio/setup.py',
  'audio/tts_server.py',
  'audio/requirements.txt',
  'audio/encode_webm.py',
];

function run(cmd, args, cwd = ROOT) {
  execFileSync(cmd, args, { stdio: 'inherit', cwd });
}

function copyDir(src, dst) {
  if (!fs.existsSync(src)) return;
  fs.mkdirSync(dst, { recursive: true });
  for (const entry of fs.readdirSync(src, { withFileTypes: true })) {
    const s = path.join(src, entry.name);
    const d = path.join(dst, entry.name);
    if (entry.isDirectory()) copyDir(s, d);
    else fs.copyFileSync(s, d);
  }
}

function main() {
  const isWin = process.platform === 'win32';
  const nativeBin = isWin ? 'pip-native.exe' : 'pip-native';
  const appBin = isWin ? 'pip.exe' : 'pip';
  const outRoot = process.env.PIP_BUILD_OUT ? path.resolve(process.env.PIP_BUILD_OUT) : r('dist');
  const stageDir = path.join(outRoot, isWin ? 'pip-win32-x64' : 'pip-linux-x64');

  if (isWin) {
    console.log('1/3 Building native UIA/OCR helper (rust/pip-native)...');
    try {
      execFileSync('powershell', ['-NoProfile', '-Command', 'Get-Process pip, pip-native -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue; Start-Sleep -Milliseconds 150'], { stdio: 'ignore' });
    } catch {}
    run('cargo', ['build', '--release', '--manifest-path', r('rust', 'pip-native', 'Cargo.toml')]);
    const builtNative = r('rust', 'pip-native', 'target', 'release', nativeBin);
    if (fs.existsSync(builtNative)) {
      fs.copyFileSync(builtNative, r('scripts', nativeBin));
    }
  } else {
    console.log('1/3 Skipping native UIA/OCR helper (pip-native is Windows-only).');
  }

  console.log('2/3 Building Pip Tauri application (src-tauri)...');
  run('cargo', ['build', '--release', '--manifest-path', r('src-tauri', 'Cargo.toml')]);
  const builtApp = r('src-tauri', 'target', 'release', appBin);
  if (!fs.existsSync(builtApp)) {
    throw new Error(`Expected release binary not found at ${builtApp}`);
  }

  console.log('3/3 Staging portable release directory...');
  fs.rmSync(stageDir, { recursive: true, force: true });
  fs.mkdirSync(stageDir, { recursive: true });
  fs.copyFileSync(builtApp, path.join(stageDir, appBin));

  const scriptsOut = path.join(stageDir, 'scripts');
  const files = [...RUNTIME_SCRIPTS];
  if (fs.existsSync(r('scripts', nativeBin))) files.push(nativeBin);
  for (const f of files) {
    const srcFile = r('scripts', f);
    if (!fs.existsSync(srcFile)) continue;
    const dstFile = path.join(scriptsOut, f);
    fs.mkdirSync(path.dirname(dstFile), { recursive: true });
    fs.copyFileSync(srcFile, dstFile);
  }

  copyDir(r('browser-extension'), path.join(stageDir, 'browser-extension'));
  for (const doc of ['LICENSE', 'THIRD_PARTY_NOTICES.md', 'README.md', 'VERSION']) {
    if (fs.existsSync(r(doc))) fs.copyFileSync(r(doc), path.join(stageDir, doc));
  }
  if (!isWin && fs.existsSync(r('src-tauri', 'icons', '128x128.png'))) {
    fs.copyFileSync(r('src-tauri', 'icons', '128x128.png'), path.join(stageDir, 'pip.png'));
  }

  console.log('Built portable Rust release:', path.join(stageDir, appBin));
}

try {
  main();
} catch (err) {
  console.error('Build failed:', err.message);
  process.exit(1);
}
