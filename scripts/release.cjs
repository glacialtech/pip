'use strict';
const fs = require('node:fs');
const path = require('node:path');
const { execFileSync } = require('node:child_process');

const ROOT = path.resolve(__dirname, '..');
const DIST = path.join(ROOT, 'dist');
const host = process.platform;

function readRepo() {
  try {
    const url = execFileSync('git', ['remote', 'get-url', 'origin'], { cwd: ROOT }).toString().trim();
    const m = url.match(/github\.com[:/]([^/]+\/[^/]+?)(?:\.git)?$/);
    if (m) return m[1];
  } catch {}
  return 'rinfys/pip';
}

function run(cmd, args, opts = {}) {
  execFileSync(cmd, args, { stdio: 'inherit', cwd: ROOT, ...opts });
}

function has(cmd) {
  try {
    execFileSync(host === 'win32' ? 'where' : 'which', [cmd], { stdio: 'ignore' });
    return true;
  } catch {
    return false;
  }
}

function nextVersion(current, kind) {
  if (/^\d+\.\d+\.\d+$/.test(kind)) return kind;
  const [major, minor, patch] = current.split('.').map(Number);
  if (kind === 'major') return `${major + 1}.0.0`;
  if (kind === 'minor') return `${major}.${minor + 1}.0`;
  return `${major}.${minor}.${patch + 1}`;
}

function zipDir(srcDir, outZip) {
  fs.rmSync(outZip, { force: true });
  if (host === 'win32') {
    const ps = `$ErrorActionPreference='Stop'; Add-Type -AssemblyName System.IO.Compression.FileSystem; [System.IO.Compression.ZipFile]::CreateFromDirectory('${srcDir.replace(/'/g, "''")}', '${outZip.replace(/'/g, "''")}')`;
    run('powershell', ['-NoProfile', '-Command', ps]);
  } else {
    run('zip', ['-r', '-q', outZip, '.'], { cwd: srcDir });
  }
}

function tarDir(parent, dirName, outTar) {
  fs.rmSync(outTar, { force: true });
  run('tar', ['-czf', path.basename(outTar), dirName], { cwd: parent });
}

function bumpAllVersions(version) {
  fs.writeFileSync(path.join(ROOT, 'VERSION'), version + '\n');

  const pkgPath = path.join(ROOT, 'package.json');
  if (fs.existsSync(pkgPath)) {
    const pkg = JSON.parse(fs.readFileSync(pkgPath, 'utf8'));
    pkg.version = version;
    fs.writeFileSync(pkgPath, JSON.stringify(pkg, null, 2) + '\n');
  }

  const tauriConfPath = path.join(ROOT, 'src-tauri', 'tauri.conf.json');
  if (fs.existsSync(tauriConfPath)) {
    const tauriConf = JSON.parse(fs.readFileSync(tauriConfPath, 'utf8'));
    tauriConf.version = version;
    fs.writeFileSync(tauriConfPath, JSON.stringify(tauriConf, null, 2) + '\n');
  }

  const cargoPath = path.join(ROOT, 'src-tauri', 'Cargo.toml');
  if (fs.existsSync(cargoPath)) {
    const cargo = fs.readFileSync(cargoPath, 'utf8').replace(
      /(\[package\][\s\S]*?^version\s*=\s*")[^"]+(")/m,
      `$1${version}$2`
    );
    fs.writeFileSync(cargoPath, cargo);
  }
}

function main() {
  const kind = process.argv[2] || 'patch';
  const repo = readRepo();
  const current = fs.readFileSync(path.join(ROOT, 'VERSION'), 'utf8').trim();
  const version = nextVersion(current, kind);
  const tag = `v${version}`;

  console.log(`Pip Rust release: ${current} -> ${version}  (repo ${repo})`);
  bumpAllVersions(version);

  console.log('\nBuilding Rust release package...');
  run(process.execPath, [path.join('scripts', 'build.cjs')]);

  // Windows bootstrapper (the installer app shipped as a release asset).
  let bootstrapperExe = null;
  if (host === 'win32') {
    console.log('\nBuilding Windows bootstrapper...');
    run('cargo', ['build', '--release', '--manifest-path', path.join('rust', 'bootstrapper', 'Cargo.toml')]);
    const built = path.join(ROOT, 'rust', 'bootstrapper', 'target', 'release', 'bootstrapper.exe');
    if (fs.existsSync(built)) {
      bootstrapperExe = path.join(DIST, 'bootstrapper.exe');
      fs.copyFileSync(built, bootstrapperExe);
    }
  }

  const winDir = path.join(DIST, 'pip-win32-x64');
  const linuxDir = path.join(DIST, 'pip-linux-x64');
  const winZip = path.join(DIST, 'Pip-windows-x64.zip');
  const linuxTar = path.join(DIST, 'Pip-linux-x64.tar.gz');

  console.log('\nArchiving...');
  if (fs.existsSync(winDir)) zipDir(winDir, winZip);
  if (fs.existsSync(linuxDir)) tarDir(DIST, 'pip-linux-x64', linuxTar);

  const assets = [winZip, linuxTar, bootstrapperExe, path.join(ROOT, 'install.sh')].filter((p) => p && fs.existsSync(p));

  const notes = [
    `**pip ${version} — say it, pip does it.**`,
    '',
    'A voice-first AI desktop companion for Windows and Linux, built in Rust + Tauri 2.',
    '',
    '### Install',
    '',
    '**Windows:** download `bootstrapper.exe` below and run it (installs per-user, adds a Start Menu shortcut, launches pip).',
    '',
    `**Linux:** \`curl -fsSL https://raw.githubusercontent.com/${repo}/main/install.sh | bash\``,
    '',
    'Or grab the archive for your OS from the assets and run `pip`.',
    '',
    'Made by **glacial softworks** · https://discord.gg/glacial',
  ].join('\n');

  if (fs.existsSync(path.join(ROOT, '.git')) && has('git')) {
    try {
      run('git', ['add', 'VERSION', 'package.json', 'src-tauri/Cargo.toml', 'src-tauri/tauri.conf.json']);
      run('git', ['commit', '-m', `Release ${tag}`]);
      run('git', ['tag', tag]);
      run('git', ['push']);
      run('git', ['push', 'origin', tag]);
    } catch {
      console.log('git commit/tag/push step skipped (resolve manually if needed).');
    }
  }

  if (has('gh')) {
    run('gh', ['release', 'create', tag, ...assets, '--repo', repo, '--latest', '--title', `pip ${tag}`, '--notes', notes]);
    console.log(`\nPublished ${tag}.`);
  } else {
    console.log('\ngh CLI not found. Archives are built in dist/. Create the release manually:');
    console.log(`  gh release create ${tag} ${assets.map((p) => path.relative(ROOT, p)).join(' ')} --repo ${repo} --latest --title "Pip ${tag}"`);
  }
}

main();
