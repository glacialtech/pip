'use strict';
const { app, dialog } = require('electron');
const { spawn } = require('child_process');
const path = require('path');
const fs = require('fs');

const REPO = 'rinfys/pip';
const RAW = `https://raw.githubusercontent.com/${REPO}/main`;

function parseVersion(value) {
  return String(value || '').replace(/^v/, '').split('.').map((n) => parseInt(n, 10) || 0);
}

function isNewer(latest, current) {
  const a = parseVersion(latest);
  const b = parseVersion(current);
  for (let i = 0; i < 3; i += 1) {
    if ((a[i] || 0) !== (b[i] || 0)) return (a[i] || 0) > (b[i] || 0);
  }
  return false;
}

async function latestVersion() {
  const res = await fetch(`https://api.github.com/repos/${REPO}/releases/latest`, {
    headers: { 'User-Agent': 'Pip', Accept: 'application/vnd.github+json' },
    signal: AbortSignal.timeout(6000),
  });
  if (!res.ok) throw new Error(`github ${res.status}`);
  const data = await res.json();
  return String(data.tag_name || '').replace(/^v/, '');
}

function runBootstrapper() {
  if (process.platform === 'win32') {
    const bundled = process.resourcesPath ? path.join(process.resourcesPath, 'Pip-Bootstrapper.exe') : null;
    if (bundled && fs.existsSync(bundled)) {
      spawn(bundled, ['--update'], { detached: true, stdio: 'ignore' }).unref();
    } else {
      spawn('powershell.exe', ['-NoProfile', '-ExecutionPolicy', 'Bypass', '-Command', `irm ${RAW}/install.ps1 | iex`], { detached: true, stdio: 'ignore' }).unref();
    }
    return;
  }
  if (process.platform === 'linux') {
    const line = `curl -fsSL ${RAW}/install.sh | bash`;
    const held = `${line}; echo; read -n 1 -s -r -p 'Done. Press any key to close.'`;
    const terminals = [
      ['gnome-terminal', ['--', 'bash', '-lc', held]],
      ['konsole', ['-e', `bash -lc "${held}"`]],
      ['x-terminal-emulator', ['-e', `bash -lc "${held}"`]],
      ['xterm', ['-e', `bash -lc "${held}"`]],
    ];
    for (const [term, termArgs] of terminals) {
      try {
        spawn(term, termArgs, { detached: true, stdio: 'ignore' }).unref();
        return;
      } catch {}
    }
    spawn('bash', ['-lc', line], { detached: true, stdio: 'ignore' }).unref();
  }
}

async function maybePrompt() {
  let latest;
  try {
    latest = await latestVersion();
  } catch {
    return;
  }
  const current = app.getVersion();
  if (!latest || !isNewer(latest, current)) return;
  const { response } = await dialog.showMessageBox({
    type: 'info',
    buttons: ['Update now', 'Later'],
    defaultId: 0,
    cancelId: 1,
    title: 'Pip update available',
    message: `Pip ${latest} is available.`,
    detail: `You're running ${current}. Updating downloads and installs the latest build.`,
  });
  if (response !== 0) return;
  runBootstrapper();
  setTimeout(() => app.quit(), 1500);
}

module.exports = { maybePrompt, latestVersion, isNewer, runBootstrapper };
