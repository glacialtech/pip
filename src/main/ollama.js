'use strict';
const { spawn, spawnSync } = require('node:child_process');
const fs = require('node:fs');
const path = require('node:path');

function isOllamaBinaryInstalled() {
  try {
    if (process.platform === 'win32') {
      const candidates = [
        process.env.LOCALAPPDATA && path.join(process.env.LOCALAPPDATA, 'Programs', 'Ollama', 'ollama.exe'),
        process.env.ProgramFiles && path.join(process.env.ProgramFiles, 'Ollama', 'ollama.exe')
      ].filter(Boolean);
      for (const c of candidates) {
        if (fs.existsSync(c)) return true;
      }
      const pathEntries = String(process.env.PATH || '').split(';').filter(Boolean);
      for (const dir of pathEntries) {
        if (fs.existsSync(path.join(dir, 'ollama.exe')) || fs.existsSync(path.join(dir, 'ollama.cmd'))) {
          return true;
        }
      }
      return false;
    }
    const unixCandidates = ['/usr/local/bin/ollama', '/usr/bin/ollama', '/opt/homebrew/bin/ollama'];
    for (const c of unixCandidates) {
      if (fs.existsSync(c)) return true;
    }
    const pathEntries = String(process.env.PATH || '').split(':').filter(Boolean);
    for (const dir of pathEntries) {
      if (fs.existsSync(path.join(dir, 'ollama'))) return true;
    }
    return false;
  } catch {
    return false;
  }
}

function isOllamaAvailable(cfg) {
  if (cfg && cfg.ollamaIncluded === false) return false;
  return isOllamaBinaryInstalled();
}

function createOllamaManager(getCfg) {
  let startedOllama = null;
  let lastProvider = null;

  function ollamaBase() {
    const b = (getCfg()?.api?.local?.baseUrl) || 'http://localhost:11434/v1';
    return b.replace(/\/v1\/?$/, '').replace(/\/+$/, '') || 'http://localhost:11434';
  }

  async function ensureOllama() {
    const cfg = getCfg();
    if (!isOllamaAvailable(cfg) || !cfg?.manageOllama || cfg.api?.provider !== 'local') return;
    const base = ollamaBase();
    try { const r = await fetch(base + '/api/tags', { signal: AbortSignal.timeout(1500) }); if (r.ok) return; } catch {}
    try {
      const opts = { stdio: 'ignore', windowsHide: true };
      if (process.platform === 'win32') opts.creationFlags = 0x08000000;
      else opts.detached = true;
      startedOllama = spawn('ollama', ['serve'], opts);
      startedOllama.unref();
      console.log('[pip] started Ollama (it stops when pip quits)');
    } catch (err) { console.error('[pip] could not start Ollama (is it installed / on PATH?):', err.message); }
  }

  async function ensureOllamaReady() {
    const cfg = getCfg();
    if (!isOllamaAvailable(cfg)) {
      throw new Error('Ollama is not installed. Re-run the pip bootstrapper and choose "pip + Ollama included" to use local models.');
    }
    const base = ollamaBase();
    const up = async () => { try { return (await fetch(base + '/api/tags', { signal: AbortSignal.timeout(1200) })).ok; } catch { return false; } };
    if (await up()) return;
    if (!cfg?.manageOllama) {
      throw new Error('Ollama is not running. Start Ollama manually or enable "Run Ollama only while pip is open" in Settings.');
    }
    if (!startedOllama) {
      try {
        const opts = { stdio: 'ignore', windowsHide: true };
        if (process.platform === 'win32') opts.creationFlags = 0x08000000; else opts.detached = true;
        startedOllama = spawn('ollama', ['serve'], opts); startedOllama.unref();
      } catch (err) { throw new Error('Local eyes need Ollama, and it could not start: ' + err.message); }
    }
    for (let i = 0; i < 40; i++) { if (await up()) return; await new Promise((r) => setTimeout(r, 500)); }
    throw new Error("Ollama didn't start in time. Is it installed?");
  }

  async function unloadLocalModels() {
    const cfg = getCfg();
    if (!cfg?.manageOllama) return;
    const base = ollamaBase();
    let running = [];
    try {
      const r = await fetch(base + '/api/ps', { signal: AbortSignal.timeout(1500) });
      if (!r.ok) return;
      running = ((await r.json()).models || []).map((m) => m.name);
    } catch { return; }
    const bare = (n) => String(n).replace(/:latest$/, '');
    const want = new Set([cfg.api?.local?.model, cfg.api?.local?.visionModel].filter(Boolean).map(bare));
    const toUnload = running.filter((n) => want.has(bare(n)));
    await Promise.all(toUnload.map((m) =>
      fetch(base + '/api/generate', {
        method: 'POST', headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ model: m, keep_alive: 0 }), signal: AbortSignal.timeout(2500)
      }).catch(() => {})
    ));
  }

  function stopStartedOllama() {
    if (!startedOllama || startedOllama.killed) return;
    try {
      if (process.platform === 'win32') spawnSync('taskkill', ['/pid', String(startedOllama.pid), '/t', '/f'], { windowsHide: true });
      else startedOllama.kill('SIGTERM');
    } catch (err) { console.error('[pip] could not stop Ollama:', err.message); }
    startedOllama = null;
  }

  function syncOllama() {
    const cfg = getCfg();
    const provider = cfg?.api?.provider || 'local';
    if (provider === lastProvider && cfg?.manageOllama && isOllamaAvailable(cfg)) return;
    const wasLocal = lastProvider === 'local';
    lastProvider = provider;
    if (provider === 'local' && cfg?.manageOllama && isOllamaAvailable(cfg)) ensureOllama();
    else if (wasLocal || !cfg?.manageOllama || !isOllamaAvailable(cfg)) unloadLocalModels().catch(() => {}).finally(stopStartedOllama);
  }

  return { ensureOllama, ensureOllamaReady, unloadLocalModels, stopStartedOllama, syncOllama };
}

module.exports = { createOllamaManager, isOllamaBinaryInstalled, isOllamaAvailable };
