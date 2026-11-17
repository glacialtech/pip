'use strict';
const os = require('os');
const { exec } = require('child_process');

let cached = null, gpu = 'unknown', gpuQueried = false;
const gb = (b) => Math.round((b / 1073741824) * 10) / 10;

function queryGpu() {
  if (gpuQueried) return; gpuQueried = true;
  if (process.platform === 'win32') {
    try {
      const nativeBridge = require('./native-bridge');
      if (nativeBridge.isAvailable()) {
        nativeBridge.request('sysinfo', {}, 1500).then((res) => {
          if (res && res.gpu) {
            gpu = String(res.gpu).trim() || 'unknown';
            if (cached) cached.gpu = gpu;
          }
        }).catch(() => {});
        return;
      }
    } catch {}
  }
  const cmd = process.platform === 'win32' ? 'powershell -NoProfile -Command "(Get-CimInstance Win32_VideoController).Name"'
    : process.platform === 'darwin' ? 'system_profiler SPDisplaysDataType 2>/dev/null' : 'lspci 2>/dev/null | grep -i vga';
  exec(cmd, { timeout: 8000, windowsHide: true }, (err, stdout) => {
    if (err) return;
    const out = String(stdout || '').trim();
    if (process.platform === 'win32') gpu = out.split(/\r?\n/).map((s) => s.trim()).filter(Boolean).join(', ') || 'unknown';
    else if (process.platform === 'darwin') gpu = (out.match(/Chipset Model:\s*(.+)/) || [])[1]?.trim() || 'unknown';
    else gpu = out ? out.replace(/.*VGA compatible controller:\s*/i, '') : 'unknown';
    if (cached) cached.gpu = gpu;
  });
}

function collect() {
  queryGpu();
  if (cached) return cached;
  const cpus = os.cpus() || [];
  cached = {
    platform: process.platform,
    osRelease: os.release(),
    arch: process.arch,
    hostname: os.hostname(),
    user: (() => { try { return os.userInfo().username; } catch { return 'user'; } })(),
    cpu: (cpus[0] && cpus[0].model ? cpus[0].model.trim() : 'unknown'),
    cores: cpus.length,
    ramGB: gb(os.totalmem()),
    gpu,
    electron: process.versions.electron,
    node: process.versions.node
  };
  return cached;
}

function osName(p) { return p === 'win32' ? 'Windows' : p === 'darwin' ? 'macOS' : p; }

function promptBlock(cfg) {
  const s = collect();
  const prov = (cfg && cfg.api && cfg.api.provider) || 'local';
  const model = (cfg && cfg.api && cfg.api[prov] && cfg.api[prov].model) || '';
  const provLabel = prov === 'local'
    ? `a local model (${model || 'llama3.2'}) running through Ollama on this machine — no cloud and no API key`
    : prov === 'anthropic' ? `Claude (${model}) via the Anthropic API`
    : `${model} via the ${(require('./providers').byId(prov) || { name: 'an OpenAI-compatible' }).name} API`;
  return '\n\nAbout you and this computer (these are true — use them, never ask the user for them):\n' +
    `- You are Pip, a desktop app running on the user's own PC. You are ${provLabel}.\n` +
    "- You can act on this PC yourself with your tools: run commands, read files, list folders" +
    (cfg && cfg.computerAccess && cfg.computerAccess.enabled ? '' : ' (currently turned off in Settings)') + ".\n" +
    `- OS: ${osName(s.platform)} ${s.osRelease} (${s.arch}). Host: ${s.hostname}. User: ${s.user}. Home folder: ${os.homedir()}.\n` +
    `- CPU: ${s.cpu} — ${s.cores} logical cores. RAM: ${s.ramGB} GB. GPU: ${s.gpu}.\n` +
    'When asked about the machine, your model, or your setup, answer straight from these facts.';
}

module.exports = { collect, promptBlock, osName };
