'use strict';
const fs = require('fs');
const path = require('path');
const { execFileSync } = require('child_process');

const ROOT = path.resolve(__dirname, '..');
const BUILD = path.join(ROOT, 'build');
const r = (...p) => path.join(ROOT, ...p);

const RUNTIME_FILES = [
  'voice-input.py',
  'whisper-server/server.py',
  'whisper-server/requirements.txt',
  'audio/setup.py',
  'audio/tts_server.py',
  'audio/requirements.txt',
];

function stageRuntime(platform) {
  const out = path.join(BUILD, 'runtime', 'scripts');
  fs.rmSync(path.join(BUILD, 'runtime'), { recursive: true, force: true });
  const files = [...RUNTIME_FILES];
  const nativeName = platform === 'win32' ? 'pip-native.exe' : 'pip-native';
  if (fs.existsSync(r('scripts', nativeName))) files.push(nativeName);
  for (const f of files) {
    fs.mkdirSync(path.dirname(path.join(out, f)), { recursive: true });
    fs.copyFileSync(r('scripts', f), path.join(out, f));
  }
  fs.writeFileSync(path.join(BUILD, 'runtime', '.stamp'), 'rust-v2\n');
  console.log('staged runtime helpers:', files.length, 'files');
}

function windowsIcon() {
  const ico = path.join(BUILD, 'pip.ico');
  const setup = r('installer', 'Pip-Bootstrapper.exe');
  if (fs.existsSync(setup)) {
    execFileSync(setup, ['--make-icon', ico], { stdio: 'inherit' });
    if (fs.existsSync(ico)) return ico;
  }
  const electron = require('electron');
  execFileSync(electron, [path.join(__dirname, 'make-icon.cjs'), r('assets', 'mascot', 'expr', 'neutral.svg'), ico], { stdio: 'inherit' });
  if (!fs.existsSync(ico)) throw new Error('icon was not created');
  return ico;
}

function linuxIcon() {
  const candidates = [r('installer', 'mascot', 'neutral.png'), r('assets', 'mascot', 'expr', 'neutral.png')];
  return candidates.find((p) => fs.existsSync(p));
}

const KEEP = new Set(['package.json', 'src', 'assets', 'node_modules']);

async function buildFor(platform) {
  stageRuntime(platform);
  const { packager } = require('@electron/packager');
  const windows = platform === 'win32';
  const opts = {
    dir: ROOT,
    out: process.env.PIP_BUILD_OUT ? path.resolve(process.env.PIP_BUILD_OUT) : r('dist'),
    overwrite: true,
    prune: true,
    name: 'pip',
    executableName: 'pip',
    platform,
    arch: 'x64',
    ignore: (p) => {
      if (!p) return false;
      if (p === '/scripts' || p === '/scripts/pip-native.exe' || p === '/scripts/pip-native') return false;
      return !KEEP.has(p.split('/')[1]);
    },
    asar: { unpack: '**/node_modules/pdfjs-dist/**' },
    extraResource: [path.join(BUILD, 'runtime'), r('browser-extension')],
    appCopyright: 'pip',
  };
  if (windows) {
    opts.icon = windowsIcon();
    const setup = r('installer', 'Pip-Bootstrapper.exe');
    if (fs.existsSync(setup)) opts.extraResource.push(setup);
    opts.win32metadata = {
      ProductName: 'pip',
      FileDescription: 'pip desktop companion',
      CompanyName: 'pip',
      InternalName: 'pip',
      OriginalFilename: 'pip.exe',
    };
  } else {
    const icon = linuxIcon();
    if (icon) opts.icon = icon;
  }
  const [appPath] = await packager(opts);
  if (!windows) {
    const icon = linuxIcon();
    if (icon) fs.copyFileSync(icon, path.join(appPath, 'pip.png'));
  }
  console.log('built:', path.join(appPath, windows ? 'pip.exe' : 'pip'));
  return appPath;
}

async function main() {
  fs.mkdirSync(BUILD, { recursive: true });
  const target = (process.argv[2] || 'win32').toLowerCase();
  const platforms = target === 'both' ? ['win32', 'linux'] : [target];
  for (const platform of platforms) {
    if (platform !== 'win32' && platform !== 'linux') {
      throw new Error(`unknown target "${platform}" (use win32, linux, or both)`);
    }
    await buildFor(platform);
  }
}

main().catch((err) => {
  console.error('build failed:', err.message);
  process.exit(1);
});
