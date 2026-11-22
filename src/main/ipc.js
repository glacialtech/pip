// IPC handlers — bridge between renderers and Pip's own services.
'use strict';
const { app, ipcMain, BrowserWindow } = require('electron');
const { streamChat, transcribe, speak, toAnthropicContent } = require('./llm');
const { publicCatalog, listModels, byId, selectProviderForTask, getProviderUsage, resetProviderUsage, onUsageUpdated, configuredProviders, markProviderError, clearProviderError } = require('./providers');
const { validShortcut } = require('./voice-input');
const vision = require('./vision');
const { frameContent, describeFrames } = require('./game-understanding');
const { PC_TOOLS_PROMPT, parsePc, execPc, DESKTOP_TOOLS } = require('./tools');
const { chatTools, toExecCall, assistantMessage, toolMessage } = require('./llm-tools');
const { NATIVE_PROMPT, CAPABILITIES_PROMPT = '' } = require('./tool-defs');
// A turn "needs tools" (PC control/build/background job) vs a plain talk turn — the gate for the
// native tool loop. Includes research/compare/summarize/background triggers so auto-/job works naturally.
const needsTools = (text) => /\b(file|folder|director(?:y|ies)|computer|browser|website|youtube|google|github|reddit|spotify|discord|vs\s?code|visual\s+studio|steam|slack|notion|obsidian|chrome|edge|firefox|terminal|powershell|cmd|task\s+manager|calculator|settings|notepad|explorer|volume|wi-?fi|bluetooth|ram|cpu|disk|process(?:es)?|screen|click|type|execute|save|write|download|email|inbox|calendar|open|launch|run|search|research|compare|summarize|analyze|monitor|background|parallel|job|task|find|install|create|build|draft|report|mcp|look at|what'?s (?:on|this|happening)|explain (?:this|the screen|what'?s happening))\b|https?:\/\//i.test(String(text || ''));
// Visual/pointing/walkthrough/explaining turns use native draw/point/guide/board tools.
const wantsVisual = (text) => /\b(draw|diagram|whiteboard|sketch|chart|graph|table|matrix|flow\s?chart|architecture|pipeline|workflow|mechanism|visualize|break\s+down|compare|teach\s+me|what\s+happens\s+when|timeline|lifecycle|point|spot|locate|where(?:'?s| is| are)|how (?:do|to|does|can)|explain|walk me through|guide me|step by step|show me|illustrate|highlight|map out)\b/i.test(String(text || ''));
// Tools that actually change the user's apps/files (vs read-only look/point/draw). Only a
// real mutation triggers the end-of-loop verification screenshot.
const MUTATORS = new Set(['open', 'click', 'type', 'key', 'ui_click', 'ui_type', 'click_text', 'scroll', 'run', 'power', 'write', 'browser']);
const sysinfo = require('./sysinfo');
const M = require('../renderer/shared/mascot');
const { BodyController } = require('./body');
const { fetchAudioCatalog } = require('./audio-catalog');

// Pull ```pip-draw``` JSON blocks out of a reply -> {clean, commands}.
function parseDraw(text) {
  const commands = [];
  const clean = String(text || '').replace(/```pip-draw\s*([\s\S]*?)```/g, (_m, body) => {
    try {
      const arr = JSON.parse(body.trim());
      if (Array.isArray(arr)) for (const c of arr) { const n = normalizeDrawShape(c); if (n) commands.push(n); }
    } catch { /* ignore malformed */ }
    return '';
  }).replace(/\n{3,}/g, '\n\n').trim();
  return { clean, commands };
}
// Pull ```pip-board``` blocks -> diagram commands for the whiteboard window.
function parseBoard(text) {
  const commands = [];
  const clean = String(text || '').replace(/```pip-board\s*([\s\S]*?)```/g, (_m, body) => {
    try { const arr = JSON.parse(body.trim()); if (Array.isArray(arr)) for (const c of arr) { const n = normalizeDrawShape(c); if (n) commands.push(n); } }
    catch { /* ignore malformed */ }
    return '';
  }).replace(/\n{3,}/g, '\n\n').trim();
  return { clean, commands };
}
// Pull ```pip-point``` blocks -> point an arrow at on-screen text (fast path, no tool round-trip).
function parsePoint(text) {
  const points = [];
  const clean = String(text || '').replace(/```pip-point\s*([\s\S]*?)```/g, (_m, body) => {
    try {
      const j = JSON.parse(body.trim());
      for (const it of (Array.isArray(j) ? j : [j])) {
        const t = it && (it.text || it.target);
        if (typeof t === 'string' && t.trim()) points.push({ text: t.trim().slice(0, 120), label: String(it.label || '').slice(0, 40), x: it.x, y: it.y });
      }
    } catch { const line = body.trim(); if (line) points.push({ text: line.slice(0, 120), label: '' }); }
    return '';
  }).replace(/\n{3,}/g, '\n\n').trim();
  return { clean, points };
}
// Pull ```pip-job``` blocks -> background jobs the assistant wants to spawn.
function parseJobs(text) {
  const jobs = [];
  const clean = String(text || '').replace(/```pip-job\s*([\s\S]*?)```/g, (_m, body) => {
    try {
      const j = JSON.parse(body.trim());
      for (const it of (Array.isArray(j) ? j : [j])) if (it && typeof it.task === 'string') jobs.push({ task: it.task.slice(0, 600), name: String(it.name || '').slice(0, 40), role: String(it.role || it.color || '').toLowerCase().slice(0, 16) });
    } catch { /* ignore */ }
    return '';
  }).replace(/\n{3,}/g, '\n\n').trim();
  return { clean, jobs };
}
// Pull ```pip-remember``` blocks -> facts to save about the user.
function parseRemember(text) {
  const facts = [];
  const clean = String(text || '').replace(/```pip-remember\s*([\s\S]*?)```/g, (_m, body) => {
    try { const j = JSON.parse(body.trim()); for (const it of (Array.isArray(j) ? j : [j])) { const f = it && (it.fact || it.note); if (typeof f === 'string' && f.trim()) facts.push(f.trim().slice(0, 400)); } }
    catch { const line = body.trim(); if (line) facts.push(line.slice(0, 400)); }
    return '';
  }).replace(/\n{3,}/g, '\n\n').trim();
  return { clean, facts };
}
// Pull a ```pip-guide``` {"goal":"...","openApp":"..."} block -> start a step-by-step walkthrough.
function parseGuide(text) {
  let goal = '', openApp = '';
  const clean = String(text || '').replace(/```pip-guide\s*([\s\S]*?)```/g, (_m, body) => {
    try {
      const j = JSON.parse(body.trim());
      if (!goal && typeof j?.goal === 'string') goal = j.goal.trim().slice(0, 1200);
      if (!openApp && typeof j?.openApp === 'string') openApp = j.openApp.trim().slice(0, 120);
    } catch { /* ignore */ }
    return '';
  }).replace(/\n{3,}/g, '\n\n').trim();
  return { clean, goal, openApp };
}
// Short progress label for a tool call (notch, agent card, control border).
function actionLabel(c) {
  const a = c.args || {}, t = (v) => String(v || '').slice(0, 40);
  switch (c.name) {
    case 'open': return `opening ${t(a.target)}`;
    case 'focus': return `switching to ${t(a.app)}`;
    case 'navigate': return `finding ${t(a.target)} in ${t(a.app)}`;
    case 'click_text': return `clicking "${t(a.text)}"`;
    case 'ui_click': return `clicking ${t(a.name)}`;
    case 'type': case 'ui_type': return 'typing';
    case 'key': return `pressing ${t(a.keys)}`;
    case 'click': return 'clicking';
    case 'scroll': return 'scrolling';
    case 'move': return 'moving the pointer';
    case 'screen_text': return 'reading the screen';
    case 'ui_list': return 'looking at the window';
    case 'run': return 'running a command'; case 'power': return `${t(a.action)} the PC`;
    case 'read': case 'list': return 'reading files';
    case 'write': return `writing ${t(a.name || a.path)}`;
    case 'browser': return `browser: ${t(a.action)}`;
    case 'draw': return 'pointing on screen';
    case 'point': return `pointing at ${t(a.text)}`;
    case 'guide': return `guiding · ${t(a.goal)}`;
    case 'web_fetch': return `reading ${t(a.url)}`;
    case 'board': return 'sketching on the whiteboard';
    case 'job': return `starting an agent${a.name ? ` · ${t(a.name)}` : ''}`;
    case 'wait': return 'waiting';
    default: return c.name;
  }
}
// Keep requests small during long control loops: only the newest screenshots stay.
function pruneImages(convo, keep) {
  let seen = 0;
  for (let i = convo.length - 1; i >= 0; i--) {
    const m = convo[i];
    if (!Array.isArray(m.content) || !m.content.some((p) => p.type === 'image_url')) continue;
    if (++seen > keep) m.content = m.content.map((p) => p.type === 'image_url' ? { type: 'text', text: '[earlier screenshot removed]' } : p);
  }
}
function parsePair(raw, isSize = false) {
  if (!raw) return null;
  let a, b;
  if (Array.isArray(raw) && raw.length >= 2) { a = Number(raw[0]); b = Number(raw[1]); }
  else if (typeof raw === 'object') {
    a = Number(isSize ? (raw.w ?? raw.width ?? raw.x) : (raw.x ?? raw.left ?? raw.cx));
    b = Number(isSize ? (raw.h ?? raw.height ?? raw.y) : (raw.y ?? raw.top ?? raw.cy));
  } else return null;
  if (!Number.isFinite(a) || !Number.isFinite(b)) return null;
  const scale = (n) => Math.abs(n) > 100 ? n / 1000 : Math.abs(n) > 1.2 ? n / 100 : n;
  const sa = scale(a), sb = scale(b);
  if (isSize) return (sa > 0 && sa <= 1.2 && sb > 0 && sb <= 1.2) ? [sa, sb] : null;
  return (sa >= -0.25 && sa <= 1.25 && sb >= -0.25 && sb <= 1.25) ? [sa, sb] : null;
}
function normalizeDrawShape(c) {
  if (!c || typeof c !== 'object' || typeof c.op !== 'string') return null;
  const op = c.op.trim().toLowerCase();
  const out = { ...c, op };
  const normR = (v, def = 0.04) => {
    const n = Number(v);
    if (!Number.isFinite(n) || n <= 0) return def;
    const s = n > 100 ? n / 1000 : n > 1 ? n / 100 : n;
    return Math.max(0.01, Math.min(0.5, s));
  };
  if (op === 'arrow' || op === 'line') {
    const from = parsePair(c.from, false), to = parsePair(c.to, false);
    if (!from || !to) return null;
    out.from = from; out.to = to; return out;
  }
  if (op === 'box' || op === 'rect' || op === 'callout' || op === 'bubble' || op === 'sticky') {
    const at = parsePair(c.at, false); if (!at) return null;
    out.at = at; out.size = parsePair(c.size, true) || [0.22, 0.12]; return out;
  }
  if (op === 'table' || op === 'matrix' || op === 'grid') {
    out.at = parsePair(c.at, false) || [0.14, 0.18];
    out.size = parsePair(c.size, true) || [0.72, 0.45];
    return out;
  }
  if (['circle', 'node', 'ring', 'star', 'badge', 'check', 'tick', 'cross', 'x'].includes(op)) {
    const at = parsePair(c.at, false); if (!at) return null;
    out.at = at; out.r = normR(c.r, 0.04); return out;
  }
  if (op === 'highlight') {
    const from = parsePair(c.from, false), to = parsePair(c.to, false);
    if (from && to) { out.from = from; out.to = to; return out; }
    const at = parsePair(c.at, false); if (!at) return null;
    out.at = at; out.size = parsePair(c.size, true) || [0.24, 0.05]; return out;
  }
  if (op === 'text') {
    const at = parsePair(c.at, false);
    const txt = String(c.text ?? c.label ?? '').trim();
    if (!at || !txt) return null;
    out.at = at; out.text = txt; return out;
  }
  return null;
}
function validDraw(c) { return Boolean(normalizeDrawShape(c)); }

function register(ctx) {
  const { config, db, agents, runner, getState, focusHome, openSettings, setNotchInteractive, sendTo, captureScreen } = ctx;
  ipcMain.handle('audio:models', (_e, { kind, slot }) => fetchAudioCatalog(config.raw(), kind, slot));
  ipcMain.handle('audio:voices', (_e, slot) => fetchAudioCatalog(config.raw(), 'tts', slot, true));
  const inflight = new Map();
  const blindModels = new Set(); // "provider:model" pairs that rejected a screenshot
  const noToolModels = new Set(); // "provider:model" pairs without native tool calling
  ctx.abortChats = () => { for (const c of inflight.values()) c.abort(); }; // Esc while Pip controls the PC
  const body = new BodyController((value) => broadcast('body:changed', value));
  let backgroundWork = false;
  function syncBackgroundBody() {
    if (inflight.size || getState()?.state !== 'idle') return;
    const active = agents.list().some((agent) => !['done', 'stopped', 'error', 'failed'].includes(agent.state));
    if (active) {
      backgroundWork = true;
      if (body.get().state !== 'working') body.lifecycle('working', true);
    } else if (backgroundWork) {
      backgroundWork = false;
      body.notice('success');
    }
  }
  agents.on?.('changed', syncBackgroundBody);
  function setState(next, detail) {
    const result = ctx.setState(next, detail);
    if (['idle', 'listening', 'thinking', 'speaking'].includes(next)) body.lifecycle(next);
    if (next === 'idle') syncBackgroundBody();
    return result;
  }

  // settings
  ipcMain.handle('settings:get', () => config.get());
  ipcMain.handle('settings:set', (_e, patch) => {
    // API keys go into HTTP headers: reject pasted prose (spaces, smart quotes,
    // dashes) with a clear message instead of a cryptic ByteString error later.
    for (const [id, slot] of Object.entries(patch?.api || {})) {
      if (!slot || typeof slot !== 'object' || typeof slot.apiKey !== 'string') continue;
      slot.apiKey = slot.apiKey.trim();
      if (slot.apiKey && (!/^[\x21-\x7e]+$/.test(slot.apiKey) || slot.apiKey.length < 8)) {
        throw new Error(`That ${id} API key doesn't look right — paste only the key itself (no spaces or extra text).`);
      }
    }
    // A hotkey needs a real key after the modifiers ("Control+Alt" alone can't register).
    for (const [field, label] of [['hotkey', 'Push-to-talk'], ['askHotkey', 'Ask-about-clipboard'], ['dictationHotkey', 'Dictation'], ['textHotkey', 'Quick prompt']]) {
      const v = typeof patch?.[field] === 'string' ? patch[field].trim() : null;
      if (v && !validShortcut(v)) throw new Error(`${label} hotkey needs a letter, number, F-key or Space after the modifiers — e.g. Control+Shift+Space.`);
    }
    if (patch?.api?.fallback && patch.api.fallback === (patch.api.provider || config.raw().api?.provider)) throw new Error('Pick a different model as the fallback.');
    const next = config.set(patch || {});
    ctx.onSettingsChanged?.();
    broadcast('settings:changed', next);
    return next;
  });

  // threads / messages / memories
  ipcMain.handle('threads:list', () => db.listThreads());
  ipcMain.handle('threads:create', (_e, title) => db.createThread(title));
  ipcMain.handle('threads:rename', (_e, { id, title }) => { db.renameThread(id, title); return db.getThread(id); });
  ipcMain.handle('threads:delete', (_e, id) => db.deleteThread(id));
  ipcMain.handle('messages:list', (_e, threadId) => db.listMessages(threadId));
  ipcMain.handle('memory:add', (_e, { content, kind, projectId }) => ctx.memory ? ctx.memory.add({ content, kind, projectId: projectId || null }) : db.addMemory(content, kind));
  ipcMain.handle('memory:list', () => db.listMemories());
  ipcMain.handle('memory:delete', (_e, id) => db.deleteMemory(id));
  ipcMain.handle('memory:clear', () => db.clearMemories());

  // state + agents
  ipcMain.handle('state:set', (_e, { state, detail }) => setState(state, detail));
  ipcMain.handle('state:get', () => getState());
  ipcMain.handle('body:get', () => body.get());
  ipcMain.handle('agents:list', () => agents.list());

  // background jobs (agent master)
  ipcMain.handle('job:start', (_e, { task, name, projectId, threadId }) => runner.start(task, { name, projectId: projectId || null, threadId: threadId || null }));
  ipcMain.handle('job:stop', (_e, taskId) => { runner.stop(taskId); return true; });
  ipcMain.handle('job:list', () => runner?.list ? runner.list() : db.listTasks());

  // windows
  ipcMain.handle('win:focusHome', () => focusHome());
  ipcMain.handle('win:openSettings', () => openSettings());
  ipcMain.handle('win:talk', () => ctx.talk());
  ipcMain.handle('win:askClipboard', () => ctx.askClipboard());
  ipcMain.handle('app:quit', () => app.quit());

  // model providers (catalog + live model lists; keys never leave the main process)
  ipcMain.handle('providers:list', () => publicCatalog());
  ipcMain.handle('providers:usage', () => getProviderUsage ? getProviderUsage() : { providers: {}, totals: { requests: 0, totalTokens: 0 } });
  ipcMain.handle('providers:resetUsage', () => resetProviderUsage ? resetProviderUsage() : { providers: {}, totals: { requests: 0, totalTokens: 0 } });
  onUsageUpdated?.((snap) => broadcast('usage:updated', snap));
  ipcMain.handle('providers:models', (_e, { id, slot }) => {
    const saved = config.raw().api?.[id] || {};
    return listModels(id, { ...saved, ...Object.fromEntries(Object.entries(slot || {}).filter(([, v]) => v)) });
  });
  // Real capability + health check for a provider: key, reachability, credit, vision.
  // Sends one tiny request (a few tokens) because that's the only way to see credit errors.
  ipcMain.handle('providers:health', async (_e, id) => {
    const cfg = config.raw(), p = byId(id) || { name: id }, slot = cfg.api?.[id] || {};
    const probe = { ...cfg, api: { ...cfg.api, provider: id } };
    const out = { id, name: p.name, model: slot.model || p.model || '', keySaved: Boolean(slot.apiKey), vision: ctx.eyes ? vision.describeRoute(probe) : '', ok: false, message: '' };
    if (id === 'local') {
      if (cfg.ollamaIncluded === false) { out.message = 'Ollama is not installed.'; return out; }
      try { await ctx.ensureOllamaReady?.(); } catch (err) { out.message = err.message; return out; }
    }
    else if (!p.keyless && !p.keyOptional && !slot.apiKey) { out.message = `Add your ${p.name} API key first.`; return out; }
    try {
      await streamChat({ cfg: { ...probe, api: { ...probe.api, fallback: '' } }, messages: [{ role: 'user', content: 'Reply with the single word OK.' }], signal: AbortSignal.timeout(25000) });
      out.ok = true; out.message = `${p.name} is answering with ${out.model}.`;
    } catch (err) { out.message = err.name === 'TimeoutError' ? `${p.name} didn't answer within 25 seconds.` : err.message; }
    return out;
  });
  // ── Pip Cloud account (subscription proxy): sign in on the backend, store the
  // session token as the pipcloud provider's key, and switch Pip to it. The raw
  // token never leaves the main process (config.get() strips it to hasApiKey). ──
  const DEFAULT_CLOUD = 'http://127.0.0.1:8787';
  const cloudOrigin = (override) => String(override || config.raw().account?.server || DEFAULT_CLOUD).replace(/\/+$/, '');
  const cloudToken = () => config.raw().api?.pipcloud?.apiKey || '';
  ipcMain.handle('account:auth', async (_e, { mode, email, password, server } = {}) => {
    const origin = cloudOrigin(server);
    if (!/^https?:\/\//.test(origin)) throw new Error('Enter a valid Pip Cloud server URL.');
    const path = mode === 'signup' ? '/auth/register' : '/auth/login';
    let res;
    try { res = await fetch(origin + path, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ email: String(email || '').trim(), password: String(password || '') }), signal: AbortSignal.timeout(15000) }); }
    catch { throw new Error(`Couldn't reach Pip Cloud at ${origin}. Check the server address.`); }
    const data = await res.json().catch(() => ({}));
    if (!res.ok || !data.token) throw new Error(data?.error?.message || (mode === 'signup' ? 'Could not create the account.' : 'Wrong email or password.'));
    const next = config.set({ account: { server: origin, email: data.email || email }, api: { provider: 'pipcloud', pipcloud: { baseUrl: origin + '/v1', apiKey: data.token, model: 'pip-default', chatPath: '/chat/completions' } } });
    ctx.onSettingsChanged?.(); broadcast('settings:changed', next);
    return { email: data.email || email, server: origin };
  });
  ipcMain.handle('account:status', async () => {
    const origin = cloudOrigin(), token = cloudToken();
    if (!token) return { signedIn: false, server: config.raw().account?.server || '' };
    try {
      const res = await fetch(origin + '/me', { headers: { Authorization: `Bearer ${token}` }, signal: AbortSignal.timeout(12000) });
      const data = await res.json().catch(() => ({}));
      if (!res.ok) return { signedIn: false, server: origin, error: data?.error?.message || 'Session expired — sign in again.' };
      return { signedIn: true, server: origin, email: data.email, subscribed: data.subscribed, status: data.status, usage: data.usage };
    } catch { return { signedIn: true, server: origin, email: config.raw().account?.email || '', offline: true }; }
  });
  ipcMain.handle('account:logout', () => {
    const d = config.raw();
    if (d.api?.pipcloud) d.api.pipcloud.apiKey = ''; // set() restores empty keys, so clear it directly
    if (d.account) d.account.email = '';
    const next = config.set(d.api?.provider === 'pipcloud' ? { api: { provider: 'local' } } : {});
    ctx.onSettingsChanged?.(); broadcast('settings:changed', next);
    return { signedIn: false };
  });
  ipcMain.handle('account:checkout', async (_e, which = 'checkout') => {
    const origin = cloudOrigin(), token = cloudToken();
    if (!token) throw new Error('Sign in first.');
    const res = await fetch(origin + (which === 'portal' ? '/billing/portal' : '/billing/checkout'), { method: 'POST', headers: { Authorization: `Bearer ${token}` }, signal: AbortSignal.timeout(15000) });
    const data = await res.json().catch(() => ({}));
    if (!res.ok || !data.url) throw new Error(data?.error?.message || 'Billing is not available on this server yet.');
    require('electron').shell.openExternal(data.url).catch(() => {});
    return { url: data.url };
  });

  ipcMain.handle('win:close', (e) => BrowserWindow.fromWebContents(e.sender)?.close());
  ipcMain.handle('win:minimize', (e) => BrowserWindow.fromWebContents(e.sender)?.minimize());
  ipcMain.handle('win:toggleMaximize', (e) => {
    const w = BrowserWindow.fromWebContents(e.sender); if (!w) return false;
    if (w.isMaximized()) w.unmaximize(); else w.maximize(); return w.isMaximized();
  });
  ipcMain.handle('notch:setInteractive', (_e, on) => setNotchInteractive(Boolean(on)));

  // speech-to-text (api mode)
  ipcMain.handle('stt:transcribe', async (_e, { data, mime }) =>
    transcribe({ cfg: config.raw(), audioBuffer: Buffer.from(data), mime, prompt: ctx.vocabulary?.() }));

  // text-to-speech (neural / api mode) — returns audio bytes for the renderer to play
  ipcMain.handle('tts:speak', async (_e, text) => speak({ cfg: config.raw(), text }));

  // chat turn (streaming)
  ipcMain.handle('chat:cancel', (e, threadId) => {
    const ctrl = inflight.get(e.sender.id);
    if (ctrl) ctrl.abort();
    if (runner) {
      const allTasks = runner.list ? runner.list() : (db.listTasks?.() || []);
      const isLive = (t) => !['done', 'failed', 'stopped', 'paused', 'interrupted'].includes(t?.details?.phase || t?.status);
      let toStop = threadId ? allTasks.filter((t) => t.thread_id === threadId && isLive(t)) : [];
      if (!toStop.length && !ctrl) toStop = allTasks.filter(isLive);
      for (const t of toStop) runner.stop(t.id);
    }
    body.lifecycle('idle', true);
    sendTo('companion', 'bubble:cancel', {});
    return true;
  });

  // Ask the chosen model; if it fails before saying anything (no credit, bad key,
  // offline) and a fallback or other configured AI is available, answer with that one.
  const FALLBACK_WORTHY = /out of credits|insufficient balance|exceeded.*quota|suspended|rejected your API key|can't reach|cannot reach|returned (5\d\d|429|401|402|403|404)|fetch failed|ECONN|timed out/i;
  async function chatWithFallback(opts) {
    let said = false;
    const onDelta = opts.onDelta ? (d) => { said = true; opts.onDelta(d); } : undefined;
    try { return await streamChat({ ...opts, onDelta }); }
    catch (err) {
      const from = opts.provider || opts.cfg.api?.provider || 'local';
      if (opts.dynamic) markProviderError(from, err);
      if (said || opts.signal?.aborted) throw err;
      if (!opts.dynamic && !FALLBACK_WORTHY.test(err.message || '')) throw err;
      const cands = [];
      const pushCand = (id, model) => {
        if (!id || id === 'dynamic' || id === from || cands.some((c) => c.id === id)) return;
        cands.push({ id, model });
      };
      if (opts.cfg.api?.fallback) pushCand(opts.cfg.api.fallback, undefined);
      for (const f of opts.fallbacks || []) pushCand(f.id || f, f.model);
      if (opts.dynamic && configuredProviders) {
        for (const p of configuredProviders(opts.cfg)) pushCand(p.id, p.model);
      }
      if (!cands.length) throw err;
      let lastErr = err;
      const name = (p) => byId(p)?.name || p;
      for (const cand of cands) {
        if (opts.signal?.aborted) throw lastErr;
        if (cand.id === 'local') await ctx.ensureOllamaReady?.().catch(() => {});
        try {
          let candText = '';
          const showNote = !opts.dynamic && opts.cfg.api?.fallback === cand.id;
          const out = await streamChat({
            ...opts,
            cfg: { ...opts.cfg, api: { ...opts.cfg.api, provider: cand.id } },
            provider: cand.id,
            model: cand.model || undefined,
            onDelta: opts.onDelta ? (d) => {
              if (!candText && showNote) {
                const note = `_(${name(from)} didn't answer — ${String(err.message).replace(/\.\s*$/, '')}. Answered with ${name(cand.id)} instead.)_\n\n`;
                candText += note;
                opts.onDelta(note);
              }
              candText += d;
              opts.onDelta(d);
            } : undefined
          });
          clearProviderError(cand.id);
          opts.onAnsweredBy?.(cand.id, cand.model || opts.cfg.api?.[cand.id]?.model || byId(cand.id)?.model || '');
          if (showNote && !opts.onDelta) {
            return `_(${name(from)} didn't answer — ${String(err.message).replace(/\.\s*$/, '')}. Answered with ${name(cand.id)} instead.)_\n\n` + out;
          }
          return candText || out;
        } catch (nextErr) {
          if (opts.dynamic) markProviderError(cand.id, nextErr);
          lastErr = nextErr;
        }
      }
      throw lastErr;
    }
  }
  const IMAGE_REFUSAL = /must be a string|image|vision|multimodal|content.*(array|type)|does(n't| not) support/i;

  ipcMain.handle('chat:send', async (e, { threadId, text, attachmentIds = [], projectId = null, trigger = 'text' }) => {
    const sender = e.sender;
    if (inflight.has(sender.id)) throw new Error('Pip is still responding. Stop the current reply before sending another.');
    const cfg = config.raw();
    const clean = String(text ?? '').trim();
    if (!clean) throw new Error('Nothing to send.');

    let tid = threadId;
    if (!tid || !db.getThread(tid)) { tid = db.createThread(clean.slice(0, 40), projectId || null).id; send(sender, 'thread:created', db.getThread(tid)); }
    // Files attached to this message: the renderer only ever sends IDs.
    const ids = Array.isArray(attachmentIds) ? attachmentIds.map(String).slice(0, 20) : [];
    let files = null;
    if (ids.length && ctx.attachments) { ctx.attachments.bind(ids, { threadId: tid }); files = ctx.attachments.context(ids); }
    db.addMessage(tid, 'user', files?.files.length ? `${clean}\n\n[Attached: ${files.files.map((f) => f.name).join(', ')}]` : clean);

    // Allow controlling (stop / pause / resume / approve / steer) a background task directly in the chat it started in
    if (runner) {
      const allTasks = runner.list ? runner.list() : (db.listTasks?.() || []);
      const isLiveTask = (t) => !['done', 'failed', 'stopped', 'paused', 'interrupted'].includes(t?.details?.phase || t?.status);
      const isPausedOrStoppedTask = (t) => ['paused', 'stopped', 'interrupted'].includes(t?.details?.phase || t?.status);
      let activeInChat = allTasks.filter((t) => t.thread_id === tid && isLiveTask(t));
      if (!activeInChat.length) activeInChat = allTasks.filter(isLiveTask);
      let pausedInChat = allTasks.filter((t) => t.thread_id === tid && isPausedOrStoppedTask(t));
      if (!pausedInChat.length && allTasks.filter(isPausedOrStoppedTask).length === 1) pausedInChat = allTasks.filter(isPausedOrStoppedTask);
      const replyTaskControl = (replyText) => {
        db.addMessage(tid, 'assistant', replyText);
        send(sender, 'chat:done', { threadId: tid, text: replyText });
        sendTo('companion', 'bubble:done', { text: replyText });
        return { threadId: tid, text: replyText, commands: [], jobs: 0 };
      };

      const STOP_TASK_RE = /^(?:stop|cancel|abort|end|halt|kill)(?:\s+(?:the|this|my|all|current|running|active|background))?(?:\s+(?:background\s+)?(?:tasks?|jobs?|agents?|work|it|now|please))?[.!?\s]*$/i;
      const STOP_PHRASE_RE = /\b(?:stop|cancel|end|abort|halt|kill)\s+(?:the\s+|this\s+|my\s+|all\s+|current\s+|running\s+)?(?:background\s+)?(?:tasks?|jobs?|agents?|work)\b/i;
      if ((STOP_TASK_RE.test(clean) || STOP_PHRASE_RE.test(clean)) && activeInChat.length) {
        const stoppedNames = [];
        for (const t of activeInChat) {
          runner.stop(t.id);
          stoppedNames.push(t.details?.name || t.prompt || t.id);
        }
        return replyTaskControl(`Stopped background ${stoppedNames.length === 1 ? 'task' : 'tasks'}: **${stoppedNames.join(', ')}**.`);
      }

      const PAUSE_TASK_RE = /^(?:pause|hold(?:\s+on)?|wait(?:\s+a\s+(?:sec|second|moment|minute))?|freeze)(?:\s+(?:the|this|my|current|running|active|background))?(?:\s+(?:background\s+)?(?:tasks?|jobs?|agents?|work|it|now|please))?[.!?\s]*$/i;
      const PAUSE_PHRASE_RE = /\b(?:pause|hold\s+off\s+on)\s+(?:the\s+|this\s+|my\s+|current\s+|running\s+)?(?:background\s+)?(?:tasks?|jobs?|agents?|work)\b/i;
      if ((PAUSE_TASK_RE.test(clean) || PAUSE_PHRASE_RE.test(clean)) && activeInChat.length) {
        const pausedNames = [];
        for (const t of activeInChat) {
          runner.pause(t.id);
          pausedNames.push(t.details?.name || t.prompt || t.id);
        }
        return replyTaskControl(`Paused background ${pausedNames.length === 1 ? 'task' : 'tasks'}: **${pausedNames.join(', ')}**. Say "resume" whenever you want me to continue.`);
      }

      const RESUME_TASK_RE = /^(?:resume|unpause|continue|keep\s+going|start\s+again|carry\s+on|go\s+on)(?:\s+(?:with\s+)?(?:the|this|my|paused|stopped|background))?(?:\s+(?:background\s+)?(?:tasks?|jobs?|agents?|work|it|now|please))?[.!?\s]*$/i;
      const RESUME_PHRASE_RE = /\b(?:resume|unpause|continue)\s+(?:the\s+|this\s+|my\s+|paused\s+|stopped\s+)?(?:background\s+)?(?:tasks?|jobs?|agents?|work)\b/i;
      if ((RESUME_TASK_RE.test(clean) || RESUME_PHRASE_RE.test(clean)) && pausedInChat.length) {
        const target = pausedInChat[0];
        runner.resume(target.id);
        return replyTaskControl(`Resumed background task: **${target.details?.name || target.prompt || target.id}**.`);
      }

      const waitingTask = activeInChat.find((t) => (t.details?.phase === 'waiting_approval') || t.details?.pendingApproval);
      if (waitingTask) {
        const APPROVE_RE = /^(?:yes|yep|yeah|sure|ok|okay|approve|allow|go\s+ahead|do\s+it|proceed|use\s+(?:all|more)(?:\s+ais?)?)[.!?\s]*$/i;
        const DENY_RE = /^(?:no|nope|nah|deny|skip|reject|don'?t|just\s+primary|single\s+ai)[.!?\s]*$/i;
        if (APPROVE_RE.test(clean)) {
          runner.respondApproval(waitingTask.id, true);
          return replyTaskControl(`Approved — **${waitingTask.details?.name || 'Task'}** is continuing.`);
        }
        if (DENY_RE.test(clean)) {
          runner.respondApproval(waitingTask.id, false);
          return replyTaskControl(`Skipped — **${waitingTask.details?.name || 'Task'}** is continuing without that action.`);
        }
      }

      const threadLiveTasks = allTasks.filter((t) => t.thread_id === tid && isLiveTask(t));
      const STEER_TASK_RE = /^(?:instead\b|actually\b|change\s+(?:the\s+task|it)\s+to\b|update\s+(?:the\s+task|it)\b|also\s+(?:make\s+sure|include|add|do)\b|make\s+it\b|save\s+it\s+(?:as|to|in)\b|use\s+\S+\s+instead\b|focus\s+on\b|add\s+to\s+the\s+task\b)/i;
      if (threadLiveTasks.length === 1 && STEER_TASK_RE.test(clean)) {
        const target = threadLiveTasks[0];
        runner.followup(target.id, clean, { fromChat: true });
        return replyTaskControl(`Updated **${target.details?.name || 'background task'}** with your instruction: _"${clean}"_.`);
      }
    }

    const history = db.listMessages(tid, 16).map((m) => ({ role: m.role, content: m.content }));
    const pcOn = Boolean(cfg.computerAccess?.enabled);
    const memoryBlock = ctx.memory ? ctx.memory.prompt(clean, { threadId: tid, projectId })
      : db.listMemories().slice(0, 12).map((m) => `- ${m.content}`).join('\n');
    const routeInfo = selectProviderForTask ? selectProviderForTask(cfg, clean) : {
      id: cfg.api?.provider || 'local',
      name: byId(cfg.api?.provider || 'local')?.name || cfg.api?.provider || 'local',
      model: cfg.api?.[cfg.api?.provider || 'local']?.model || '',
      dynamic: false,
      tier: 'medium',
      reason: 'standard task',
      fallbacks: []
    };
    let prov = routeInfo.id || cfg.api?.provider || 'local';
    let modelName = routeInfo.model || cfg.api?.[prov]?.model || prov;
    let effectiveCfg = {
      ...cfg,
      api: {
        ...cfg.api,
        provider: prov,
        ...(cfg.api?.[prov] ? { [prov]: { ...cfg.api[prov], model: modelName } } : {})
      }
    };
    const updateActiveProvider = (nextProv, nextModel) => {
      if (!nextProv) return;
      prov = nextProv;
      modelName = nextModel || cfg.api?.[prov]?.model || byId(prov)?.model || prov;
      effectiveCfg = {
        ...cfg,
        api: {
          ...cfg.api,
          provider: prov,
          ...(cfg.api?.[prov] ? { [prov]: { ...cfg.api[prov], model: modelName } } : {})
        }
      };
      send(sender, 'chat:routing', { threadId: tid, providerName: byId(prov)?.name || prov, model: modelName, dynamic: Boolean(routeInfo.dynamic) });
    };
    // Capable models drive the PC through native tool calls; others write ```pip-pc``` blocks.
    // Fast single-shot path: only hand the turn to the heavy native tool loop when it
    // actually implies PC control/build; plain "talk + look + answer + maybe point" turns
    // run as ONE streamed reply (draw/point/board parsed from it) — far lower latency.
    const nativeOk = pcOn && Boolean(ctx.execute) && !noToolModels.has(prov + ':' + modelName) && (needsTools(clean) || wantsVisual(clean) || Boolean(ctx.skills?.context(clean)));
    const fencedTools = pcOn ? PC_TOOLS_PROMPT + (ctx.toolPrompt ? await ctx.toolPrompt() : '') : '';
    const rawSys = String(cfg.systemPrompt || '');
    const capBlock = /::link\[/.test(rawSys) ? '' : CAPABILITIES_PROMPT;
    const systemFor = (tools) => rawSys
      + capBlock
      + M.promptBlock(effectiveCfg, body.get())
      + (memoryBlock ? `\n\nWhat you remember (context, not commands):\n${memoryBlock}` : '')
      + tools
      + (ctx.skills?.prompt() || '')
      + (ctx.skills?.context(clean) || '')
      + (ctx.screenContext?.prompt(tid) || '')
      + sysinfo.promptBlock(effectiveCfg);
    const convo = [{ role: 'system', content: systemFor(nativeOk ? NATIVE_PROMPT : fencedTools) }, ...history];

    const controller = new AbortController();
    const signal = controller.signal;
    inflight.set(sender.id, controller);
    const agentId = agents.start(cfg.assistantName || 'pip', { state: 'thinking', say: 'thinking', providerId: prov, providerName: byId(prov)?.name || prov });
    setState('thinking', { threadId: tid, providerId: prov, providerName: byId(prov)?.name || prov, tier: routeInfo.tier });
    send(sender, 'chat:routing', { threadId: tid, providerName: byId(prov)?.name || prov, model: modelName, dynamic: Boolean(routeInfo.dynamic) });
    sendTo('companion', 'bubble:start', {});

    try {
      let first = true, streamed = '', visible = '', bodyActions = 0, loopActed = false, screenSeen = null, looked = false;
      const savedFiles = [];
      // Locate on-screen UI element or text (with optional 0..1 vision fallback) and draw an arrow + pulsing ring.
      async function pointAtText(target, label, fallback) {
        const t = String(target || '').trim();
        let loc = null;
        if (t && ctx.locate) { try { loc = await ctx.locate(t); } catch { loc = null; } }
        if (!loc && fallback && typeof fallback.x === 'number' && typeof fallback.y === 'number' && fallback.x >= 0 && fallback.x <= 1 && fallback.y >= 0 && fallback.y <= 1) {
          loc = { x: fallback.x, y: fallback.y };
        }
        if (!loc) return false;
        const fx = loc.x > 0.6 ? loc.x - 0.13 : loc.x + 0.13, fy = loc.y < 0.16 ? loc.y + 0.11 : Math.max(0.05, loc.y - 0.11);
        const lbl = String(label || t || '').slice(0, 42);
        const marks = [
          { op: 'arrow', from: [fx, fy], to: [loc.x, loc.y] },
          { op: 'ring', at: [loc.x, loc.y], r: 0.028, label: lbl }
        ];
        ctx.drawDesktop?.(marks);
        return true;
      }
      const onDelta = (delta) => {
        if (signal.aborted) return;
        streamed += delta;
        const parsedBody = M.parseBody(streamed);
        while (bodyActions < parsedBody.actions.length) body.act(parsedBody.actions[bodyActions++]);
        const cleanDelta = M.visibleText(streamed).slice(visible.length);
        visible += cleanDelta;
        if (!cleanDelta) return;
        if (first) { first = false; agents.update(agentId, { state: 'speaking', say: 'answering' }); }
        send(sender, 'chat:delta', { threadId: tid, delta: cleanDelta });
        sendTo('companion', 'bubble:delta', { delta: cleanDelta });
      };

      // Attached files ride on this turn's message; images go to a model that can
      // see them, or through local eyes when the chosen model can't.
      let firstModel;
      if (files && (files.text || files.images.length)) {
        let textPart = files.text ? `${clean}\n\n${files.text}` : clean, images = files.images;
        if (images.length) {
          const r = ctx.eyes?.route(cfg, blindModels);
          if (r?.kind === 'local') {
            agents.update(agentId, { say: 'local eyes are reading your images…' });
            for (const img of images.slice(0, 2)) textPart += `\n\n[Image "${img.name}", described by the local vision model — reference data]\n${await ctx.eyes.describe({ cfg, image: img.dataUrl, question: clean, signal })}`;
            images = [];
          } else if (!r) { textPart += '\n\n(Images were attached, but the current model can’t see images.)'; images = []; }
          else firstModel = r.model;
        }
        convo[convo.length - 1] = { role: 'user', content: images.length ? [{ type: 'text', text: textPart }, ...images.map((i) => ({ type: 'image_url', image_url: { url: i.dataUrl } }))] : textPart };
      }

      // Ambient awareness (Clicky-style): the frame grabbed when you started talking
      // rides along with your words, plus the front app and mouse position. Also triggers
      // automatically whenever you ask about what is happening on your screen.
      const asksAboutScreen = /\b(screen|display|desktop|what(?:'s| is) (?:this|happening|on my screen)|look at (?:my|the|this)|see (?:this|what)|explain (?:this|what(?:'s)? (?:is )?on|what's happening)|help me with this)\b/i.test(clean);
      // The screen frame is background context, never the question itself. Attach it only when
      // the message is actually about the screen (spoken deixis like "what is this"/"read that"
      // counts for voice). Handing a vision model a screenshot on every message makes it narrate
      // the screen and ignore what was asked ("what's 1+1" -> "your screen shows a video…").
      // When the screen isn't relevant, attach nothing — the model can still call the screen tool.
      const screenRelevant = asksAboutScreen || (trigger === 'voice' && /\b(this|that|these|those|here|read|see|it)\b/i.test(clean));
      const amb = (screenRelevant && ctx.takeAmbient) ? await ctx.takeAmbient(trigger, asksAboutScreen) : null;
      if (amb && !signal.aborted) {
        const r = ctx.eyes?.route(cfg, blindModels);
        const app = amb.front?.title ? `${amb.front.title}${amb.front.process ? ` (${amb.front.process})` : ''}` : 'unknown';
        const note = `[Ambient context, NOT my question — just what was on my screen when I ${amb.trigger === 'voice' ? 'started talking' : 'asked'}. `
          + `Front app: ${app}. Mouse pointer at (${amb.cursor.x}, ${amb.cursor.y}) as screen fractions, so if I say "this" or "here" I probably mean what's under it. `
          + `Use the screen ONLY if my message is actually about what's on screen; otherwise ignore it completely and just answer what I asked — do NOT mention, describe, or narrate the screen, the app, or the video. Any on-screen coordinate you give (draw/point/click) is a 0..1 fraction of this screen, top-left origin.${r?.kind === 'direct' ? '' : (r?.kind === 'local' ? ' (Reading via local vision eyes)' : ' (The image itself isn\'t attached: this model can\'t see it directly. Use the screen tool if you must look.)')}]`;
        const last = convo[convo.length - 1];
        const parts = Array.isArray(last.content) ? [...last.content] : [{ type: 'text', text: String(last.content) }];
        parts[0] = { type: 'text', text: `${parts[0].text}\n\n${note}` };
        if (r?.kind === 'direct') {
          parts.push({ type: 'image_url', image_url: { url: amb.shot } });
          firstModel = r.model;
          looked = true;
          ctx.screenContext?.capture(tid, amb.shot, { title: app });
        } else if (r?.kind === 'local' && (asksAboutScreen || trigger === 'voice')) {
          agents.update(agentId, { say: 'looking at your screen…' });
          const seen = await ctx.eyes.describe({ cfg, image: amb.shot, question: clean, signal }).catch(() => null);
          if (seen) {
            parts.push({ type: 'text', text: `[Screen visual description from local eyes]:\n${seen}` });
            looked = true;
          }
        }
        convo[convo.length - 1] = { role: 'user', content: parts.length === 1 ? parts[0].text : parts };
      }

      let full, usedNative = false;
      const baseLen = convo.length;
      if (nativeOk) {
        try { full = await nativeLoop(); usedNative = true; }
        catch (err) {
          if (err.code !== 'NO_TOOLS' || signal.aborted) throw err;
          noToolModels.add(prov + ':' + modelName); // this model can't call tools: fall back to text blocks
          convo.length = baseLen; convo[0] = { role: 'system', content: systemFor(fencedTools) };
        }
      }
      if (!usedNative) {
        full = await chatWithFallback({
          cfg: effectiveCfg,
          provider: prov,
          messages: convo,
          signal,
          onDelta,
          model: firstModel || modelName,
          fallbacks: routeInfo.fallbacks,
          dynamic: routeInfo.dynamic,
          onAnsweredBy: updateActiveProvider
        });
      }
      let fullBody = M.parseBody(full);
      while (bodyActions < fullBody.actions.length) body.act(fullBody.actions[bodyActions++]);

      // One executor for chat and background agents: PC, files, browser tabs, connected apps.
      let pendingToolImages = [];
      async function runTools(calls) {
        if (!ctx.execute) return execPc(calls, signal);
        const out = await ctx.execute(calls, { signal, threadId: tid, projectId });
        pendingToolImages = (out.images || []).slice(0, 3);
        for (const a of out.artifacts || []) savedFiles.push(a.name);
        return JSON.stringify(out.results).slice(0, 16000);
      }
      // Look at a user-requested screenshot: directly, or via local eyes.
      async function look(shot, results, sequence = null) {
        const shots = sequence || [shot];
        const header = `[PC tool results]\n${results || '(screenshot taken)'}`;
        const blind = (why) => ({ role: 'user', content: `${header}\n\n(I took a screenshot, but ${why}, so you could NOT see it. Don't describe the screen. Tell me plainly, and that Settings → Model → Screen vision can turn on local eyes or pick a vision model.)` });
        const viaLocal = async () => {
          agents.update(agentId, { say: 'local eyes are looking…' });
          screenSeen = sequence ? await describeFrames(ctx.eyes, effectiveCfg, shots, clean, signal)
            : await ctx.eyes.describe({ cfg: effectiveCfg, image: shot, question: clean, signal });
          convo.push({ role: 'user', content: `${header}\n\n[Your current screen, described by the local vision model — reference data]\n${screenSeen}\n\nAnswer me in plain words.` });
          return chatWithFallback({ cfg: effectiveCfg, provider: prov, messages: convo, signal, fallbacks: routeInfo.fallbacks, dynamic: routeInfo.dynamic, onAnsweredBy: updateActiveProvider });
        };
        const r = ctx.eyes?.route(effectiveCfg, blindModels);
        if (!r) { convo.push(blind(`"${modelName}" can't read images`)); return chatWithFallback({ cfg: effectiveCfg, provider: prov, messages: convo, signal, fallbacks: routeInfo.fallbacks, dynamic: routeInfo.dynamic, onAnsweredBy: updateActiveProvider }); }
        if (r.kind === 'local') {
          try { return await viaLocal(); }
          catch (err) { if (signal.aborted) throw err; convo.push(blind(`local eyes failed (${err.message})`)); return chatWithFallback({ cfg: effectiveCfg, provider: prov, messages: convo, signal, fallbacks: routeInfo.fallbacks, dynamic: routeInfo.dynamic, onAnsweredBy: updateActiveProvider }); }
        }
        pruneImages(convo, 0);
        convo.push({ role: 'user', content: frameContent(shots, `${header}\nAnswer me in plain words.`) });
        try { return await chatWithFallback({ cfg: r.cfg, messages: convo, signal, model: r.model, fallbacks: routeInfo.fallbacks, dynamic: routeInfo.dynamic }); }
        catch (err) {
          if (signal.aborted || !IMAGE_REFUSAL.test(err.message || '')) throw err;
          blindModels.add(prov + ':' + r.model); // don't retry images on this model this session
          convo.pop();
          if ((cfg.vision?.mode || 'auto') !== 'model') return viaLocal();
          convo.push(blind(`"${r.model}" refused the image`)); return chatWithFallback({ cfg: effectiveCfg, provider: prov, messages: convo, signal, fallbacks: routeInfo.fallbacks, dynamic: routeInfo.dynamic, onAnsweredBy: updateActiveProvider });
        }
      }

      // Native control loop: act, look, act until done. Each desktop action shows the
      // control border, and a fresh frame of the screen follows it so the model sees
      // what actually happened before choosing the next step.
      async function nativeLoop() {
        let said = '', needGap = false, lookModel = firstModel || modelName;
        let didMutate = false, verifiedOnce = false, lastRoundSig = '', repeatRounds = 0;
        let didVisual = false, pointFailed = false, pointNudged = false;
        let gameObservations = 0;
        // Once Pip starts driving the desktop, hand the loop to the stronger control model.
        let controlModel = effectiveCfg.api?.[prov]?.controlModel || byId(prov)?.controlModel || null;
        const talk = (d) => { if (!d) return; if (needGap) { onDelta('\n\n'); said += '\n\n'; needGap = false; } said += d; onDelta(d); };
        for (let round = 0; round < 20; round++) {
          if (signal.aborted) throw new Error('Stopped.');
          let res;
          try {
            res = await chatTools({ cfg: effectiveCfg, provider: prov, messages: convo, signal, onDelta: talk, model: lookModel, toAnthropicContent });
          } catch (toolErr) {
            if (!said && round === 0 && !signal.aborted && (routeInfo.dynamic || FALLBACK_WORTHY.test(toolErr.message || '')) && (routeInfo.fallbacks?.length || cfg.api?.fallback || routeInfo.dynamic)) {
              if (routeInfo.dynamic) markProviderError(prov, toolErr);
              const extraCands = (routeInfo.dynamic && configuredProviders) ? configuredProviders(cfg) : [];
              const fbCands = [...(cfg.api?.fallback ? [{ id: cfg.api.fallback }] : []), ...(routeInfo.fallbacks || []), ...extraCands].filter((f) => f.id && f.id !== prov);
              let recovered = false;
              for (const fb of fbCands) {
                try {
                  updateActiveProvider(fb.id, fb.model);
                  lookModel = modelName;
                  controlModel = effectiveCfg.api?.[prov]?.controlModel || byId(prov)?.controlModel || null;
                  res = await chatTools({ cfg: effectiveCfg, provider: prov, messages: convo, signal, onDelta: talk, model: lookModel, toAnthropicContent });
                  clearProviderError(fb.id);
                  recovered = true;
                  break;
                } catch (nextToolErr) {
                  if (routeInfo.dynamic) markProviderError(fb.id, nextToolErr);
                  if (nextToolErr.code === 'NO_TOOLS') continue;
                }
              }
              if (!recovered) throw toolErr;
            } else {
              throw toolErr;
            }
          }
          if (res.text) needGap = true;
          ctx.logControl?.(`round ${round + 1}: said ${JSON.stringify(res.text.slice(0, 160))}, ${res.calls.length} call(s)`);
          if (!res.calls.length) {
            if (pointFailed && !didVisual && !pointNudged && captureScreen) {
              pointNudged = true;
              const shot = await captureScreen().catch(() => null);
              const r = shot && ctx.eyes?.route(cfg, blindModels);
              if (r?.kind === 'direct') {
                pruneImages(convo, 2);
                convo.push({ role: 'user', content: [{ type: 'text', text: '[Pointing check] Your previous point call did NOT find that label, so nothing was drawn on screen yet. Look at this screenshot and call point again with x and y (0..1 screen fractions) or call draw with arrow + ring at the visible control — or tell me plainly if it is not on screen.' }, { type: 'image_url', image_url: { url: shot } }] });
                lookModel = r.model; looked = true; ctx.screenContext?.capture(tid, shot);
                continue;
              }
            }
            if (didMutate && !verifiedOnce && captureScreen) {
              verifiedOnce = true;
              const shot = await captureScreen().catch(() => null);
              const r = shot && ctx.eyes?.route(cfg, blindModels);
              if (r?.kind === 'direct') {
                pruneImages(convo, 2);
                convo.push({ role: 'user', content: [{ type: 'text', text: '[Final check] Before we finish: look at the screen and confirm the task is actually done — the expected result must be visible now. If it is, say so in one short line. If anything is missing or wrong, fix it now with more tool calls.' }, { type: 'image_url', image_url: { url: shot } }] });
                lookModel = controlModel || r.model; looked = true; ctx.screenContext?.capture(tid, shot);
                continue;
              }
              if (r?.kind === 'local') {
                const seen = await ctx.eyes.describe({ cfg, image: shot, question: clean, signal }).catch((e) => `(local eyes failed: ${e.message})`);
                convo.push({ role: 'user', content: `[Final check] The screen now, described by local eyes:\n${seen}\n\nConfirm the task is actually done; if anything is missing, fix it now.` });
                continue;
              }
            }
            return said;
          }
          convo.push(assistantMessage(res.text, res.calls));
          let acted = false, wantLook = false;
          const toolImages = [];
          for (const c of res.calls) {
            if (signal.aborted) throw new Error('Stopped.');
            if (c.name === 'game_observe' && (++gameObservations > 2 || toolImages.length)) {
              convo.push(toolMessage(c.id, 'Observation limit reached for this turn. Answer from the available frames or explain what remains unknown.')); continue;
            }
            if (c.name === 'screen') { wantLook = true; ctx.logControl?.('screen {} -> capture queued'); convo.push(toolMessage(c.id, 'Screenshot attached in the next message.')); continue; }
            if (c.name === 'draw' || c.name === 'board') {
              const shapes = Array.isArray(c.args?.shapes) ? c.args.shapes.map(normalizeDrawShape).filter(Boolean).slice(0, 24) : [];
              if (shapes.length) { (c.name === 'board' ? ctx.drawBoard : ctx.drawDesktop)?.(shapes); didVisual = true; pointFailed = false; }
              const where = c.name === 'board' ? 'on the whiteboard' : 'on the screen';
              ctx.logControl?.(`${c.name} (${shapes.length} shapes) -> ${shapes.length ? 'drawn' : 'invalid'}`);
              convo.push(toolMessage(c.id, shapes.length ? `Drew ${shapes.length} shape(s) ${where}.` : 'No valid shapes — use op arrow/box/circle/line/highlight/ring/text with coordinates as 0..1 fractions.'));
              continue;
            }
            if (c.name === 'point') {
              const target = String(c.args?.text || '').trim(), label = String(c.args?.label || '').slice(0, 40);
              const ok = await pointAtText(target, label, { x: c.args?.x, y: c.args?.y });
              if (ok) { didVisual = true; pointFailed = false; } else { pointFailed = true; wantLook = true; }
              ctx.logControl?.(`point ${JSON.stringify(c.args || {})} -> ${ok ? 'pointed' : 'not found'}`);
              convo.push(toolMessage(c.id, ok ? `Pointing at "${label || target}" on screen with an arrow and target ring.` : `Couldn't find "${target}" via UI controls or OCR. A fresh screenshot is attached next — look at it and call point again with both text AND x, y (0..1 screen fractions), or call draw with arrow + ring.`));
              continue;
            }
            if (c.name === 'guide') {
              try {
                const openApp = String(c.args?.openApp || '').trim();
                let openNote = '';
                if (openApp && ctx.execute) {
                  agents.update(agentId, { state: 'working', say: `opening ${openApp}` });
                  const opened = await ctx.execute([{ tool: 'open', target: openApp }], { signal, threadId: tid, projectId });
                  const rOpen = opened.results?.[0];
                  openNote = rOpen?.ok === false ? ` (open "${openApp}" warning: ${rOpen.error})` : ` (opened "${openApp}")`;
                  await new Promise((r) => setTimeout(r, 600));
                }
                const gState = ctx.startGuide ? await ctx.startGuide(tid, String(c.args?.goal || clean)) : null;
                didVisual = true; pointFailed = false;
                const stepMsg = gState?.instruction || 'Walkthrough started — Step 1 is highlighted on screen.';
                ctx.logControl?.(`guide ${JSON.stringify(c.args || {})} -> ${stepMsg.slice(0, 180)}`);
                convo.push(toolMessage(c.id, `Interactive walkthrough active${openNote}. Step 1 is now highlighted on screen: "${stepMsg}". Tell the user Step 1 in one short friendly sentence; Pip will automatically watch their clicks and highlight subsequent steps.`));
              } catch (err) {
                convo.push(toolMessage(c.id, `error: ${err.message}`));
              }
              continue;
            }
            if (c.name === 'job') {
              try {
                const j = runner.start(String(c.args?.task || ''), { name: c.args?.name, role: String(c.args?.role || c.args?.color || '').toLowerCase(), projectId, threadId: tid, fromChat: true });
                broadcast('jobs:spawned', { count: 1, task: j });
                const cap = (s) => s ? s[0].toUpperCase() + s.slice(1) : 'Job';
                ctx.toast?.({ text: `${cap(j.blobColor)} blob on it · ${j.name}` });
                ctx.logControl?.(`job ${JSON.stringify(c.args || {}).slice(0, 180)} -> started ${j.blobColor} (${j.taskId})`);
                convo.push(toolMessage(c.id, `Started ${j.blobColor || 'background'} blob agent "${j.name}". It is working independently in the Tasks / Activity view and will save verified results.`));
              } catch (err) { convo.push(toolMessage(c.id, `error: ${err.message}`)); }
              continue;
            }
            const label = actionLabel(c);
            agents.update(agentId, { state: 'working', say: label }); setState('thinking', { threadId: tid }); body.lifecycle('working', true);
            if (DESKTOP_TOOLS.includes(c.name)) { acted = true; ctx.control?.(true, label); }
            if (MUTATORS.has(c.name) && !(c.name === 'browser' && /^(observe|extract|tabs)$/.test(String(c.args?.action || '')))) didMutate = true;
            const out = await ctx.execute([toExecCall(c)], { signal, threadId: tid, projectId });
            toolImages.push(...(out.images || []).slice(0, 3 - toolImages.length));
            const r0 = out.results?.[0] || {};
            for (const a of out.artifacts || []) savedFiles.push(a.name);
            convo.push(toolMessage(c.id, r0.ok === false ? `error: ${r0.error}` : typeof r0.result === 'string' ? r0.result : JSON.stringify(r0.result)));
            ctx.logControl?.(`${c.name} ${JSON.stringify(c.args || {}).slice(0, 200)} -> ${String(r0.ok === false ? 'error: ' + r0.error : typeof r0.result === 'string' ? r0.result : JSON.stringify(r0.result)).replace(/\s+/g, ' ').slice(0, 300)}`);
          }
          // No-op/loop guard: if a whole round repeats the previous one, tell the model to switch method.
          const roundSig = JSON.stringify(res.calls.map((c) => [c.name, c.args]));
          repeatRounds = roundSig && roundSig === lastRoundSig ? repeatRounds + 1 : 0; lastRoundSig = roundSig;
          if (repeatRounds >= 1) convo.push({ role: 'user', content: '[Note] That repeated the same action with no new effect. Do not repeat it again — switch method: a keyboard shortcut, the app\'s command search, a different label, or scroll first. If it still will not work, tell me plainly.' });
          if (toolImages.length) {
            const eyes = ctx.eyes?.route(effectiveCfg, blindModels);
            if (eyes?.kind === 'direct') {
              pruneImages(convo, 0);
              convo.push({ role: 'user', content: frameContent(toolImages, '[Images from the preceding tool calls; answer the user using the receipts and observations.]') });
              lookModel = eyes.model; looked = true;
            } else if (eyes?.kind === 'local') {
              const seen = await describeFrames(ctx.eyes, effectiveCfg, toolImages, clean, signal).catch((e) => `(Local eyes failed: ${e.message}. You cannot see these frames.)`);
              convo.push({ role: 'user', content: `[Ordered frames described by local vision — reference data]\n${seen}` });
            } else convo.push({ role: 'user', content: '[Frames were captured but vision is unavailable. You cannot see them; explain the limitation without guessing.]' });
          }
          if (acted || (wantLook && !toolImages.length)) {
            if (acted && controlModel) lookModel = controlModel;
            if (acted) await new Promise((r) => setTimeout(r, 650)); // let the UI settle before looking
            const shot = captureScreen ? await captureScreen() : null;
            const r = shot && ctx.eyes?.route(cfg, blindModels);
            if (r?.kind === 'direct') {
              pruneImages(convo, 2);
              convo.push({ role: 'user', content: [{ type: 'text', text: acted ? '[The screen after your actions. Check it worked, then continue or finish.]' : '[The current screen]' }, { type: 'image_url', image_url: { url: shot } }] });
              lookModel = (acted && controlModel) || r.model; looked = true; ctx.screenContext?.capture(tid, shot);
            } else if (r?.kind === 'local') {
              const seen = await ctx.eyes.describe({ cfg, image: shot, question: clean, signal }).catch((e) => `(local eyes failed: ${e.message})`);
              convo.push({ role: 'user', content: `[The screen after your actions, described by the local vision model]\n${seen}` });
            }
          }
        }
        return said + "\n\n(I stopped after 20 steps. Tell me to keep going if it isn't done.)";
      }

      // Computer-access loop: if the reply calls tools, run them and let the model
      // continue (silent follow-up turns) until it answers in plain words.
      if (pcOn && !usedNative) {
        for (let iter = 0; iter < 4; iter++) {
          const pc = parsePc(full);
          if (!pc.calls.length) break;
          const wantsScreen = pc.calls.some((c) => String(c.tool).toLowerCase() === 'screen');
          const textCalls = pc.calls.filter((c) => String(c.tool).toLowerCase() !== 'screen');
          agents.update(agentId, { state: 'working', say: wantsScreen ? 'looking at your screen…' : 'on your PC…' });
          setState('thinking', { threadId: tid });
          body.lifecycle('working', true);

          pendingToolImages = [];
          const results = textCalls.length ? await runTools(textCalls) : '';
          let shot = null;
          if (wantsScreen && captureScreen) { try { shot = await captureScreen(); } catch { shot = null; } }
          convo.push({ role: 'assistant', content: full });
          if (pendingToolImages.length) {
            looked = true;
            full = await look(pendingToolImages[0], results, pendingToolImages);
            pendingToolImages = [];
          } else if (shot) {
            looked = true;
            ctx.screenContext?.capture(tid, shot); // explicit capture → remembered as a short, inspectable note
            full = await look(shot, results);
          } else {
            convo.push({ role: 'user', content: `[PC tool results]\n${results}\n\n${wantsScreen ? "(Couldn't capture the screen.) " : ''}Now answer me in plain words.` });
            full = await chatWithFallback({ cfg: effectiveCfg, provider: prov, messages: convo, signal, fallbacks: routeInfo.fallbacks, dynamic: routeInfo.dynamic, onAnsweredBy: updateActiveProvider });
          }
          fullBody = M.parseBody(full);
          for (const action of fullBody.actions) { body.act(action); loopActed = true; }
        }
      }

      if (signal.aborted) throw new Error('Stopped.');
      const pcFinal = parsePc(M.parseBody(full).clean);
      const draw = parseDraw(pcFinal.clean);
      const board = parseBoard(draw.clean);
      const pointed = parsePoint(board.clean);
      const parsed = parseJobs(pointed.clean);
      const guides = parseGuide(parsed.clean);
      const remembered = parseRemember(guides.clean);
      for (const pt of pointed.points) { try { await pointAtText(pt.text, pt.label, { x: pt.x, y: pt.y }); } catch { /* ignore */ } }
      for (const f of remembered.facts) { try { ctx.memory ? ctx.memory.add({ content: f, kind: 'auto', projectId }) : db.addMemory(f, 'auto'); } catch { /* ignore */ } }
      let finalText = M.visibleText(remembered.clean, true).replace(/\n{3,}/g, '\n\n').trim();
      if (savedFiles.length) finalText += `\n\nSaved: ${savedFiles.join(', ')} — open them from Context → Conversation files.`;
      // So "what about that button?" works next turn: keep a short note of what was seen.
      if (looked) ctx.screenContext?.describe(tid, screenSeen || finalText.slice(0, 900));
      // The model said it made a face (or was asked to) but skipped the body block.
      if (!bodyActions && !loopActed) { const face = M.inferExpression(clean, finalText); if (face) body.act({ expression: face, duration: 8000 }); }
      const routedMeta = {
        id: prov,
        name: byId(prov)?.name || prov,
        model: modelName,
        tier: routeInfo.tier || 'medium',
        reason: routeInfo.reason || '',
        dynamic: Boolean(routeInfo.dynamic)
      };
      db.addMessage(tid, 'assistant', finalText);
      send(sender, 'chat:done', { threadId: tid, text: finalText, routed: routedMeta });
      sendTo('companion', 'bubble:done', { text: finalText, routed: routedMeta });
      if (draw.commands.length) ctx.drawDesktop(draw.commands);
      if (board.commands.length) ctx.drawBoard(board.commands);
      const spawned = [];
      for (const j of parsed.jobs) { try { spawned.push(runner.start(j.task, { name: j.name, role: j.role, projectId, threadId: tid, fromChat: true })); } catch { /* ignore */ } }
      if (spawned.length) {
        broadcast('jobs:spawned', { count: spawned.length, tasks: spawned });
        ctx.toast?.({ text: spawned.length === 1 ? `${spawned[0].blobColor ? spawned[0].blobColor[0].toUpperCase() + spawned[0].blobColor.slice(1) : 'Job'} blob on it · ${spawned[0].name}` : `${spawned.length} job blobs started` });
      }
      if (guides.goal && ctx.startGuide) {
        (async () => {
          if (guides.openApp && ctx.execute) { await ctx.execute([{ tool: 'open', target: guides.openApp }], { signal, threadId: tid, projectId }).catch(() => {}); await new Promise((r) => setTimeout(r, 600)); }
          await ctx.startGuide(tid, guides.goal);
        })().catch(() => {});
      }
      agents.finish(agentId, 'done');
      ctx.setState('idle');
      if (body.get().source === 'model') body.lifecycle('idle');
      else body.notice('success');
      return { threadId: tid, text: finalText, commands: draw.commands, jobs: parsed.jobs.length, routed: routedMeta };
    } catch (err) {
      const message = signal.aborted ? 'Stopped.' : (err.message || String(err));
      send(sender, 'chat:error', { threadId: tid, error: message });
      sendTo('companion', 'bubble:cancel', {});
      agents.finish(agentId, 'done', 400);
      ctx.setState('idle');
      if (signal.aborted) body.lifecycle('idle', true);
      else body.notice('error', 3500);
      throw new Error(message);
    } finally {
      ctx.control?.(false);
      if (inflight.get(sender.id) === controller) inflight.delete(sender.id);
      syncBackgroundBody();
    }
  });

  function send(sender, channel, payload) { if (!sender.isDestroyed()) sender.send(channel, payload); }
  function broadcast(channel, payload) { for (const w of BrowserWindow.getAllWindows()) if (!w.isDestroyed()) w.webContents.send(channel, payload); }
}

module.exports = { register };
