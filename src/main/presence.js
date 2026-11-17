'use strict';
const { streamChat } = require('./llm');
let selectProviderForTask = null, configuredProviders = null, markProviderError = null, clearProviderError = null;
try { ({ selectProviderForTask, configuredProviders, markProviderError, clearProviderError } = require('./providers')); } catch {}
const sysinfo = require('./sysinfo');
const { CAPABILITIES_PROMPT } = require('./tool-defs');
const M = require('../renderer/shared/mascot');

class FullscreenGuard {
  constructor({ config, win, isIslandOpen = () => false } = {}) {
    this.config = config;
    this.win = win || {};
    this.isIslandOpen = isIslandOpen;
    this.active = false;
    this.process = '';
  }

  enabled() {
    return this.config?.raw?.()?.overlay?.fullscreenGuard !== false;
  }

  update(active, processName = '') {
    const want = Boolean(active) && this.enabled();
    if (want === this.active) return false;
    this.active = want;
    this.process = want ? String(processName || '') : '';
    this.apply();
    return true;
  }

  sync() {
    if (!this.enabled() && this.active) {
      this.active = false;
      this.process = '';
      this.apply();
      return;
    }
    if (this.active) this.apply();
  }

  apply() {
    const cfg = this.config?.raw?.() || {};
    const notch = this.win.notch && !this.win.notch.isDestroyed?.() ? this.win.notch : null;
    const comp = this.win.companion && !this.win.companion.isDestroyed?.() ? this.win.companion : null;
    if (this.active) {
      if (notch && notch.isVisible?.()) notch.hide();
      if (comp && comp.isVisible?.()) comp.hide();
    } else {
      if (comp && cfg.companion?.enabled !== false && !comp.isVisible?.()) comp.showInactive();
      if (notch && cfg.overlay?.enabled !== false && !this.isIslandOpen() && !notch.isVisible?.()) {
        notch.showInactive();
        notch.moveTop?.();
      }
    }
  }
}

function parseQuickJobs(text) {
  const jobs = [];
  const clean = String(text || '').replace(/```pip-job\s*([\s\S]*?)```/g, (_m, body) => {
    try {
      const parsed = JSON.parse(body.trim());
      for (const it of (Array.isArray(parsed) ? parsed : [parsed])) {
        if (it?.task) jobs.push({ task: String(it.task), name: it.name ? String(it.name) : undefined, role: String(it.role || it.color || '').toLowerCase() });
      }
    } catch {}
    return '';
  });
  return { clean, jobs };
}

function stripBlocks(text) {
  return String(text || '').replace(/```pip-[a-z]+\s*[\s\S]*?```/g, '').replace(/\n{3,}/g, '\n\n').trim();
}

function registerPresence({ config, db, memory, runner, win, sendTo, broadcast, ensureOllamaReady, onPrepareQuick, onCompanionDocked }) {
  const { app, ipcMain, shell } = require('electron');
  let quickAbort = null;

  function toast(payload) {
    const text = String(payload?.text || payload || '').trim().slice(0, 180);
    if (!text) return;
    sendTo('notch', 'notch:toast', { kind: payload?.kind || 'info', text });
  }

  function focusNotchWindow(w) {
    w.setIgnoreMouseEvents(false);
    try { app?.focus?.({ steal: true }); } catch {}
    w.moveTop?.();
    w.focus?.();
    w.webContents?.focus?.();
  }

  function openQuickPrompt() {
    const w = win.notch;
    if (!w || w.isDestroyed()) return false;
    onPrepareQuick?.();
    if (!w.isVisible()) w.showInactive();
    focusNotchWindow(w);
    sendTo('notch', 'notch:quick-open', {});
    return true;
  }

  ipcMain.handle('notch:focus', (_e, on) => {
    const w = win.notch;
    if (!w || w.isDestroyed()) return false;
    if (on) {
      focusNotchWindow(w);
    } else if (w.isFocused?.()) {
      try { w.blur(); } catch {}
    }
    return true;
  });

  ipcMain.handle('notch:openUrl', async (_e, raw) => {
    let parsed;
    try { parsed = new URL(String(raw || '').trim()); } catch { throw new Error('Invalid URL.'); }
    if (parsed.protocol !== 'http:' && parsed.protocol !== 'https:') throw new Error('Only http/https links can be opened.');
    await shell.openExternal(parsed.toString());
    return true;
  });

  ipcMain.handle('companion:docked', (e, docked) => {
    sendTo('notch', 'notch:docked', { docked: Boolean(docked) });
    onCompanionDocked?.(e, docked);
    return true;
  });

  ipcMain.handle('notch:cancelQuick', () => {
    quickAbort?.abort();
    quickAbort = null;
    return true;
  });

  ipcMain.handle('notch:ask', async (_e, { text, threadId } = {}) => {
    const clean = String(text ?? '').trim();
    if (!clean) throw new Error('Type a question first.');
    quickAbort?.abort();
    const controller = new AbortController();
    quickAbort = controller;
    const cfg = config.raw();

    let tid = threadId;
    if (!tid || !db.getThread(tid)) {
      tid = db.createThread(clean.slice(0, 40), null).id;
      broadcast('thread:created', db.getThread(tid));
    }
    db.addMessage(tid, 'user', clean);
    const history = db.listMessages(tid, 10).map((m) => ({ role: m.role, content: m.content }));
    const mem = memory ? memory.prompt(clean, { threadId: tid }) : '';
    const system = String(cfg.systemPrompt || 'You are Pip, a calm desktop companion.')
      + '\n' + CAPABILITIES_PROMPT
      + M.promptBlock(cfg, { state: 'thinking' })
      + (mem ? `\n\nWhat you remember:\n${mem}` : '')
      + sysinfo.promptBlock(cfg)
      + '\n\n[Quick notch reply: keep this answer concise (1–4 short lines) and lead with the answer. If the user asks for multi-step web research, comparisons, file deliverables, or background desktop work, emit a ```pip-job\n{"task":"...","name":"Short title","role":"red"}\n``` block so a colored blob handles it in Activity.]';

    const routeInfo = selectProviderForTask ? selectProviderForTask(cfg, clean) : { id: cfg.api?.provider || 'local', model: undefined, fallbacks: [] };
    const runStream = async (useCfg, provOverride, modelOverride) => {
      const targetProv = provOverride || useCfg.api?.provider || 'local';
      if (targetProv === 'local') await ensureOllamaReady?.().catch(() => {});
      let streamed = '', visible = '';
      return streamChat({
        cfg: { ...useCfg, api: { ...useCfg.api, provider: targetProv } },
        provider: targetProv,
        model: modelOverride || undefined,
        messages: [{ role: 'system', content: system }, ...history],
        signal: controller.signal,
        onDelta: (delta) => {
          if (controller.signal.aborted) return;
          streamed += delta;
          const next = M.visibleText(streamed).slice(visible.length);
          visible += next;
          if (next) sendTo('notch', 'notch:quick-delta', { threadId: tid, delta: next });
        }
      });
    };

    try {
      let full;
      try {
        full = await runStream(cfg, routeInfo.id, routeInfo.model);
        clearProviderError?.(routeInfo.id);
      } catch (primaryErr) {
        if (controller.signal.aborted) throw primaryErr;
        if (routeInfo.dynamic) markProviderError?.(routeInfo.id, primaryErr);
        const allConfigured = (routeInfo.dynamic && configuredProviders) ? configuredProviders(cfg) : [];
        const cands = [...(cfg.api?.fallback ? [{ id: cfg.api.fallback }] : []), ...(routeInfo.fallbacks || []), ...allConfigured].filter((f) => f?.id && f.id !== routeInfo.id);
        if (!cands.length) throw primaryErr;
        let lastErr = primaryErr, recovered = false;
        for (const cand of cands) {
          if (controller.signal.aborted) break;
          try {
            full = await runStream(cfg, cand.id, cand.model);
            clearProviderError?.(cand.id);
            recovered = true;
            break;
          } catch (nextErr) {
            if (routeInfo.dynamic) markProviderError?.(cand.id, nextErr);
            lastErr = nextErr;
          }
        }
        if (!recovered) throw lastErr;
      }
      const parsedJobs = parseQuickJobs(full);
      const spawned = [];
      if (runner && parsedJobs.jobs.length) {
        for (const j of parsedJobs.jobs) {
          try { spawned.push(runner.start(j.task, { name: j.name, role: j.role, threadId: tid, fromChat: true })); } catch {}
        }
        if (spawned.length) {
          broadcast('jobs:spawned', { count: spawned.length, tasks: spawned });
          toast({ text: `${spawned[0].blobColor ? spawned[0].blobColor[0].toUpperCase() + spawned[0].blobColor.slice(1) : 'Job'} blob on it · ${spawned[0].name}` });
        }
      }
      let finalText = stripBlocks(M.visibleText(parsedJobs.clean, true));
      if (!finalText && spawned.length) {
        finalText = `Started ${spawned.map((s) => `${s.blobColor || 'job'} blob (${s.name})`).join(', ')} in Activity.`;
      }
      db.addMessage(tid, 'assistant', finalText);
      broadcast('thread:updated', db.getThread(tid));
      sendTo('notch', 'notch:quick-done', { threadId: tid, text: finalText });
      return { threadId: tid, text: finalText };
    } catch (err) {
      const msg = controller.signal.aborted ? 'Stopped.' : (err.message || String(err));
      sendTo('notch', 'notch:quick-error', { threadId: tid, error: msg });
      throw new Error(msg);
    } finally {
      if (quickAbort === controller) quickAbort = null;
    }
  });

  return { openQuickPrompt, toast };
}

module.exports = { FullscreenGuard, registerPresence };
