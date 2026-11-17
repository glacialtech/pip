'use strict';
const { app, BrowserWindow, ipcMain } = require('electron');
const path = require('path');
const fs = require('fs');
const os = require('os');
const { spawn, execFile } = require('child_process');

const ROOT = path.resolve(__dirname, '..', '..');
let win = null;

// Version source of truth: the latest GitHub release tag, compared to the version
// in package.json (what a build produces / what's installed). Inlined so it works
// whether the bootstrapper runs from source or as a standalone packaged exe.
const REPO = 'rinfys/pip';
function localVersion() {
  try { return JSON.parse(fs.readFileSync(path.join(ROOT, 'package.json'), 'utf8')).version || null; }
  catch { return null; }
}
function isNewer(latest, current) {
  const p = (v) => String(v || '').replace(/^v/, '').split('.').map((n) => parseInt(n, 10) || 0);
  const a = p(latest), b = p(current);
  for (let i = 0; i < 3; i++) if ((a[i] || 0) !== (b[i] || 0)) return (a[i] || 0) > (b[i] || 0);
  return false;
}
async function latestVersion() {
  const res = await fetch(`https://api.github.com/repos/${REPO}/releases/latest`, {
    headers: { 'User-Agent': 'Pip', Accept: 'application/vnd.github+json' },
    signal: AbortSignal.timeout(6000)
  });
  if (!res.ok) throw new Error(`github ${res.status}`);
  return String((await res.json()).tag_name || '').replace(/^v/, '');
}

function execQuick(cmd, args, timeout = 5000) {
  return new Promise((resolve) => {
    execFile(cmd, args, { cwd: ROOT, timeout, windowsHide: true, shell: process.platform === 'win32' }, (err, stdout, stderr) => {
      if (err) resolve({ ok: false, out: String(stderr || err.message || '').trim() });
      else resolve({ ok: true, out: String(stdout || stderr || '').trim() });
    });
  });
}

function findPackagedExe() {
  const candidates = [
    path.join(ROOT, 'dist', 'pip-win32-x64', 'pip.exe'),
    path.join(ROOT, 'dist', 'Pip-win32-x64', 'Pip.exe')
  ];
  for (const c of candidates) {
    if (fs.existsSync(c)) return c;
  }
  return null;
}

function findNativeBinary() {
  const candidates = [
    path.join(ROOT, 'scripts', 'pip-native.exe')
  ];
  for (const c of candidates) {
    if (fs.existsSync(c)) return path.basename(c);
  }
  return null;
}

async function getStatus() {
  const [nodeRes, pyRes, ollamaRes] = await Promise.all([
    execQuick('node', ['-v']),
    execQuick('python', ['--version']),
    execQuick('ollama', ['--version'])
  ]);
  const hasModules = fs.existsSync(path.join(ROOT, 'node_modules', 'electron'));
  const nativeBin = findNativeBinary();
  const exePath = findPackagedExe();
  const desktopLnk = path.join(os.homedir(), 'Desktop', 'Pip.lnk');
  const hasShortcut = fs.existsSync(desktopLnk);

  // Compare the installed version (package.json) to the latest published release.
  const current = localVersion();
  let latest = null;
  try { latest = await latestVersion(); } catch { latest = null; }
  const checked = typeof latest === 'string' && latest.length > 0;
  const updateAvailable = checked && Boolean(current) && isNewer(latest, current);

  return {
    node: { ok: nodeRes.ok, version: nodeRes.out || 'Not found', modules: hasModules },
    python: { ok: pyRes.ok, version: pyRes.out || 'Not found' },
    ollama: { ok: ollamaRes.ok, version: ollamaRes.out.replace(/^ollama version is\s*/i, 'Ollama ') || 'Not found' },
    rust: { ok: Boolean(nativeBin), binary: nativeBin || 'Not built' },
    build: { ok: Boolean(exePath), exePath: exePath ? path.relative(ROOT, exePath) : '', shortcut: hasShortcut },
    version: { current, latest, checked, updateAvailable, canGit: fs.existsSync(path.join(ROOT, '.git')) }
  };
}

function sendProgress(payload) {
  if (win && !win.isDestroyed()) {
    win.webContents.send('bootstrap:progress', payload);
  }
}

function runStreamingStep(cmd, args, { title, subtitle, startPct, endPct }) {
  return new Promise((resolve, reject) => {
    sendProgress({ percent: startPct, title, subtitle, log: `> ${cmd} ${args.join(' ')}` });
    const child = spawn(cmd, args, {
      cwd: ROOT,
      windowsHide: true,
      shell: process.platform === 'win32'
    });
    let pct = startPct;
    const bump = () => {
      pct = Math.min(endPct - 2, pct + 2);
      sendProgress({ percent: pct });
    };
    child.stdout?.on('data', (d) => {
      bump();
      sendProgress({ log: String(d).trimEnd() });
    });
    child.stderr?.on('data', (d) => {
      bump();
      sendProgress({ log: String(d).trimEnd() });
    });
    child.on('error', (err) => reject(err));
    child.on('close', (code) => {
      if (code === 0) {
        sendProgress({ percent: endPct });
        resolve();
      } else {
        reject(new Error(`${cmd} ${args.join(' ')} exited with code ${code}`));
      }
    });
  });
}

async function createWindowsShortcuts(targetExe) {
  if (process.platform !== 'win32' || !targetExe || !fs.existsSync(targetExe)) return;
  const desktopLnk = path.join(os.homedir(), 'Desktop', 'pip.lnk');
  const startMenuDir = path.join(process.env.APPDATA || '', 'Microsoft', 'Windows', 'Start Menu', 'Programs');
  const startMenuLnk = path.join(startMenuDir, 'pip.lnk');
  const oldShortcuts = [
    path.join(os.homedir(), 'Desktop', 'Pip.lnk'),
    path.join(os.homedir(), 'Desktop', 'Glacial.lnk'),
    path.join(startMenuDir, 'Pip.lnk'),
    path.join(startMenuDir, 'Glacial.lnk')
  ];
  for (const f of oldShortcuts) {
    try { if (fs.existsSync(f)) fs.unlinkSync(f); } catch {}
  }

  const workDir = path.dirname(targetExe);
  const psScript = `
$ws = New-Object -ComObject WScript.Shell
foreach ($lnk in @(${JSON.stringify(desktopLnk)}, ${JSON.stringify(startMenuLnk)})) {
  $s = $ws.CreateShortcut($lnk)
  $s.TargetPath = ${JSON.stringify(targetExe)}
  $s.WorkingDirectory = ${JSON.stringify(workDir)}
  $s.Description = "pip — Desktop AI Companion"
  $s.IconLocation = ${JSON.stringify(targetExe)} + ",0"
  $s.Save()
}
`;
  await execQuick('powershell', ['-NoProfile', '-NonInteractive', '-Command', psScript], 8000);
}

async function stopRunningInstances() {
  if (process.platform !== 'win32') return;
  await execQuick('powershell', [
    '-NoProfile',
    '-NonInteractive',
    '-Command',
    'Get-Process Pip,electron -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue'
  ], 5000);
}

async function runInstallOrRepair(isRepair = false) {
  sendProgress({
    percent: 8,
    title: isRepair ? 'Stopping running pip instances…' : 'Preparing environment…',
    subtitle: 'Checking dependencies and workspace files.',
    log: isRepair ? 'Repair started.' : 'Installation started.'
  });
  await stopRunningInstances();

  // Pull the newest source before building so "Update & Build" installs the latest
  // release. Non-fatal: if the tree has local changes or there's no network, we log
  // it and build whatever source is on disk.
  if (fs.existsSync(path.join(ROOT, '.git'))) {
    sendProgress({ percent: 11, title: 'Fetching the latest source…', subtitle: 'git pull --ff-only', log: '> git pull --ff-only' });
    const pull = await execQuick('git', ['pull', '--ff-only'], 60000);
    sendProgress({ log: pull.out || (pull.ok ? 'Already up to date.' : 'Skipped git pull (local changes or offline) — building current source.') });
  }

  const needNpm = isRepair || !fs.existsSync(path.join(ROOT, 'node_modules', 'electron'));
  if (needNpm) {
    await runStreamingStep('npm', ['install'], {
      title: 'Installing npm dependencies…',
      subtitle: 'Ensuring Electron and SQLite packages are up to date.',
      startPct: 14,
      endPct: 45
    });
  } else {
    sendProgress({ percent: 40, log: 'node_modules already present — skipping npm install.' });
  }

  // Ensure pip-native.exe is available alongside pip-native.exe
  const srcNative = path.join(ROOT, 'scripts', 'pip-native.exe');
  const dstNative = path.join(ROOT, 'scripts', 'pip-native.exe');
  try {
    if (fs.existsSync(srcNative) && !fs.existsSync(dstNative)) {
      fs.copyFileSync(srcNative, dstNative);
    } else if (fs.existsSync(dstNative) && !fs.existsSync(srcNative)) {
      fs.copyFileSync(dstNative, srcNative);
    }
  } catch {}

  await runStreamingStep('npm', ['run', 'build'], {
    title: 'Packaging pip desktop app…',
    subtitle: 'Bundling pip.exe, native Win32 bridge, and local voice helpers.',
    startPct: 48,
    endPct: 90
  });

  const exePath = findPackagedExe();
  if (exePath) {
    sendProgress({
      percent: 94,
      title: 'Creating Desktop & Start Menu shortcuts…',
      subtitle: exePath,
      log: `Creating shortcuts for ${exePath}`
    });
    await createWindowsShortcuts(exePath);
  }

  const status = await getStatus();
  return {
    ok: true,
    title: isRepair ? 'pip repaired and rebuilt' : 'pip installed and ready',
    subtitle: 'Click Open pip to launch your desktop companion.',
    status
  };
}

async function runUninstall({ removeData = false } = {}) {
  sendProgress({
    percent: 15,
    title: 'Stopping running pip processes…',
    subtitle: 'Closing active companion windows.',
    log: 'Stopping running pip processes…'
  });
  await stopRunningInstances();

  const desktopLnk = path.join(os.homedir(), 'Desktop', 'pip.lnk');
  const oldDesktopLnk = path.join(os.homedir(), 'Desktop', 'Pip.lnk');
  const startMenuDir = path.join(process.env.APPDATA || '', 'Microsoft', 'Windows', 'Start Menu', 'Programs');
  const startMenuLnk = path.join(startMenuDir, 'pip.lnk');
  const oldStartLnk = path.join(startMenuDir, 'Pip.lnk');

  sendProgress({ percent: 45, title: 'Removing shortcuts and packaged build…', log: 'Removing Desktop and Start Menu shortcuts…' });
  for (const f of [desktopLnk, oldDesktopLnk, startMenuLnk, oldStartLnk, path.join(os.homedir(), 'Desktop', 'Glacial.lnk'), path.join(startMenuDir, 'Glacial.lnk')]) {
    try { if (fs.existsSync(f)) fs.unlinkSync(f); } catch {}
  }

  for (const distSub of ['pip-win32-x64', 'Pip-win32-x64', 'Glacial-win32-x64']) {
    const p = path.join(ROOT, 'dist', distSub);
    try { if (fs.existsSync(p)) fs.rmSync(p, { recursive: true, force: true }); } catch {}
  }

  if (removeData && process.env.APPDATA) {
    sendProgress({ percent: 75, title: 'Removing saved settings & memories…', log: 'Removing %APPDATA%\\pip…' });
    for (const dirName of ['pip', 'glacial']) {
      const dataDir = path.join(process.env.APPDATA, dirName);
      try { if (fs.existsSync(dataDir)) fs.rmSync(dataDir, { recursive: true, force: true }); } catch {}
    }
  }

  const status = await getStatus();
  return {
    ok: true,
    title: 'pip uninstalled',
    subtitle: removeData ? 'Packaged build, shortcuts, and app data were removed.' : 'Packaged build and shortcuts removed (your settings were kept).',
    status
  };
}

function createWindow() {
  win = new BrowserWindow({
    width: 680,
    height: 620,
    center: true,
    show: true,
    frame: false,
    transparent: true,
    resizable: false,
    maximizable: false,
    fullscreenable: false,
    backgroundColor: '#00000000',
    title: 'pip bootstrapper',
    icon: fs.existsSync(path.join(ROOT, 'build', 'pip.ico'))
      ? path.join(ROOT, 'build', 'pip.ico')
      : fs.existsSync(path.join(ROOT, 'build', 'pip.ico'))
        ? path.join(ROOT, 'build', 'pip.ico')
        : undefined,
    webPreferences: {
      preload: path.join(__dirname, 'preload.js'),
      contextIsolation: true,
      nodeIntegration: false,
      sandbox: false
    }
  });
  win.setMenuBarVisibility(false);
  win.loadFile(path.join(__dirname, 'index.html'));
  return win;
}

function registerBootstrapperIpc() {
  ipcMain.handle('bootstrap:status', () => getStatus());
  ipcMain.handle('bootstrap:run', async (_e, action, opts) => {
    try {
      if (action === 'install') return await runInstallOrRepair(false);
      if (action === 'repair') return await runBootstrapRepair();
      if (action === 'uninstall') return await runUninstall(opts);
      return { ok: false, error: `Unknown action: ${action}` };
    } catch (err) {
      return { ok: false, error: err.message || String(err) };
    }
  });
  ipcMain.handle('bootstrap:launch', async () => {
    const exe = findPackagedExe();
    if (exe) {
      const child = spawn(exe, [], { cwd: path.dirname(exe), detached: true, stdio: 'ignore', windowsHide: false });
      child.unref();
    } else {
      const electronBin = process.execPath;
      const child = spawn(electronBin, [ROOT], { cwd: ROOT, detached: true, stdio: 'ignore', windowsHide: false });
      child.unref();
    }
    setTimeout(() => app.quit(), 250);
    return { ok: true };
  });
  ipcMain.on('bootstrap:minimize', () => win?.minimize());
  ipcMain.on('bootstrap:close', () => app.quit());
}

async function runBootstrapRepair() {
  return runInstallOrRepair(true);
}

if (!global.__PIP_MAIN_LOADED) {
  try { app.setName('pip-bootstrapper'); } catch {}
  try { app.setPath('userData', path.join(app.getPath('appData'), 'pip-bootstrapper')); } catch {}
  app.whenReady().then(() => {
    registerBootstrapperIpc();
    const w = createWindow();
    const bringToFront = () => {
      if (!w || w.isDestroyed()) return;
      w.show();
      w.setAlwaysOnTop(true);
      w.focus();
      setTimeout(() => {
        if (!w.isDestroyed()) w.setAlwaysOnTop(false);
      }, 350);
    };
    w.once('ready-to-show', bringToFront);
    w.webContents.once('did-finish-load', bringToFront);
  });
  app.on('window-all-closed', () => app.quit());
}

module.exports = { createWindow, registerBootstrapperIpc };
