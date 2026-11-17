'use strict';
const fs = require('fs');
const path = require('path');
const { execFileSync } = require('child_process');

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
    // .NET ZipFile is more reliable than Compress-Archive on freshly-built trees
    // (Compress-Archive's wildcard enumeration races AV scans and throws DirectoryNotFound).
    // CreateFromDirectory writes entries relative to srcDir, so files land at the archive root.
    const ps = `$ErrorActionPreference='Stop'; Add-Type -AssemblyName System.IO.Compression.FileSystem; [System.IO.Compression.ZipFile]::CreateFromDirectory('${srcDir.replace(/'/g, "''")}', '${outZip.replace(/'/g, "''")}')`;
    run('powershell', ['-NoProfile', '-Command', ps]);
  } else {
    run('zip', ['-r', '-q', outZip, '.'], { cwd: srcDir });
  }
}

function tarDir(parent, dirName, outTar) {
  fs.rmSync(outTar, { force: true });
  // Run from `parent` with a relative output name so a Windows drive letter (C:\...tar.gz)
  // is never parsed by GNU tar as an scp-style "host:path".
  run('tar', ['-czf', path.basename(outTar), dirName], { cwd: parent });
}

function main() {
  const kind = process.argv[2] || 'patch';
  const repo = readRepo();
  const pkgPath = path.join(ROOT, 'package.json');
  const pkg = JSON.parse(fs.readFileSync(pkgPath, 'utf8'));
  const version = nextVersion(pkg.version, kind);
  const tag = `v${version}`;

  console.log(`Pip release: ${pkg.version} -> ${version}  (repo ${repo})`);

  pkg.version = version;
  fs.writeFileSync(pkgPath, JSON.stringify(pkg, null, 2) + '\n');
  fs.writeFileSync(path.join(ROOT, 'VERSION'), version + '\n');

  console.log('\nBuilding Windows + Linux packages...');
  run('node', [path.join('scripts', 'build.cjs'), 'both']);

  // electron-packager names the output <productName>-<platform>-<arch>; build.cjs uses name "pip".
  const winDir = path.join(DIST, 'pip-win32-x64');
  const linuxDir = path.join(DIST, 'pip-linux-x64');
  const winZip = path.join(DIST, 'Pip-windows-x64.zip');
  const linuxTar = path.join(DIST, 'Pip-linux-x64.tar.gz');

  console.log('\nArchiving...');
  if (fs.existsSync(winDir)) zipDir(winDir, winZip);
  else console.log(`  (no ${path.relative(ROOT, winDir)} — Windows asset skipped)`);
  if (fs.existsSync(linuxDir)) tarDir(DIST, 'pip-linux-x64', linuxTar);
  else console.log(`  (no ${path.relative(ROOT, linuxDir)} — Linux asset skipped)`);

  const assets = [winZip, linuxTar, path.join(ROOT, 'install.sh'), path.join(ROOT, 'install.ps1')].filter((p) => fs.existsSync(p));

  const isGit = fs.existsSync(path.join(ROOT, '.git'));
  if (isGit && has('git')) {
    try {
      run('git', ['add', 'package.json', 'VERSION']);
      run('git', ['commit', '-m', `Release ${tag}`]);
      run('git', ['tag', tag]);
      run('git', ['push']);
      run('git', ['push', 'origin', tag]);
    } catch {
      console.log('git commit/tag/push step skipped (resolve manually if needed).');
    }
  }

  if (has('gh')) {
    run('gh', ['release', 'create', tag, ...assets, '--repo', repo, '--latest', '--title', `Pip ${tag}`, '--notes', `Pip ${version}`]);
    console.log(`\nPublished ${tag}. Every bootstrapper reads releases/latest, so they now serve ${version}.`);
  } else {
    console.log('\ngh CLI not found. Archives are built in dist/. Create the release manually:');
    console.log(`  gh release create ${tag} ${assets.map((p) => path.relative(ROOT, p)).join(' ')} --repo ${repo} --latest --title "Pip ${tag}"`);
  }
}

main();
