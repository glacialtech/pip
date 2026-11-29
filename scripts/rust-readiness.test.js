'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const { spawn } = require('node:child_process');

const ROOT = path.resolve(__dirname, '..');
const r = (...p) => path.join(ROOT, ...p);

test('Electron legacy directories and dependencies are completely removed', () => {
  for (const legacy of ['src/main', 'src/preload', 'src/bootstrapper', 'src/renderer/canvas', 'node_modules', 'package-lock.json']) {
    assert.equal(fs.existsSync(r(legacy)), false, `Legacy path should not exist: ${legacy}`);
  }
  const pkg = JSON.parse(fs.readFileSync(r('package.json'), 'utf8'));
  assert.equal(pkg.dependencies, undefined, 'package.json must have zero runtime npm dependencies');
  assert.equal(pkg.devDependencies, undefined, 'package.json must have zero Electron devDependencies');
  assert.equal(pkg.main, undefined, 'package.json must not point to an Electron main script');
});

test('Version metadata matches across VERSION, package.json, Cargo.toml, and tauri.conf.json', () => {
  const version = fs.readFileSync(r('VERSION'), 'utf8').trim();
  assert.match(version, /^\d+\.\d+\.\d+$/);

  const pkg = JSON.parse(fs.readFileSync(r('package.json'), 'utf8'));
  const tauriConf = JSON.parse(fs.readFileSync(r('src-tauri', 'tauri.conf.json'), 'utf8'));
  const cargoToml = fs.readFileSync(r('src-tauri', 'Cargo.toml'), 'utf8');

  assert.equal(pkg.version, version);
  assert.equal(tauriConf.version, version);
  assert.match(cargoToml, new RegExp(`^version\\s*=\\s*"${version.replace(/\./g, '\\.')}"`, 'm'));
});

test('window.pip shim covers every renderer call and maps to registered Tauri commands', () => {
  const shimSrc = fs.readFileSync(r('src-tauri', 'shim', 'pip-shim.js'), 'utf8');
  const libSrc = fs.readFileSync(r('src-tauri', 'src', 'lib.rs'), 'utf8');

  // Every inv('cmd_name') in pip-shim.js must be registered in generate_handler! in lib.rs
  const invoked = [...shimSrc.matchAll(/\binv\(\s*'([a-zA-Z0-9_]+)'/g)].map((m) => m[1]);
  assert.ok(invoked.length >= 60, `Expected >=60 IPC commands in shim, got ${invoked.length}`);
  for (const cmd of invoked) {
    assert.match(libSrc, new RegExp(`\\bipc::${cmd}\\b`), `Tauri command ipc::${cmd} missing from lib.rs generate_handler!`);
  }

  // No Pip Cloud remnants in providers or renderer
  const providersRs = fs.readFileSync(r('src-tauri', 'src', 'providers.rs'), 'utf8');
  assert.doesNotMatch(providersRs, /pipcloud|Pip Cloud/i);
});

test('Bundled skills, expansion pack, and 50-game profiles are intact for Rust compile-time embedding', () => {
  const routes = JSON.parse(fs.readFileSync(r('src', 'skills', 'routes.json'), 'utf8'));
  const expansion = JSON.parse(fs.readFileSync(r('src', 'skills', 'expansion-50.json'), 'utf8'));
  const games = JSON.parse(fs.readFileSync(r('src', 'skills', 'pc-game-understanding', 'profiles.json'), 'utf8'));

  assert.ok(Array.isArray(routes) && routes.length >= 60);
  assert.equal(expansion.length, 50);
  assert.equal(games.profiles.length, 50);

  const tauriConf = JSON.parse(fs.readFileSync(r('src-tauri', 'tauri.conf.json'), 'utf8'));
  for (const relSrc of Object.keys(tauriConf.bundle?.resources || {})) {
    const resolved = path.resolve(r('src-tauri'), relSrc);
    assert.ok(fs.existsSync(resolved), `Bundled resource missing on disk: ${relSrc} -> ${resolved}`);
  }
});

test('Rust pip-native.exe helper daemon responds to foreground, sysinfo, vocab, and locate', { skip: process.platform !== 'win32' }, async () => {
  const exe = r('scripts', 'pip-native.exe');
  assert.ok(fs.existsSync(exe), 'scripts/pip-native.exe must exist');

  const child = spawn(exe, ['--daemon'], { stdio: ['pipe', 'pipe', 'ignore'], windowsHide: true });
  let buf = '';
  const pending = new Map();
  child.stdout.setEncoding('utf8');
  child.stdout.on('data', (chunk) => {
    buf += chunk;
    let idx;
    while ((idx = buf.indexOf('\n')) >= 0) {
      const line = buf.slice(0, idx).trim();
      buf = buf.slice(idx + 1);
      if (!line) continue;
      const msg = JSON.parse(line);
      const res = pending.get(msg.id);
      if (res) {
        pending.delete(msg.id);
        res(msg);
      }
    }
  });

  const call = (id, cmd, extra = {}) =>
    new Promise((resolve, reject) => {
      const t = setTimeout(() => reject(new Error(`pip-native timeout on ${cmd}`)), 5000);
      pending.set(id, (msg) => {
        clearTimeout(t);
        resolve(msg);
      });
      child.stdin.write(JSON.stringify({ id, cmd, ...extra }) + '\n');
    });

  try {
    const fg = await call(1, 'foreground');
    assert.equal(fg.ok, true);
    assert.equal(typeof fg.data.title, 'string');

    const sys = await call(2, 'sysinfo');
    assert.equal(sys.ok, true);
    assert.equal(typeof sys.data.gpu, 'string');

    const voc = await call(3, 'vocab');
    assert.equal(voc.ok, true);
    assert.ok(Array.isArray(voc.data.openApps) && Array.isArray(voc.data.installedApps));

    const loc = await call(4, 'locate', { target: '__nonexistent_pip_target_xyz__' });
    assert.equal(loc.ok, true);

    const uiLoc = await call(5, 'ui_locate', { target: '__nonexistent_pip_target_xyz__' });
    assert.equal(uiLoc.ok, true);

    const uiLay = await call(6, 'ui_layout');
    assert.equal(uiLay.ok, true);
    assert.equal(typeof uiLay.data, 'string');

    const missFoc = await call(7, 'focus', { query: '__nonexistent_pip_window_xyz__' });
    assert.equal(missFoc.ok, true);
    assert.ok(String(missFoc.data).startsWith('error:'), `Expected focus miss to start with error:, got ${missFoc.data}`);

    const curEl = await call(8, 'ui_at_cursor');
    assert.equal(curEl.ok, true);
    assert.equal(typeof curEl.data, 'string');

    const icoStat = fs.statSync(r('src-tauri', 'icons', 'icon.ico'));
    assert.ok(icoStat.size > 10000, `Expected multi-resolution Pip mascot icon.ico > 10KB, got ${icoStat.size}`);
  } finally {
    const exited = new Promise((resolve) => child.once('close', resolve));
    try { child.stdin.end(); } catch {}
    child.kill();
    await exited;
  }
});
