'use strict';

const fs = require('node:fs');
const path = require('node:path');
const os = require('node:os');
const { execFileSync } = require('node:child_process');

const ROOT = path.resolve(__dirname, '..');
const r = (...p) => path.join(ROOT, ...p);
const isWin = process.platform === 'win32';

function run(cmd, args, opts = {}) {
  execFileSync(cmd, args, { stdio: 'inherit', cwd: ROOT, ...opts });
}

function copyDir(src, dst) {
  fs.mkdirSync(dst, { recursive: true });
  for (const entry of fs.readdirSync(src, { withFileTypes: true })) {
    const s = path.join(src, entry.name);
    const d = path.join(dst, entry.name);
    if (entry.isDirectory()) copyDir(s, d);
    else fs.copyFileSync(s, d);
  }
}

function installDir() {
  if (process.env.PIP_INSTALL_DIR) return path.resolve(process.env.PIP_INSTALL_DIR);
  if (isWin) {
    const base = process.env.LOCALAPPDATA || path.join(os.homedir(), 'AppData', 'Local');
    return path.join(base, 'Programs', 'Pip');
  }
  const dataHome = process.env.XDG_DATA_HOME || path.join(os.homedir(), '.local', 'share');
  return path.join(dataHome, 'pip');
}

function stopRunning() {
  try {
    if (isWin) {
      execFileSync('powershell', ['-NoProfile', '-Command',
        'Get-Process pip,Pip,pip-native -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue; Start-Sleep -Milliseconds 400'],
        { stdio: 'ignore' });
    } else {
      try { execFileSync('pkill', ['-f', 'pip-native'], { stdio: 'ignore' }); } catch {}
      try { execFileSync('pkill', ['-x', 'pip'], { stdio: 'ignore' }); } catch {}
    }
  } catch {}
}

function refreshLauncher(dest, exe) {
  try {
    if (isWin) {
      const programs = path.join(process.env.APPDATA || path.join(os.homedir(), 'AppData', 'Roaming'),
        'Microsoft', 'Windows', 'Start Menu', 'Programs');
      fs.mkdirSync(programs, { recursive: true });
      const lnk = path.join(programs, 'pip.lnk');
      const ps = `$s=(New-Object -ComObject WScript.Shell).CreateShortcut('${lnk}'); $s.TargetPath='${exe}'; $s.WorkingDirectory='${dest}'; $s.Save()`;
      execFileSync('powershell', ['-NoProfile', '-Command', ps], { stdio: 'ignore' });
    } else {
      try { fs.chmodSync(exe, 0o755); } catch {}
      const sandbox = path.join(dest, 'chrome-sandbox');
      if (fs.existsSync(sandbox)) { try { fs.chmodSync(sandbox, 0o4755); } catch {} }
      const binDir = path.join(os.homedir(), '.local', 'bin');
      fs.mkdirSync(binDir, { recursive: true });
      const link = path.join(binDir, 'pip');
      try { fs.rmSync(link, { force: true }); } catch {}
      try { fs.symlinkSync(exe, link); } catch {}
      const dataHome = process.env.XDG_DATA_HOME || path.join(os.homedir(), '.local', 'share');
      const appsDir = path.join(dataHome, 'applications');
      fs.mkdirSync(appsDir, { recursive: true });
      const icon = path.join(dest, 'pip.png');
      fs.writeFileSync(path.join(appsDir, 'pip.desktop'),
        `[Desktop Entry]\nName=pip\nComment=Voice-first AI desktop companion\nExec=${exe} %U\nIcon=${icon}\nTerminal=false\nType=Application\nCategories=Utility;AudioVideo;\n`);
    }
  } catch (e) {
    console.warn('(launcher refresh skipped:', e.message + ')');
  }
}

function main() {
  const stageDir = r('dist', isWin ? 'pip-win32-x64' : 'pip-linux-x64');
  const dest = installDir();

  console.log('1/3 Building portable release from source...');
  run('node', [r('scripts', 'build.cjs')]);
  if (!fs.existsSync(stageDir)) {
    throw new Error(`Build output not found at ${stageDir}`);
  }

  console.log('2/3 Stopping any running pip...');
  stopRunning();

  const fresh = !fs.existsSync(dest);
  console.log(`3/3 ${fresh ? 'Installing' : 'Updating'} pip at ${dest} ...`);

  fs.rmSync(dest, { recursive: true, force: true });
  copyDir(stageDir, dest);

  const exe = path.join(dest, isWin ? 'pip.exe' : 'pip');
  refreshLauncher(dest, exe);

  console.log('');
  console.log(`${fresh ? 'Installed' : 'Updated'} pip: ${exe}`);
  console.log('Your settings and data (pip config directory) were left untouched.');
}

try {
  main();
} catch (err) {
  console.error('Update failed:', err.message);
  process.exit(1);
}
