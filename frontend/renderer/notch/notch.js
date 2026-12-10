'use strict';
const $ = (id) => document.getElementById(id);
const g = window.pip, M = window.Mascot, Cards = window.PipCards, Earcons = window.PipEarcons;
const notch = $('notch');
let expanded = false, interactive = false, currentState = 'idle', agents = [], greetUntil = 0;
let openTimer = null, closeTimer = null, toastTimer = null, latestBody = null, tab = 'home';
let providers = [], settings = null, jobs = [], wasDocked = false;
let quickLocked = false, quickBusy = false, quickThreadId = null, quickBuffer = '', quickOpenedAt = 0, quickReqSeq = 0;
let suppressHoverUntil = 0;

Earcons?.configure({ enabled: () => settings?.companion?.sounds !== false });
Earcons?.bindClicks(document);

const HOLD_MS = 900;
const SVG_NS = 'http://www.w3.org/2000/svg';
const holdRing = document.createElementNS(SVG_NS, 'svg');
holdRing.setAttribute('class', 'hold-ring');
holdRing.setAttribute('viewBox', '0 0 36 36');
holdRing.setAttribute('width', '15'); holdRing.setAttribute('height', '15');
const mkCircle = (cls) => { const c = document.createElementNS(SVG_NS, 'circle'); c.setAttribute('class', cls); c.setAttribute('cx', '18'); c.setAttribute('cy', '18'); c.setAttribute('r', '15.5'); return c; };
const hrFill = mkCircle('hr-fill');
holdRing.append(mkCircle('hr-track'), hrFill);
holdRing.style.display = 'none';
document.body.appendChild(holdRing);
const HR_C = 2 * Math.PI * 15.5;
hrFill.style.strokeDasharray = HR_C.toFixed(2);
hrFill.style.strokeDashoffset = HR_C.toFixed(2);
let holdRaf = 0, holdStart = 0, holdRelX = 0, holdRelY = 0, holdActive = false;
function placeHold() {
  const rn = notch.getBoundingClientRect();
  holdRing.style.transform = `translate(${Math.round(rn.left + holdRelX + 13)}px, ${Math.round(rn.top + holdRelY + 9)}px)`;
}
const prefersReducedMotion = () => Boolean(window.matchMedia?.('(prefers-reduced-motion: reduce)').matches);
function startHold(x, y) {
  const rn = notch.getBoundingClientRect();
  holdRelX = Math.max(0, Math.min(rn.width || 88, x - rn.left));
  holdRelY = Math.max(0, Math.min(rn.height || 7, y - rn.top));
  holdStart = performance.now();
  if (!holdActive) {
    holdActive = true;
    reportHitRegion();
  }
  holdRing.style.display = 'block'; hrFill.style.strokeDashoffset = HR_C.toFixed(2); placeHold();
  requestAnimationFrame(() => holdRing.classList.add('on'));
  cancelAnimationFrame(holdRaf);
  if (prefersReducedMotion()) { hrFill.style.strokeDashoffset = '0'; holdRaf = 0; return; }
  const step = () => {
    const p = Math.min(1, (performance.now() - holdStart) / HOLD_MS);
    hrFill.style.strokeDashoffset = (HR_C * (1 - p)).toFixed(2);
    placeHold();
    holdRaf = (p < 1 && openTimer) ? requestAnimationFrame(step) : 0;
  };
  holdRaf = requestAnimationFrame(step);
}
function moveHold(x, y) {
  const rn = notch.getBoundingClientRect();
  holdRelX = Math.max(0, Math.min(rn.width || 88, x - rn.left));
  holdRelY = Math.max(0, Math.min(rn.height || 7, y - rn.top));
  if (holdRing.style.display !== 'none') placeHold();
}
function stopHold() {
  cancelAnimationFrame(holdRaf); holdRaf = 0;
  holdRing.classList.remove('on');
  hrFill.style.strokeDashoffset = HR_C.toFixed(2);
  if (holdActive) {
    holdActive = false;
    reportHitRegion();
  }
  setTimeout(() => { if (holdRaf === 0 && !holdRing.classList.contains('on')) holdRing.style.display = 'none'; }, 140);
}

const LABELS = {
  idle: 'Here with you', listening: 'Listening…', thinking: 'Thinking it through',
  working: 'On it', approval: 'Needs your approval', speaking: 'Talking with you', error: 'Something went wrong · open settings'
};
const ICON_OPEN = '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M7 17 17 7M9 7h8v8"/></svg>';
const SVG_ICONS = {
  run: '<svg viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><path d="M7.6 5.4c0-1.05 1.16-1.69 2.05-1.14l10.1 6.35c.84.53.84 1.75 0 2.28L9.65 19.24c-.89.55-2.05-.09-2.05-1.14V5.4Z"/></svg>',
  pause: '<svg viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><rect x="6.5" y="5" width="4.2" height="14" rx="1.5"/><rect x="13.3" y="5" width="4.2" height="14" rx="1.5"/></svg>',
  stop: '<svg viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><rect x="6" y="6" width="12" height="12" rx="2.6"/></svg>',
  check: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="m5 12.5 4.5 4.5 9.5-9.5"/></svg>',
  close: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.3" stroke-linecap="round" aria-hidden="true"><path d="M7 7l10 10M17 7 7 17"/></svg>',
  alert: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.6" stroke-linecap="round" aria-hidden="true"><path d="M12 7v6m0 4h.01"/></svg>'
};
const TERMINAL = new Set(['done', 'failed', 'stopped', 'interrupted']);
const BLOBS = {
  red: '#ff5c5c',
  yellow: '#f5c542',
  green: '#38d26b',
  orange: '#ff9f43',
  purple: '#a78bfa',
  cyan: '#38bdf8',
  pink: '#f472b6',
  blue: '#4c8dff'
};
const BLOB_FILTERS = {
  red: 'hue-rotate(148deg) saturate(1.55) brightness(1.03)',
  yellow: 'hue-rotate(205deg) saturate(1.75) brightness(1.12)',
  green: 'hue-rotate(285deg) saturate(1.38) brightness(1.04)',
  orange: 'hue-rotate(176deg) saturate(1.68) brightness(1.06)',
  purple: 'hue-rotate(58deg) saturate(1.38) brightness(1.04)',
  cyan: 'hue-rotate(335deg) saturate(1.35) brightness(1.08)',
  pink: 'hue-rotate(112deg) saturate(1.55) brightness(1.06)',
  blue: 'hue-rotate(0deg) saturate(1.15) brightness(1.02)'
};
const BLOB_KEYS = ['red', 'yellow', 'green', 'orange', 'purple', 'cyan', 'pink', 'blue'];
const MASCOT_NAMES = {
  red: 'Fenrir',
  yellow: 'Baldr',
  green: 'Freya',
  orange: 'Heimdall',
  purple: 'Skadi',
  cyan: 'Mimir',
  pink: 'Idunn',
  blue: 'Tyr'
};
const HEX_TO_BLOB = {
  '#ff5c5c': 'red', '#ff5f57': 'red',
  '#f5c542': 'yellow', '#ffd34e': 'yellow',
  '#38d26b': 'green', '#35c759': 'green',
  '#ff9f43': 'orange',
  '#a78bfa': 'purple',
  '#38bdf8': 'cyan', '#5ac8fa': 'cyan',
  '#f472b6': 'pink',
  '#4c8dff': 'blue'
};
const MASCOT_ROOT = '../../../assets/mascot';
const MOOD_ART = {
  working: `${MASCOT_ROOT}/anim/thinking-extra.gif`,
  approval: `${MASCOT_ROOT}/anim/exclamation.gif`,
  done: `${MASCOT_ROOT}/expr/proud.svg`,
  failed: `${MASCOT_ROOT}/expr/sad.svg`,
  paused: `${MASCOT_ROOT}/expr/sleepy.svg`,
  idle: `${MASCOT_ROOT}/expr/neutral.svg`
};

function resolveBlobKey(item, fallbackIdx = 0) {
  const d = item?.details || item || {};
  const raw = String(d.blobColor || d.role || '').toLowerCase();
  if (BLOBS[raw]) return raw;
  if (raw === 'research') return 'red';
  if (raw === 'deploy') return 'yellow';
  if (raw === 'code') return 'green';
  if (raw === 'ops') return 'orange';
  if (raw === 'design') return 'purple';
  if (raw === 'data') return 'cyan';
  if (raw === 'qa') return 'pink';
  if (raw === 'sync') return 'blue';
  const hex = String(d.color || item?.color || '').toLowerCase();
  if (HEX_TO_BLOB[hex]) return HEX_TO_BLOB[hex];
  return BLOB_KEYS[fallbackIdx % BLOB_KEYS.length];
}

function assignUniqueColors(items = []) {
  const used = new Set();
  const map = new Map();
  items.forEach((item, idx) => {
    let key = resolveBlobKey(item, idx);
    if (used.has(key) && used.size < BLOB_KEYS.length) {
      const free = BLOB_KEYS.find((k) => !used.has(k));
      if (free) key = free;
    }
    used.add(key);
    if (item?.id) map.set(item.id, key);
  });
  return map;
}

function makeBlob(colorKey, mood = 'working') {
  const key = BLOBS[colorKey] ? colorKey : 'red';
  const wrap = document.createElement('span');
  wrap.className = `job-blob blob-${key}`;
  wrap.dataset.mood = mood;
  wrap.dataset.color = key;
  wrap.setAttribute('aria-hidden', 'true');
  wrap.style.setProperty('--blob', BLOBS[key]);
  wrap.style.setProperty('--mascot-filter', BLOB_FILTERS[key] || BLOB_FILTERS.red);
  const body = document.createElement('span'); body.className = 'job-blob-body';
  const img = document.createElement('img');
  img.className = 'job-mascot-img';
  img.alt = '';
  img.draggable = false;
  if (window.PixelMascot) window.PixelMascot.mount(img, { fitParent: true }).apply(window.PixelMascot.moodArt(mood));
  else img.src = MOOD_ART[mood] || MOOD_ART.working;
  const eyes = document.createElement('span'); eyes.className = 'job-blob-eyes';
  eyes.append(document.createElement('i'), document.createElement('i'));
  body.append(img, eyes);
  const prop = document.createElement('span'); prop.className = 'job-blob-prop';
  if (mood === 'approval') prop.innerHTML = SVG_ICONS.alert;
  else if (mood === 'done') prop.innerHTML = SVG_ICONS.check;
  else if (mood === 'failed') prop.innerHTML = SVG_ICONS.close;
  else if (mood === 'paused') prop.innerHTML = SVG_ICONS.pause;
  wrap.append(body, prop);
  return wrap;
}

function transportState(task, shiftHeld = false) {
  const d = task?.details || {}, phase = d.phase || task?.status || 'queued';
  if (['paused', 'interrupted', 'stopped', 'failed', 'done'].includes(phase)) {
    if (shiftHeld && (phase === 'paused' || phase === 'interrupted')) return 'stop';
    return 'run';
  }
  if (shiftHeld || ['queued', 'planning', 'waiting_approval'].includes(phase)) {
    return 'stop';
  }
  return 'pause';
}

function createNotchTransportBtn(task) {
  const btn = document.createElement('button');
  btn.type = 'button';
  let currentMode = transportState(task, false);
  const applyMode = (mode) => {
    currentMode = mode;
    btn.dataset.mode = mode;
    btn.className = `task-ctl task-transport-btn state-${mode}`;
    btn.innerHTML = SVG_ICONS[mode] || SVG_ICONS.run;
    const phase = task?.details?.phase || task?.status || 'queued';
    const label = mode === 'pause'
      ? 'Pause task (Shift+click or right-click to stop)'
      : mode === 'stop'
        ? 'Stop task'
        : (phase === 'paused' || phase === 'interrupted')
          ? 'Resume task (Right-click to stop)'
          : 'Run task';
    btn.title = label;
    btn.setAttribute('aria-label', label);
  };
  applyMode(currentMode);
  btn.onmousemove = (e) => {
    const next = transportState(task, Boolean(e?.shiftKey));
    if (next !== currentMode) applyMode(next);
  };
  btn.onmouseleave = () => {
    const next = transportState(task, false);
    if (next !== currentMode) applyMode(next);
  };
  btn.oncontextmenu = (e) => {
    e.preventDefault();
    e.stopPropagation();
    const phase = task?.details?.phase || task?.status || 'queued';
    if (TERMINAL.has(phase)) return;
    applyMode('stop');
    g.stopJob?.(task.id).catch(() => {});
  };
  btn.onclick = (e) => {
    e.stopPropagation();
    const mode = transportState(task, Boolean(e?.shiftKey));
    if (mode === 'pause') {
      applyMode('run');
      g.pauseJob?.(task.id).catch(() => {});
    } else if (mode === 'stop') {
      applyMode('run');
      g.stopJob?.(task.id).catch(() => {});
    } else {
      applyMode('pause');
      g.resumeJob?.(task.id).catch(() => {});
    }
  };
  return btn;
}

const mascotViews = {};
function setMascot(art) {
  if (!art) return;
  const el = $('mascot');
  if (!el) return;
  if (!mascotViews.mascot) {
    mascotViews.mascot = window.PixelMascot ? window.PixelMascot.mount(el, { px: 26 })
      : (window.PipBlob ? window.PipBlob.mountMascot(el, { size: 26 }) : null);
  }
  if (mascotViews.mascot && mascotViews.mascot.apply) mascotViews.mascot.apply(art);
  else if (el.getAttribute('src') !== art.src) el.src = art.src;
}
function activeAgents() { return agents.filter((a) => !['done', 'stopped', 'failed', 'error'].includes(a.state)); }
function pendingApprovals() { return jobs.filter((t) => (t.details?.phase || t.status) === 'waiting_approval'); }

function updateLabel() {
  const active = activeAgents(), approvals = pendingApprovals();
  const count = Math.max(active.length, approvals.length);
  const shown = approvals.length ? 'approval' : (currentState === 'idle' && active.length ? 'working' : currentState);
  if (notch.dataset.state !== shown) { notch.dataset.state = shown; bump(); }
  const text = approvals.length
    ? (approvals[0].details?.pendingApproval?.kind === 'multi_ai'
        ? (approvals[0].details?.pendingApproval?.label || 'Use more of your AIs to finish this task?')
        : `${approvals[0].details?.name || 'Task'} needs approval`)
    : currentState !== 'idle'
      ? (LABELS[currentState] || 'On it')
      : active.length ? `${active.length} ${active.length === 1 ? 'task' : 'tasks'} in progress` : LABELS.idle;
  if (!(Date.now() < greetUntil && currentState === 'idle' && !approvals.length)) $('sub').textContent = text;
  { const ht = $('heroTitle'); if (ht) ht.textContent = text; }
  { const tl = $('talkLabel'); if (tl) tl.textContent = currentState === 'listening' ? 'Send' : 'Talk'; }
  if ($('pillBadge')) { $('pillBadge').hidden = !count; $('pillBadge').textContent = String(count); }
}

function bump() { if (expanded) return; notch.classList.remove('bump'); void notch.offsetWidth; notch.classList.add('bump'); }

let voiceActive = false, voiceClosing = false, voiceCloseTimer = null;
let vizRaf = 0, vizBars = [], voiceLevel = 0, voiceTarget = 0;
const VIZ_BARS = 11;
function buildViz() {
  const host = $('voiceViz');
  if (!host || vizBars.length) return;
  for (let i = 0; i < VIZ_BARS; i++) { const b = document.createElement('i'); b.className = 'voice-bar'; host.appendChild(b); vizBars.push(b); }
}
function stopViz() { cancelAnimationFrame(vizRaf); vizRaf = 0; for (const b of vizBars) b.style.height = '3px'; }
function startViz() {
  if (vizRaf || prefersReducedMotion()) return;
  const mid = (VIZ_BARS - 1) / 2;
  const tick = () => {
    voiceLevel += (voiceTarget - voiceLevel) * 0.35;
    const speaking = currentState === 'speaking';
    const floor = speaking ? 0.28 : 0.07;
    const lvl = Math.max(floor, voiceLevel);
    const t = performance.now() / 1000;
    for (let i = 0; i < vizBars.length; i++) {
      const falloff = 1 - Math.abs(i - mid) / mid * 0.4;
      const wob = 0.5 + 0.5 * Math.sin(t * (5.5 + i * 1.6) + i * 1.3);
      const spike = Math.pow(wob, 1.6);
      const drive = currentState === 'listening' ? (0.35 + 0.65 * spike) : spike;
      const h = 2 + lvl * falloff * drive * 23;
      vizBars[i].style.height = h.toFixed(1) + 'px';
    }
    if (currentState === 'listening') voiceTarget *= 0.9;
    vizRaf = requestAnimationFrame(tick);
  };
  vizRaf = requestAnimationFrame(tick);
}
function setVoiceLevel(lvl) {
  if (typeof lvl !== 'number' || !isFinite(lvl)) return;
  voiceTarget = Math.max(voiceTarget, Math.min(1, lvl));
}
function setVoiceMode(on) {
  if (on === voiceActive) return;
  voiceActive = on;
  clearTimeout(voiceCloseTimer); voiceCloseTimer = null;
  if (on) {
    voiceClosing = false;
    buildViz(); startViz();
    if (!expanded) notch.classList.add('voice');
    reportHitRegion();
  } else {
    notch.classList.remove('voice');
    voiceClosing = true;
    reportHitRegion();
    const delay = notch.classList.contains('instant') ? 0 : 480;
    voiceCloseTimer = setTimeout(() => {
      voiceClosing = false; voiceCloseTimer = null;
      stopViz(); voiceTarget = voiceLevel = 0;
      reportHitRegion();
    }, delay);
  }
}

function showToast(payload) {
  const text = String(payload?.text || '').trim();
  if (!text) return;
  greetUntil = Date.now() + 4200;
  $('sub').textContent = text;
  bump();
  const pt = $('panelToast');
  pt.textContent = text;
  pt.className = 'panel-toast' + (payload?.kind === 'warn' ? ' warn' : '');
  const onClick = typeof payload?.onClick === 'function' ? payload.onClick : null;
  pt.onclick = onClick ? (e) => { e.stopPropagation(); onClick(); } : null;
  pt.onkeydown = onClick ? (e) => { if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); onClick(); } } : null;
  if (onClick) { pt.setAttribute('role', 'button'); pt.tabIndex = 0; pt.style.cursor = 'pointer'; }
  else { pt.removeAttribute('role'); pt.removeAttribute('tabindex'); pt.style.cursor = ''; }
  pt.hidden = false;
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => { pt.hidden = true; pt.onclick = pt.onkeydown = null; updateLabel(); }, payload?.durationMs || 4200);
}

function handleLiveEvent(evt) {
  if (!evt) return;
  if (evt.type === 'meeting') {
    const text = evt.pillText || `Meeting: ${evt.title}`;
    $('sub').style.cursor = '';
    $('sub').onclick = null;
    greetUntil = Date.now() + 8000;
    $('sub').textContent = text;
    bump();
    const join = evt.joinUrl ? async () => {
      try { await g.openExternalUrl?.(evt.joinUrl); }
      catch { showToast({ text: 'Could not open the meeting link. Check the meeting details and try again.', kind: 'warn' }); }
    } : null;
    showToast({ text: join ? `${text}, click to join` : text, kind: 'info', onClick: join, durationMs: join ? 8000 : 0 });
  } else if (evt.type === 'morning') {
    greetUntil = Date.now() + 6500;
    $('sub').textContent = `${evt.weather || 'Morning!'} · ${evt.activeTasks} tasks`;
    bump();
    showToast({ text: `Morning: ${evt.text}`, kind: 'info' });
  } else if (evt.type === 'dictionary') {
    showToast({ text: evt.title || `Learned: "${evt.word}"`, kind: 'info' });
  } else if (evt.type === 'integration') {
    showToast({ text: evt.title || `Connect ${evt.name}`, kind: 'info' });
  }
}

function applyState(s) {
  const next = s?.state || 'idle';
  if (next === 'listening' && currentState !== 'listening') Earcons?.play('listen');
  currentState = next;
  if (!latestBody) setMascot(M.forState(currentState));
  updateLabel();
  updateStatusCircle();
  setVoiceMode(next === 'listening' || next === 'speaking');
  if (pet) pet.setBusy(petBusy());
}
function applyBody(body) {
  latestBody = body;
  setMascot(M.forBody ? M.forBody(body) : M.forState(body?.state || currentState));
}
function updateStatusCircle() {
  const circle = $('headStatusCircle');
  if (!circle) return;
  circle.dataset.state = currentState;
  const titles = {
    idle: 'pip · ready',
    listening: 'pip · listening…',
    thinking: 'pip · thinking…',
    speaking: 'pip · speaking…',
    working: 'pip · on it…',
    approval: 'pip · needs approval',
    error: 'pip · something went wrong, check settings'
  };
  const desc = titles[currentState] || 'pip';
  circle.title = desc;
  circle.setAttribute('aria-label', desc);
}

function updateModel() {
  if (!settings) return;
  Earcons?.setEnabled(settings.companion?.sounds !== false);
  const isDyn = settings.api?.routingMode === 'dynamic' || settings.api?.provider === 'dynamic';
  const id = settings.api?.provider && settings.api.provider !== 'dynamic' ? settings.api.provider : 'local';
  const slot = settings.api?.[id] || {};
  const p = providers.find((v) => v.id === id) || { name: id };
  const model = slot.model || p.model || '';
  { const hm = $('heroModel'); if (hm) hm.textContent = isDyn
    ? 'Dynamic · Auto model'
    : (id === 'local' ? `${model || 'Ollama'} · on your PC` : `${model || 'Model'} · ${p.name}`); }
  if ($('headModeBtn')) $('headModeBtn').dataset.mode = isDyn ? 'dynamic' : 'single';
  if ($('headModeLabel')) {
    $('headModeLabel').textContent = isDyn
      ? 'dynamic ai'
      : (id === 'local' ? 'local ai' : String(p.name || id).toLowerCase());
  }
  const squadId = settings.squad_pack_id || settings.mascot?.squadPack || 'classicClouds';
  const squad = M?.getSquad ? M.getSquad(squadId) : null;
  if (squad) {
    notch.style.setProperty('--accent', squad.accent);
    if ($('mascot')) $('mascot').style.filter = squad.filter !== 'none' ? squad.filter : '';
    if ($('heroMascot')) $('heroMascot').style.filter = squad.filter !== 'none' ? squad.filter : '';
  }
}

function syncQuickHeight() {
  const hasReply = tab === 'quick' && Boolean($('quickReply').textContent.trim());
  notch.classList.toggle('quick-has-reply', hasReply);
}

function focusQuickInput(selectAll = false) {
  const inp = $('quickInput');
  if (!inp) return;
  inp.focus();
  if (selectAll) inp.select();
  requestAnimationFrame(() => {
    if (expanded && tab === 'quick') {
      inp.focus();
      if (selectAll) inp.select();
    }
  });
}

function selectTab(next, { selectAll = false, focus = true } = {}) {
  const prev = tab;
  tab = next;
  for (const b of document.querySelectorAll('.tab')) { const on = b.dataset.tab === next; b.classList.toggle('active', on); b.setAttribute('aria-selected', String(on)); }
  for (const v of document.querySelectorAll('.view')) v.hidden = v.dataset.view !== next;
  notch.classList.toggle('quick-active', next === 'quick');
  notch.classList.toggle('intg-active', next === 'integrations');
  notch.classList.toggle('np-active', next === 'nowplaying');
  const hb = $('headBackBtn');
  if (hb) hb.hidden = (next === 'home');
  if (next === 'integrations') { refreshIntegrations(); refreshSpotify(); }
  if (next === 'nowplaying') { refreshSpotify(); refreshNowPlaying(); }
  if (next === 'quick' && focus) {
    quickLocked = true;
    quickOpenedAt = Date.now();
    focusQuickInput(selectAll);
    g.setNotchFocus?.(true).then(() => focusQuickInput(selectAll)).catch(() => focusQuickInput(selectAll));
  } else if (next === 'integrations' && focus) {
    quickLocked = true;
    g.setNotchFocus?.(true).catch(() => {});
  } else if ((prev === 'quick' || prev === 'integrations') && quickLocked) {
    quickLocked = false;
    g.setNotchFocus?.(false).catch(() => {});
  }
  syncQuickHeight();
  reportHitRegion(true);
}

function renderQuickReply(text, muted = false) {
  const box = $('quickReply');
  box.classList.toggle('muted', muted);
  if (!text) { box.replaceChildren(); syncQuickHeight(); return; }
  if (Cards?.renderTokens) {
    box.replaceChildren(Cards.renderTokens(text, { openUrl: (url) => g.openExternalUrl?.(url).catch(() => {}) }));
  } else {
    box.textContent = text;
  }
  syncQuickHeight();
}

let orbOpen = false, orbCloseTimer = null, hoveredMascotKey = null;

function activeWorkingJobs() {
  return jobs.filter((t) => {
    const phase = t.details?.phase || t.status || 'queued';
    return !TERMINAL.has(phase) && phase !== 'paused';
  }).slice(0, 8);
}

function fileChip(file) {
  const chip = document.createElement('button'); chip.className = 'task-file'; chip.textContent = file.name || 'file';
  chip.title = 'Click to open · drag out to save it anywhere'; chip.draggable = true;
  chip.addEventListener('click', (e) => { e.stopPropagation(); g.openArtifact(file.id).catch(() => {}); });
  chip.addEventListener('dragstart', (e) => { e.preventDefault(); g.dragArtifact(file.id).catch(() => {}); });
  return chip;
}

function workingMascotEntries() {
  const entries = [];
  const tasks = activeWorkingJobs();
  const colorMap = assignUniqueColors(tasks);
  const usedColors = new Set();

  for (let i = 0; i < tasks.length; i++) {
    const task = tasks[i];
    const d = task.details || {};
    const phase = d.phase || task.status || 'queued';
    const waiting = phase === 'waiting_approval' && d.pendingApproval;
    const blobKey = colorMap.get(task.id) || resolveBlobKey(task, i);
    usedColors.add(blobKey);
    const nordicName = d.mascotName || MASCOT_NAMES[blobKey] || 'Fenrir';
    const mood = waiting ? 'approval' : 'working';
    const plan = d.plan || [];
    const stepNum = Math.min((d.step || 0) + 1, Math.max(plan.length, 1));
    const stepPrefix = plan.length && !waiting ? `${stepNum}/${plan.length} · ` : '';
    const isMultiAi = waiting && d.pendingApproval?.kind === 'multi_ai';
    const description = waiting
      ? (isMultiAi ? `${d.pendingApproval.label} ${d.pendingApproval.why || ''}`.trim() : (d.pendingApproval.why || 'Approve desktop action?'))
      : stepPrefix + (d.currentAction || task.prompt || phase);
    entries.push({
      key: 'task-' + task.id,
      taskId: task.id,
      threadId: task.thread_id,
      nordicName,
      title: d.name || task.prompt || 'Background task',
      providerName: d.activeProviderName || d.providerName || '',
      description,
      blobKey,
      hex: BLOBS[blobKey] || BLOBS.red,
      mood,
      live: true,
      waitingApproval: Boolean(waiting),
      isMultiAi: Boolean(isMultiAi),
      plan,
      step: d.step || 0,
      done: false,
      files: (d.artifacts || []).filter((a) => a.id)
    });
  }

  const active = activeAgents();
  active.forEach((a, idx) => {
    if (a.taskId && !a.parentTaskId && entries.some((e) => e.taskId === a.taskId)) return;
    let blobKey = resolveBlobKey(a, entries.length + idx);
    if (usedColors.has(blobKey) && usedColors.size < BLOB_KEYS.length) {
      const free = BLOB_KEYS.find((k) => !usedColors.has(k)) || blobKey;
      blobKey = free;
    }
    usedColors.add(blobKey);
    const nordicName = a.mascotName || MASCOT_NAMES[blobKey] || 'Skadi';
    entries.push({
      key: 'agent-' + (a.id || idx),
      taskId: a.taskId || a.parentTaskId || null,
      threadId: a.threadId || null,
      nordicName,
      title: a.name || 'Background task',
      providerName: a.providerName || '',
      description: a.say || a.state || 'Working…',
      blobKey,
      hex: BLOBS[blobKey] || BLOBS.blue,
      mood: a.state === 'waiting' ? 'approval' : 'working',
      live: true,
      waitingApproval: false,
      isMultiAi: false,
      plan: [],
      step: 0,
      done: false,
      files: []
    });
  });

  return entries.sort((a, b) => Number(b.waitingApproval) - Number(a.waitingApproval));
}

function renderHoveredMascotJob(entry, anchorEl = null) {
  const card = $('sideMascotJobCard');
  if (!card) return;
  card.replaceChildren();

  for (const btn of document.querySelectorAll('.side-mascot-item')) {
    btn.classList.toggle('active', btn.dataset.key === entry?.key);
  }

  if (!entry) {
    card.classList.remove('visible');
    card.hidden = true;
    return;
  }

  const dock = $('sideMascotDock');
  const targetBtn = anchorEl || document.querySelector(`.side-mascot-item[data-key="${entry.key}"]`);
  if (dock && targetBtn) {
    const dockRect = dock.getBoundingClientRect();
    const btnRect = targetBtn.getBoundingClientRect();
    if (dockRect.height > 0 && btnRect.height > 0) {
      const topPx = Math.max(0, Math.round(btnRect.top - dockRect.top - 4));
      card.style.setProperty('--flyout-top', `${topPx}px`);
    }
  }

  card.hidden = false;
  card.classList.add('visible');
  card.style.setProperty('--job-color', entry.hex);

  const top = document.createElement('div');
  top.className = 'side-mascot-job-top';

  const left = document.createElement('div');
  left.className = 'side-mascot-job-left';
  const dot = document.createElement('span');
  dot.className = 'side-mascot-job-dot';
  const name = document.createElement('div');
  name.className = 'side-mascot-job-name';
  name.textContent = String(entry.nordicName || 'helper').toLowerCase();
  left.append(dot, name);
  top.append(left);

  if (entry.providerName || entry.role) {
    const prov = document.createElement('span');
    prov.className = 'side-mascot-job-prov';
    const tag = entry.role ? `${entry.role} · ${entry.providerName || 'local'}` : (entry.providerName || 'background');
    prov.textContent = tag.toLowerCase();
    top.append(prov);
  }

  const title = document.createElement('div');
  title.className = 'side-mascot-job-title';
  title.textContent = entry.title;

  const desc = document.createElement('div');
  desc.className = 'side-mascot-job-desc';
  desc.textContent = entry.description;
  card.append(top, title, desc);

  if (entry.plan.length > 0 && !entry.waitingApproval) {
    const prog = document.createElement('div');
    prog.className = 'notch-task-progress';
    const fill = document.createElement('div');
    fill.className = 'notch-task-progress-fill';
    fill.style.background = entry.hex;
    const pct = Math.min(95, Math.max(14, Math.round(((entry.step || 0) + 0.5) / entry.plan.length * 100)));
    fill.style.width = `${pct}%`;
    prog.append(fill);
    card.append(prog);
  }

  if (entry.waitingApproval && entry.taskId) {
    const row = document.createElement('div');
    row.className = 'task-approvals';
    const allow = document.createElement('button');
    allow.className = 'task-approve';
    allow.textContent = entry.isMultiAi ? 'Use all AIs' : 'Allow';
    allow.onclick = (e) => { e.stopPropagation(); g.approveJob?.(entry.taskId).catch(() => {}); };
    const deny = document.createElement('button');
    deny.className = 'task-deny';
    deny.textContent = entry.isMultiAi ? 'Just primary' : 'Skip';
    deny.onclick = (e) => { e.stopPropagation(); g.denyJob?.(entry.taskId).catch(() => {}); };
    row.append(allow, deny);
    card.append(row);
  } else if (entry.files?.length) {
    const row = document.createElement('div');
    row.className = 'task-files';
    for (const f of entry.files.slice(0, 2)) row.append(fileChip(f));
    card.append(row);
  }
}

function renderAgents() {
  const dock = $('sideMascotDock');
  const orb = $('sideMascotOrb');
  const row = $('sideMascotRow');
  if (!dock || !orb || !row) return;

  const entries = workingMascotEntries();
  if (!entries.length) {
    dock.hidden = true;
    dock.classList.add('is-hidden');
    hoveredMascotKey = null;
    setOrbOpen(false);
    orb.replaceChildren();
    row.replaceChildren();
    renderHoveredMascotJob(null);
    return;
  }

  dock.hidden = false;
  dock.classList.remove('is-hidden');
  const lead = entries[0];
  orb.replaceChildren(makeBlob(lead.blobKey, lead.mood));

  row.replaceChildren();
  const selected = hoveredMascotKey ? (entries.find((e) => e.key === hoveredMascotKey) || null) : null;
  entries.forEach((entry) => {
    const btn = document.createElement('button');
    btn.type = 'button';
    btn.className = 'side-mascot-item' + (selected?.key === entry.key ? ' active' : '');
    btn.dataset.key = entry.key;
    btn.setAttribute('aria-label', `${entry.nordicName}: ${entry.description}`);
    btn.append(makeBlob(entry.blobKey, entry.mood));

    btn.addEventListener('mouseenter', () => {
      hoveredMascotKey = entry.key;
      renderHoveredMascotJob(entry, btn);
    });
    btn.addEventListener('focus', () => {
      hoveredMascotKey = entry.key;
      renderHoveredMascotJob(entry, btn);
    });
    btn.addEventListener('click', () => {
      setOrbOpen(false);
      if (entry.threadId && g.openThread) g.openThread(entry.threadId).catch(() => g.focusHome());
      else g.focusHome();
    });
    row.append(btn);
  });

  renderHoveredMascotJob(selected);
}

function audioStatus(status) {
  const voice = $('voiceStatus'); if (!voice) return;
  const services = [status?.stt, status?.tts].filter(Boolean);
  const error = services.find((s) => s.state === 'error');
  const preparing = services.find((s) => ['installing', 'downloading', 'starting', 'loading'].includes(s.state));
  voice.classList.toggle('error', Boolean(error));
  if (error) { voice.textContent = 'Voice needs attention · open settings'; voice.title = error.message || ''; }
  else if (preparing) { voice.textContent = preparing.message || 'Getting your local voice ready…'; voice.title = voice.textContent; }
  else if (services.length && services.every((s) => ['ready', 'external', 'disabled'].includes(s.state))) { voice.textContent = status.stt?.state === 'external' || status.tts?.state === 'external' ? 'Voice uses your configured endpoints' : 'Voice ready · stays on this PC'; voice.title = ''; }
  else { voice.textContent = 'Local voice starts when needed'; voice.title = ''; }
}

function setInteractive(on) {
  if (on !== interactive) {
    interactive = on;
    lastSentW = 0; lastSentH = 0;
    g.setNotchInteractive(on).then(() => { if (expanded || orbOpen) reportHitRegion(true); }).catch(() => {});
  }
}

function setOrbOpen(on) {
  clearTimeout(orbCloseTimer); orbCloseTimer = null;
  if (on === orbOpen) return;
  orbOpen = on;
  const dock = $('sideMascotDock'), btn = $('sideMascotBtn');
  if (dock) dock.classList.toggle('open', on);
  if (btn) btn.setAttribute('aria-expanded', String(on));
  if (!on) {
    hoveredMascotKey = null;
    renderHoveredMascotJob(null);
  }
  setInteractive(expanded || orbOpen);
  reportHitRegion();
}

let pet = null;
function petBusy() { return currentState !== 'idle' || activeAgents().length > 0; }
function ensurePet() {
  if (pet || !window.PipPet) return;
  const host = $('roamMascot'); if (!host) return;
  pet = window.PipPet.mount({
    home: $('roam'), pet: host, fx: $('petFx'), food: $('petFood'),
    levelCv: $('petLevelCv'), xpFill: $('petXpFill'), hunger: $('petHunger'), happy: $('petHappy'),
    feedBtn: $('petFeed'), petBtn: $('petPet'), feedCd: $('petFeedCd'), petCd: $('petPetCd'),
    rowXp: $('rowXp'), rowHunger: $('rowHunger'), rowHappy: $('rowHappy'),
    xpSegs: $('petXpSegs'), hungerSegs: $('petHungerSegs'), happySegs: $('petHappySegs')
  });
  pet.setBusy(petBusy());
}

let collapsing = false, collapseShrinkTimer = null;
function expand(on, preferredTab = null) {
  clearTimeout(openTimer); clearTimeout(closeTimer); clearTimeout(collapseShrinkTimer);
  openTimer = null; closeTimer = null; collapseShrinkTimer = null;
  stopHold();
  if (!on && quickLocked) {
    quickLocked = false;
    g.setNotchFocus?.(false).catch(() => {});
  }
  if (on === expanded) {
    if (on && preferredTab) selectTab(preferredTab, { selectAll: preferredTab === 'quick' });
    return;
  }
  expanded = on; notch.classList.remove('bump'); notch.classList.toggle('expanded', on);
  notch.classList.toggle('voice', voiceActive && !on);
  $('presence').setAttribute('aria-expanded', String(on));
  $('presence').setAttribute('aria-label', on ? 'collapse pip' : 'expand pip');
  $('panel').inert = !on;
  if (!on && notch.contains(document.activeElement)) document.activeElement.blur();
  if (on) {
    collapsing = false;
    setInteractive(true);
    const resumeChat = !preferredTab && tab === 'quick' && Boolean(quickThreadId || quickBusy);
    const nextTab = preferredTab || (tab === 'quick' && !resumeChat ? 'home' : tab);
    selectTab(nextTab, { selectAll: preferredTab === 'quick', focus: !resumeChat });
    ensurePet(); if (pet) pet.setActive(true);
    try { refreshNowPlaying(); } catch {}
    reportHitRegion();
  } else {
    notch.classList.remove('quick-has-reply');
    if (pet) pet.setActive(false);
    // Keep the HWND large while the 460ms CSS spring collapse animation plays so the
    // animation and bottom rounded corners are never clipped, then shrink tightly to 118x12.
    collapsing = true;
    const delay = notch.classList.contains('instant') ? 0 : 480;
    collapseShrinkTimer = setTimeout(() => {
      collapseShrinkTimer = null;
      collapsing = false;
      if (!expanded) {
        setInteractive(orbOpen);
        reportHitRegion();
      }
    }, delay);
  }
}

function scheduleClose() {
  if (quickLocked) return;
  clearTimeout(openTimer); clearTimeout(closeTimer); openTimer = null;
  closeTimer = setTimeout(() => expand(false), 220);
}

function pointInRect(x, y, r, pad = 6) {
  return r && r.width > 0 && x >= r.left - pad && x <= r.right + pad && y >= r.top - pad && y <= r.bottom + pad;
}

// The window rect is bigger than the pill/panel and mascot dock (animation, hold ring, voice).
// Make everything else click-through so apps right next to the pill stay clickable.
let notchHit = null, lastCurX = -1, lastCurY = -1;
function updateNotchHit(x = lastCurX, y = lastCurY) {
  if (!g.setNotchHit) return;
  lastCurX = x; lastCurY = y;
  let inside = false;
  if (x >= 0 && y >= 0) {
    inside = pointInRect(x, y, notch.getBoundingClientRect(), expanded ? 4 : 1);
    const dock = $('sideMascotDock');
    if (!inside && dock && !dock.hidden && !dock.classList.contains('is-hidden')) {
      for (const el of [$('sideMascotBtn'), orbOpen && $('sideMascotDropdown'), orbOpen && $('sideMascotJobCard')]) {
        if (el && !el.hidden && pointInRect(x, y, el.getBoundingClientRect(), 4)) { inside = true; break; }
      }
    }
  }
  if (inside !== notchHit) { notchHit = inside; g.setNotchHit(inside).catch(() => {}); }
}

let waitForPointerExit = false;
function handleHover(x, y) {
  updateNotchHit(x, y);
  if (waitForPointerExit) {
    if (pointInRect(x, y, notch.getBoundingClientRect(), 5)) return;
    waitForPointerExit = false;
  }
  if (Date.now() < suppressHoverUntil) {
    clearTimeout(openTimer);
    openTimer = null;
    stopHold();
    return;
  }
  const rNotch = notch.getBoundingClientRect();
  const insideNotch = pointInRect(x, y, rNotch, expanded ? 5 : 2);
  const dock = $('sideMascotDock'), orbBtn = $('sideMascotBtn'), orbDrop = $('sideMascotDropdown'), orbCard = $('sideMascotJobCard');
  const dockVisible = dock && !dock.hidden && !dock.classList.contains('is-hidden');
  const insideOrbBtn = dockVisible && pointInRect(x, y, orbBtn?.getBoundingClientRect(), 6);
  const insideOrbDrop = dockVisible && orbOpen && pointInRect(x, y, orbDrop?.getBoundingClientRect(), 8);
  const insideOrbCard = dockVisible && orbOpen && orbCard && !orbCard.hidden && pointInRect(x, y, orbCard.getBoundingClientRect(), 10);
  const insideOrb = insideOrbBtn || insideOrbDrop || insideOrbCard;

  if (insideOrb) {
    clearTimeout(orbCloseTimer); orbCloseTimer = null;
    if (!orbOpen) setOrbOpen(true);
  } else if (orbOpen) {
    if (!orbCloseTimer) orbCloseTimer = setTimeout(() => setOrbOpen(false), 200);
  }

  if (insideNotch && !insideOrb) {
    clearTimeout(closeTimer); closeTimer = null;

    if (!expanded) {
      if (!openTimer) { openTimer = setTimeout(() => { openTimer = null; stopHold(); expand(true); }, HOLD_MS); startHold(x, y); }
      else moveHold(x, y);
    }
  } else if (expanded && !quickLocked) {
    scheduleClose();
  } else {
    if (openTimer) { clearTimeout(openTimer); openTimer = null; }
    stopHold();
  }
}

if (g.onNotchCursor) g.onNotchCursor(({ x, y }) => handleHover(x, y));
window.addEventListener('mousemove', (e) => handleHover(e.clientX, e.clientY));
notch.addEventListener('mouseleave', scheduleClose);
notch.addEventListener('mouseenter', () => clearTimeout(closeTimer));
$('sideMascotDock')?.addEventListener('mouseenter', () => { clearTimeout(orbCloseTimer); setOrbOpen(true); });
$('sideMascotDock')?.addEventListener('mouseleave', () => { orbCloseTimer = setTimeout(() => setOrbOpen(false), 200); });
$('sideMascotBtn')?.addEventListener('click', () => setOrbOpen(!orbOpen));
notch.addEventListener('animationend', (e) => { if (e.animationName === 'bump') notch.classList.remove('bump'); });

let hitRaf = 0, lastSentW = 0, lastSentH = 0, shrinkRegionTimer = null;
function reportHitRegion(force = false) {
  if (!g.setNotchHitRegion || collapsing) return;
  cancelAnimationFrame(hitRaf);
  hitRaf = requestAnimationFrame(() => {
    if (collapsing) return;
    const cx = window.innerWidth / 2;

    const quickActive = expanded && notch.classList.contains('quick-active');
    const quickReply = expanded && notch.classList.contains('quick-has-reply');
    const intgActive = expanded && notch.classList.contains('intg-active');
    const npActive = expanded && notch.classList.contains('np-active');
    const voiceMode = (voiceActive || voiceClosing) && !expanded;
    const targetNotchW = expanded ? (quickActive ? 660 : (intgActive ? 372 : (npActive ? 400 : 480))) : (voiceMode ? 74 : 88);
    const targetNotchH = expanded ? (npActive ? 232 : (intgActive ? 356 : (quickReply ? 238 : (quickActive ? 196 : 188)))) : (voiceMode ? 32 : 8);

    // Give expanded views breathing room for spring overshoot and fractional Windows DPI so rounded corners & content never clip.
    const padW = expanded ? 16 : 0;
    const padH = expanded ? 18 : 0;
    let maxExt = (targetNotchW + padW) / 2;
    let maxBottom = targetNotchH + padH;

    // Never shrink below the live notch box mid-transition, or its sides get clipped.
    const nr = notch.getBoundingClientRect();
    if (expanded && nr.width > 0 && nr.height > 0) {
      maxExt = Math.max(maxExt, (nr.width + padW) / 2);
      maxBottom = Math.max(maxBottom, nr.bottom + padH);
    }

    if (!expanded && holdActive) {
      maxExt = Math.max(maxExt, 88);
      maxBottom = Math.max(maxBottom, 42);
    }

    const pushExtra = (elm) => {
      if (!elm || elm.hidden || elm.classList.contains('is-hidden')) return;
      const cs = getComputedStyle(elm);
      if (cs.display === 'none' || cs.visibility === 'hidden' || parseFloat(cs.opacity) === 0) return;
      const r = elm.getBoundingClientRect();
      if (r.width > 0 && r.height > 0) {
        maxExt = Math.max(maxExt, cx - r.left, r.right - cx);
        maxBottom = Math.max(maxBottom, r.bottom);
      }
    };
    pushExtra($('sideMascotDock'));
    if (orbOpen) {
      pushExtra($('sideMascotDropdown'));
      pushExtra($('sideMascotJobCard'));
    }

    const nextW = Math.ceil(maxExt * 2);
    const nextH = Math.ceil(maxBottom);

    // Schedule a follow-up tighten once CSS spring transition settles if live rect kept the HWND wider/taller than target.
    clearTimeout(shrinkRegionTimer);
    if (expanded && (nextW > targetNotchW + padW + 2 || nextH > targetNotchH + padH + 2)) {
      shrinkRegionTimer = setTimeout(() => { shrinkRegionTimer = null; reportHitRegion(true); }, 500);
    }

    updateNotchHit();
    if (nextW <= 0 || nextH <= 0 || (force !== true && nextW === lastSentW && nextH === lastSentH)) return;
    lastSentW = nextW;
    lastSentH = nextH;
    g.setNotchHitRegion({ x: 0, y: 0, w: nextW, h: nextH }).catch(() => {});
  });
}
try {
  const ro = new ResizeObserver(reportHitRegion);
  ro.observe(notch);
  const dockEl = $('sideMascotDock');
  if (dockEl) {
    ro.observe(dockEl);
    new MutationObserver(reportHitRegion).observe(dockEl, { attributes: true, attributeFilter: ['class', 'hidden', 'style'] });
  }
  window.addEventListener('resize', reportHitRegion);
  notch.addEventListener('transitionend', reportHitRegion);
} catch {  }
requestAnimationFrame(reportHitRegion);
window.addEventListener('blur', () => {
  if (!quickLocked) return;
  setTimeout(() => {
    if (!quickLocked || quickBusy || Date.now() - quickOpenedAt < 500) return;
    if (document.hasFocus()) return;
    expand(false);
  }, 150);
});
document.addEventListener('keydown', (e) => {
  if (e.key === 'Escape') {
    if (quickBusy) g.cancelNotchQuick?.().catch(() => {});
    document.activeElement?.blur();
    expand(false);
  }
});

$('quickInput').addEventListener('pointerdown', () => {
  quickLocked = true;
  quickOpenedAt = Date.now();
  g.setNotchFocus?.(true).catch(() => {});
});
$('quickForm').addEventListener('submit', async (e) => {
  e.preventDefault();
  const text = $('quickInput').value.trim();
  if (!text) { focusQuickInput(); return; }
  if (quickBusy) { await g.cancelNotchQuick?.().catch(() => {}); }
  const reqId = ++quickReqSeq;
  quickLocked = true;
  quickOpenedAt = Date.now();
  quickBusy = true;
  quickBuffer = '';
  $('quickInput').value = '';
  $('quickSend').textContent = 'Asking…';
  renderQuickReply('Thinking…', true);
  try {
    const res = await g.askNotch(text, quickThreadId);
    if (reqId !== quickReqSeq) return;
    quickThreadId = res?.threadId || quickThreadId;
    $('quickOpenChat').hidden = !quickThreadId;
    renderQuickReply(res?.text || quickBuffer || 'No reply came back. Press Enter to ask again, or check your model in Settings.', false);
    focusQuickInput();
  } catch (err) {
    if (reqId !== quickReqSeq) return;
    $('quickInput').value = text;
    renderQuickReply(err?.message || 'The request stopped before finishing. Press Enter to retry, or check your model in Settings.', true);
    focusQuickInput(true);
  } finally {
    if (reqId === quickReqSeq) {
      quickBusy = false;
      $('quickSend').textContent = 'Ask';
    }
  }
});
$('quickOpenChat').addEventListener('click', () => {
  const tid = quickThreadId;
  expand(false);
  if (tid && g.openThread) g.openThread(tid).catch(() => g.focusHome());
  else g.focusHome();
});
g.onNotchQuickOpen?.(() => { expand(true, 'quick'); focusQuickInput(true); });
g.onNotchQuickDelta?.(({ threadId, delta }) => {
  if (threadId) quickThreadId = threadId;
  quickBuffer += delta || '';
  renderQuickReply(quickBuffer, false);
});
g.onNotchQuickDone?.(({ threadId, text }) => {
  if (threadId) { quickThreadId = threadId; $('quickOpenChat').hidden = false; }
  renderQuickReply(text || quickBuffer, false);
});
g.onNotchQuickError?.(({ error }) => renderQuickReply(error || 'The request stopped before finishing. Press Enter to retry, or check your model in Settings.', true));

$('presence').addEventListener('click', () => expand(true));
if (g.onNotchReset) g.onNotchReset(() => {
  suppressHoverUntil = Date.now() + 700;
  clearTimeout(openTimer);
  openTimer = null;
  notch.classList.add('instant');
  expand(false);
  void notch.offsetWidth;
  notch.classList.remove('instant');
});
if (g.onNotchSuppressHover) {
  g.onNotchSuppressHover(({ duration = 900, untilLeave = false } = {}) => {
    suppressHoverUntil = Date.now() + duration;
    waitForPointerExit = untilLeave;
    clearTimeout(openTimer);
    clearTimeout(closeTimer);
    openTimer = null;
    closeTimer = null;
    if (expanded && !quickLocked) expand(false);
  });
}
$('headBackBtn')?.addEventListener('click', () => selectTab('home'));
$('openChatHead')?.addEventListener('click', () => { expand(false); g.focusHome(); });
$('openIntegrations')?.addEventListener('click', () => expand(true, 'integrations'));

// Spotify integration
let spotifyConnected = false;
let spotifyState = { connected: false, mode: '', canSignIn: false, hasClientId: false };
async function refreshSpotify() {
  try {
    const s = await g.spotifyStatus?.() || {};
    spotifyState = s;
    spotifyConnected = Boolean(s.connected);
    const isAcct = spotifyConnected && (s.mode === 'account' || s.mode === 'headless');
    const txt = $('spotifyStatusText'), btn = $('spotifyConnectBtn'), adv = $('spotifyAdv');
    const signInBtn = $('spotifySignInBtn'), cidRow = $('spotifyCidRow'), hint = $('spotifyHint');
    if (txt) {
      txt.textContent = s.mode === 'headless' && spotifyConnected
        ? ('Connected · pip player, no window' + (s.name ? ' · ' + s.name : ''))
        : isAcct
        ? ('Connected' + (s.name ? ' · ' + s.name : ' · Account'))
        : (spotifyConnected
            ? 'Connected · Spotify app'
            : (s.headlessAvailable ? 'Plays in the background, no Spotify window (Premium)' : (s.canSignIn ? 'Ready, click Connect to sign in' : 'Play, pause & skip by voice, one click')));
      txt.classList.toggle('ok', spotifyConnected);
    }
    if (btn) {
      btn.textContent = spotifyConnected ? 'Disconnect' : 'Connect';
      btn.classList.toggle('ghost', spotifyConnected);
      btn.disabled = false;
    }
    if (adv) adv.hidden = isAcct;
    if (signInBtn) {
      signInBtn.disabled = false;
      signInBtn.textContent = s.canSignIn ? 'Sign in with Spotify' : 'Sign in with Spotify';
      signInBtn.classList.toggle('ghost', !s.canSignIn);
    }
    if (cidRow) cidRow.hidden = Boolean(s.canSignIn && !s.hasClientId);
    if (hint && s.hasClientId) {
      hint.innerHTML = 'Client ID saved. Click <b>Sign in with Spotify</b> above to link your account, or paste a new ID to replace it.';
    }
    const goConn = $('npGoConnect');
    if (goConn && spotifyConnected) goConn.hidden = true;
  } catch (err) {
    const txt = $('spotifyStatusText');
    if (txt) { txt.textContent = `Could not read Spotify status${err?.message ? ': ' + err.message : ''}. Reopen Integrations to try again.`; txt.classList.remove('ok'); }
  }
}
async function runSpotifyConnect(mode, triggerBtn) {
  if (triggerBtn) { triggerBtn.disabled = true; triggerBtn.textContent = mode === 'desktop' ? 'Connecting…' : 'Signing in…'; }
  try {
    await g.spotifyConnect?.(mode);
    refreshNowPlaying();
  } catch (e) {
    const msg = String((e && e.message) || e || 'Could not connect to Spotify. Check that Spotify is open, then click Connect to try again.');
    const t = $('spotifyStatusText');
    if (mode === 'headless') {
      // Free accounts (or a cancelled sign-in): fall back to driving the Spotify app.
      try { await g.spotifyConnect?.('desktop'); refreshNowPlaying(); } catch {}
      await refreshSpotify();
      if (t) t.textContent = (/premium/i.test(msg) ? 'Background player needs Premium, using the Spotify app' : msg.replace(/^[A-Z_]+:\s*/, ''));
      return;
    }
    if (/NO_CLIENT_ID/.test(msg)) {
      const adv = $('spotifyAdv');
      if (adv) { adv.hidden = false; adv.open = true; }
      $('spotifyClientId')?.focus();
      if (t) t.textContent = 'Paste a Client ID below, Save, then Sign in';
    } else if (t) {
      t.textContent = msg.replace(/^[A-Z_]+:\s*/, '');
    }
  }
  await refreshSpotify();
}
$('spotifyConnectBtn')?.addEventListener('click', async () => {
  const btn = $('spotifyConnectBtn');
  if (spotifyConnected) {
    try { await g.spotifyDisconnect?.(); } catch {}
    await refreshSpotify();
    refreshNowPlaying();
    return;
  }
  const mode = spotifyState.headlessAvailable ? 'headless' : (spotifyState.canSignIn ? 'account' : 'desktop');
  await runSpotifyConnect(mode, btn);
});
$('spotifyDesktopBtn')?.addEventListener('click', async () => {
  await runSpotifyConnect('desktop', $('spotifyDesktopBtn'));
});
$('spotifySignInBtn')?.addEventListener('click', async () => {
  await runSpotifyConnect('account', $('spotifySignInBtn'));
});
$('spotifyCidSave')?.addEventListener('click', async () => {
  const input = $('spotifyClientId'); const id = (input && input.value || '').trim();
  if (!id) return;
  try { await g.setSettings?.({ integrations: { spotify: { clientId: id } } }); if (input) input.value = ''; } catch {}
  await refreshSpotify();
});
$('spotifyClientId')?.addEventListener('keydown', (e) => { if (e.key === 'Enter') { e.preventDefault(); $('spotifyCidSave')?.click(); } });
// Now Playing: Spotify album art and controls
let npState = { playing: false, art: '', repeat: 'off', progress: 0, duration: 0, fetchedAt: 0 };
let npPollTimer = 0;
let npFetched = false;
let npTickTimer = 0;
function fmtMs(ms) {
  const sec = Math.max(0, Math.floor((ms || 0) / 1000));
  const m = Math.floor(sec / 60);
  const s = sec % 60;
  return m + ':' + String(s).padStart(2, '0');
}
let npDrag = null;      // { pct } while the seek knob is held
let npSeekAt = 0;       // when we last seeked; polls right after can still report the old spot
function npCurrentMs() {
  const dur = Math.max(0, Number(npState.duration) || 0);
  let cur = Math.max(0, Number(npState.progress) || 0);
  if (npState.playing && npState.fetchedAt && dur > 0) cur = Math.min(dur, cur + (Date.now() - npState.fetchedAt));
  return cur;
}
function renderNpProgress() {
  const dur = Math.max(0, Number(npState.duration) || 0);
  const cur = npDrag ? npDrag.pct * dur : npCurrentMs();
  const bar = $('npBar'), tCur = $('npTimeCur'), tDur = $('npTimeDur');
  if (bar) {
    bar.style.setProperty('--p', dur > 0 ? Math.min(100, (cur / dur) * 100).toFixed(2) + '%' : '0%');
    bar.classList.toggle('disabled', !(dur > 0));
    bar.setAttribute('aria-valuemax', String(Math.round(dur / 1000)));
    bar.setAttribute('aria-valuenow', String(Math.round(cur / 1000)));
    bar.setAttribute('aria-valuetext', fmtMs(cur) + ' of ' + fmtMs(dur));
  }
  if (tCur) tCur.textContent = fmtMs(cur);
  if (tDur) tDur.textContent = fmtMs(dur);
}
async function npSeekTo(ms) {
  const dur = Math.max(0, Number(npState.duration) || 0);
  if (!(dur > 0)) return;
  ms = Math.max(0, Math.min(dur - 500, ms));
  npState.progress = ms; npState.fetchedAt = Date.now(); npSeekAt = Date.now();
  renderNpProgress();
  try { await g.spotifySeek?.(ms); } catch (err) { console.warn('seek failed', err); showToast({ text: 'Could not jump to that spot. Check Spotify and try again.', kind: 'warn' }); }
  setTimeout(refreshNowPlaying, 900);
}
(function wireNpSeek() {
  const bar = $('npBar');
  if (!bar) return;
  const pctAt = (e) => { const r = bar.getBoundingClientRect(); return r.width > 0 ? Math.min(1, Math.max(0, (e.clientX - r.left) / r.width)) : 0; };
  bar.addEventListener('pointerdown', (e) => {
    if (e.button !== 0 || !(Number(npState.duration) > 0)) return;
    e.preventDefault(); e.stopPropagation();
    try { bar.setPointerCapture(e.pointerId); } catch {}
    npDrag = { pct: pctAt(e) }; bar.classList.add('dragging'); renderNpProgress();
  });
  bar.addEventListener('pointermove', (e) => { if (!npDrag) return; npDrag.pct = pctAt(e); renderNpProgress(); });
  const finish = (commit) => {
    if (!npDrag) return;
    const pct = npDrag.pct; npDrag = null; bar.classList.remove('dragging');
    if (commit) npSeekTo(pct * npState.duration); else renderNpProgress();
  };
  bar.addEventListener('pointerup', () => finish(true));
  bar.addEventListener('pointercancel', () => finish(false));
  bar.addEventListener('lostpointercapture', () => finish(true));
  bar.addEventListener('keydown', (e) => {
    const dur = Number(npState.duration) || 0; if (!(dur > 0)) return;
    const step = e.shiftKey ? 15000 : 5000, cur = npCurrentMs();
    const to = { ArrowRight: cur + step, ArrowUp: cur + step, ArrowLeft: cur - step, ArrowDown: cur - step, Home: 0, End: dur - 1000 }[e.key];
    if (to === undefined) return;
    e.preventDefault(); npSeekTo(to);
  });
})();
function applyNowPlaying(s) {
  const keepSpot = Date.now() - npSeekAt < 1800 && s && npState.track && s.track === npState.track;
  const localMs = keepSpot ? npCurrentMs() : 0;
  npState = Object.assign({ playing: false, art: '', repeat: 'off', progress: 0, duration: 0 }, s || {}, { fetchedAt: Date.now() });
  if (keepSpot) npState.progress = localMs;
  const btn = $('nowPlayingBtn'), thumb = btn && btn.querySelector('.np-thumb');
  const playing = Boolean(npState.playing && npState.art);
  if (btn) btn.classList.toggle('playing', playing);
  if (thumb) thumb.style.backgroundImage = npState.art ? `url("${npState.art}")` : '';
  const cover = $('npCover'), backdrop = $('npBackdrop'), track = $('npTrack'), artist = $('npArtist'), loop = $('npLoop'), view = document.querySelector('.np-view'), goConn = $('npGoConnect');
  const hasMedia = Boolean(npState.playing || npState.hasDevice || npState.track);
  const isConnected = Boolean(npState.connected || spotifyConnected || hasMedia);
  if (npState.connected) spotifyConnected = true;
  if (cover) {
    const artBg = npState.art ? `url("${String(npState.art).replace(/["\\\n]/g, '')}")` : '';
    const sleeve = $('npSleeve'), label = $('npDiscLabel');
    if (sleeve) sleeve.style.backgroundImage = artBg;
    if (label) label.style.backgroundImage = artBg;
    cover.classList.toggle('has-art', Boolean(npState.art));
    cover.classList.toggle('playing', Boolean(npState.playing));
  }
  if (backdrop) backdrop.style.backgroundImage = npState.art ? `url("${npState.art}")` : '';
  if (view) {
    view.classList.toggle('is-playing', Boolean(npState.playing));
    view.classList.toggle('has-art', Boolean(npState.art));
  }
  if (track) track.textContent = npState.track || 'Nothing playing';
  if (artist) {
    artist.textContent = npState.artist || (
      hasMedia
        ? 'Spotify'
        : (isConnected
            ? (npState.accountName ? `Connected as ${npState.accountName} · Play a song on Spotify` : 'Spotify connected · Play a song to sync')
            : 'Open Spotify or connect below')
    );
  }
  if (loop) {
    const rep = npState.repeat || 'off';
    loop.classList.toggle('on', rep !== 'off');
    loop.classList.toggle('track-one', rep === 'track');
    loop.title = rep === 'track' ? 'Loop: 1 track' : (rep === 'context' ? 'Loop: playlist' : 'Loop: off');
  }
  if (goConn) goConn.hidden = isConnected;
  renderNpProgress();
}
async function refreshNowPlaying() {
  if (!npFetched && $('npArtist')) $('npArtist').textContent = 'Checking Spotify playback…';
  try {
    const s = await g.spotifyNow?.();
    applyNowPlaying(s);
    $('npArtist')?.removeAttribute('data-error');
  } catch {
    applyNowPlaying({ playing: false, connected: spotifyConnected });
    const artist = $('npArtist');
    if (artist) { artist.textContent = 'Could not sync playback. Check the Spotify connection and try again.'; artist.dataset.error = 'true'; }
  } finally {
    npFetched = true;
  }
}
function startNpPoll() {
  if (!npPollTimer) npPollTimer = setInterval(() => { if (expanded) refreshNowPlaying(); }, 4500);
  if (!npTickTimer) npTickTimer = setInterval(() => { if (expanded && npState.playing && notch.classList.contains('np-active')) renderNpProgress(); }, 1000);
}
$('nowPlayingBtn')?.addEventListener('click', () => expand(true, 'nowplaying'));
$('npGoConnect')?.addEventListener('click', () => selectTab('integrations'));
$('npSpotifyShortcut')?.addEventListener('click', () => selectTab('integrations'));
$('npPlay')?.addEventListener('click', async () => { try { if (npState.playing) await g.spotifyPause?.(); else await g.spotifyPlay?.(''); } catch { showToast({ text: 'Playback could not be changed. Check Spotify and try again.', kind: 'warn' }); } setTimeout(refreshNowPlaying, 350); });
$('npNext')?.addEventListener('click', async () => { try { await g.spotifyNext?.(); } catch { showToast({ text: 'Could not skip to the next track. Check Spotify and try again.', kind: 'warn' }); } setTimeout(refreshNowPlaying, 550); });
$('npPrev')?.addEventListener('click', async () => { try { await g.spotifyPrev?.(); } catch { showToast({ text: 'Could not return to the previous track. Check Spotify and try again.', kind: 'warn' }); } setTimeout(refreshNowPlaying, 550); });
$('npLoop')?.addEventListener('click', async () => { const order = { off: 'context', context: 'track', track: 'off' }; const next = order[npState.repeat || 'off'] || 'context'; try { await g.spotifyRepeat?.(next); } catch { showToast({ text: 'Repeat mode could not be changed. Check Spotify and try again.', kind: 'warn' }); } setTimeout(refreshNowPlaying, 300); });
startNpPoll();

// Integrations catalog: connect-only list, mirrors the HeyClicky set
const INTEGRATIONS = [
  ['Aircall', 'Read conversations, manage channels, draft or send messages'],
  ['Airtable', 'Read, create, update, comment on or delete records & tables'],
  ['Apaleo', 'Check availability, manage bookings and coordinate meetings'],
  ['Asana', 'Search projects & tasks; create or update tasks and comments'],
  ['Attio', 'Manage CRM people, companies, deals, lists, notes and tasks'],
  ['Basecamp', 'Create, search, update, assign and organize tasks & projects'],
  ['Bitbucket', 'Browse repos, pull requests, pipelines, issues and commits'],
  ['Boldsign', 'Prepare, send and track documents for e-signature'],
  ['Box', 'Search, upload, share, classify, comment on and organize files'],
  ['Cal.com', 'Check availability, manage bookings and scheduling links'],
  ['Calendly', 'List availability & events, create links, manage event types'],
  ['Canva', 'Create designs, import/export assets, resize and comment'],
  ['Capsule CRM', 'Manage contacts, opportunities, tasks and pipelines'],
  ['ClickUp', 'Manage tasks, docs, lists, spaces, time entries and comments'],
  ['Coda', 'Read and update docs, tables, rows, formulas and controls'],
  ['Confluence', 'Search, create, update, comment on or archive pages & posts'],
  ['Contentful', 'Manage entries, assets, content types and localized content'],
  ['Databricks', 'Run jobs & queries; manage clusters, notebooks and tables'],
  ['Daytona', 'Create, search, update and organize dev workspaces & tasks'],
  ['Deel', 'Manage contracts, contractors, payroll and compliance'],
  ['Dialpad', 'Manage calls, contacts and meetings across your workspace'],
  ['Discord', 'Inspect users, guilds, invites, connections and entitlements'],
  ['Discord Bot', 'Read conversations, manage channels, send bot messages'],
  ['DocuSign', 'Send, sign and track agreements and envelopes'],
  ['Dropbox', 'Search, upload, share, tag, comment on and organize files'],
  ['Dub', 'Run reports, inspect metrics and analyze link events & trends'],
  ['Dynamics 365', 'Manage customers, contacts, leads, deals and CRM workflows'],
  ['Eventbrite', 'Manage events, orders, attendees and schedules'],
  ['Figma', 'Inspect files, frames, comments, components and version history'],
  ['Fireflies', 'Search meeting transcripts, summaries and action items'],
  ['FreshBooks', 'Manage invoices, clients, expenses and time tracking'],
  ['Freshdesk', 'Manage support tickets, contacts, agents and knowledge base'],
  ['Front', 'Read, assign, comment on and send shared-inbox conversations'],
  ['GitHub', 'Search repos; inspect issues, PRs, commits, releases & Actions'],
  ['GitLab', 'Search projects, issues, MRs, commits, pipelines & releases'],
  ['Gmail', 'Search & read mail, manage labels & drafts, reply or send'],
  ['Gong', 'Review calls, deals and conversation insights'],
  ['Google Ads', 'Manage accounts, campaigns, ad groups, keywords and reports'],
  ['Google AdSense', 'Inspect accounts, ad units, reports and performance'],
  ['Google Analytics', 'Run reports; inspect properties, events, metrics & streams'],
  ['Google BigQuery', 'Run queries & jobs; inspect datasets, tables and schemas'],
  ['Google Business Profile', 'Manage locations, reviews, posts and business info'],
  ['Google Calendar', 'List events, find free time, create, move or delete events'],
  ['Google Classroom', 'Manage courses, rosters, coursework and announcements'],
  ['Google Docs', 'Create docs; read, export, insert text, images and tables'],
  ['Google Drive', 'Search, upload, download, share, organize and edit files'],
  ['Google Sheets', 'Read, write, format and query spreadsheet data'],
  ['Gorgias', 'Read conversations, manage tickets, draft or send replies'],
  ['Greenhouse', 'Run reports; manage candidates, jobs and hiring workflows'],
  ['Gumroad', 'Manage products, sales, customers and payouts'],
  ['Harvest', 'Track time, manage projects, clients and invoices'],
  ['Hootsuite', 'Schedule, publish and track posts across social accounts'],
  ['HubSpot', 'Manage contacts, companies, deals, tickets, quotes & emails'],
  ['Hugging Face', 'Browse models, datasets, spaces and repositories'],
  ['Instagram', 'Publish photos, videos, reels & stories; read and reply'],
  ['Intercom', 'Read conversations, manage channels, draft or send messages'],
  ['Jira', 'Search, create, assign, edit, link, comment on & transition issues'],
  ['Jotform', 'Manage forms, submissions, fields and reports'],
  ['Klaviyo', 'Manage lists, segments, flows, campaigns and profiles'],
  ['Lemlist', 'Manage campaigns, leads, sequences and outreach activity'],
  ['Lever', 'Manage candidates, postings, interviews and hiring pipelines'],
  ['Linear', 'Search issues, projects & cycles; create and update work'],
  ['LinkedIn', 'Draft and publish posts, comment, inspect profiles & companies'],
  ['Mailchimp', 'Manage audiences, campaigns, automations and reports'],
  ['Mailgun', 'Send email, manage domains, routes, lists and events'],
  ['Meta Ads', 'Manage campaigns, ad sets, ads, audiences and reporting'],
  ['Microsoft 365', 'Search, draft, send and organize mail, contacts & data'],
  ['Microsoft Bookings', 'Check availability, manage schedules and bookings'],
  ['Microsoft Excel', 'Read, write, format and query workbook data'],
  ['Microsoft Fabric', 'Create, search, update and organize data workspaces'],
  ['Microsoft OneNote', 'Create, read and organize notebooks, sections & pages'],
  ['Microsoft Outlook', 'Search & read mail, manage calendar, drafts and contacts'],
  ['Microsoft Planner', 'Create, search, update, assign and organize plans & tasks'],
  ['Microsoft Power BI', 'Inspect workspaces, datasets, reports and dashboards'],
  ['Microsoft PowerPoint', 'Read, upload, share, organize and update presentations'],
  ['Microsoft Teams', 'Check availability, manage schedules and coordinate meetings'],
  ['Microsoft To Do', 'Create, search, update, assign and organize tasks & lists'],
  ['Microsoft Word', 'Read, create, edit and organize documents'],
  ['Miro', 'Create & organize boards, cards, frames, connectors and mind maps'],
  ['Mixpanel', 'Query events, funnels, retention and user analytics'],
  ['Monday.com', 'Manage boards, items, groups, updates and automations'],
  ['Moneybird', 'Manage invoices, contacts, bookkeeping and payments'],
  ['Mural', 'Create & organize murals, boards, widgets and collaboration'],
  ['Netlify', 'Manage sites, deploys, builds, forms and environment config'],
  ['Notion', 'Search pages & databases; create, update, comment, organize'],
  ['Obsidian', 'Use a local Markdown vault through pip’s Obsidian skill'],
  ['OneDrive', 'Search, upload, download, share and organize files & folders'],
  ['OpenAI', 'Run models, manage assistants, files and fine-tunes'],
  ['PagerDuty', 'Manage incidents, services, schedules and on-call escalation'],
  ['PandaDoc', 'Create, send and track documents, quotes and e-signatures'],
  ['PayPal', 'Manage payments, invoices, orders, payouts and disputes'],
  ['Perplexity', 'Run searches and answer questions with cited sources'],
  ['Pipedrive', 'Manage deals, contacts, activities, pipelines and notes'],
  ['Posthog', 'Query events, funnels, feature flags and product analytics'],
  ['QuickBooks', 'Manage invoices, expenses, customers, items and reports'],
  ['Reddit', 'Search, read and post to subreddits; manage comments'],
  ['Roam', 'Read conversations, manage channels, draft or send messages'],
  ['Salesforce', 'Manage accounts, contacts, leads, opportunities & cases'],
  ['SendGrid', 'Send email, manage templates, contacts, lists and stats'],
  ['Sentry', 'Inspect issues; manage alerts, dashboards, teams & releases'],
  ['ServiceM8', 'Manage jobs, scheduling, staff and field service work'],
  ['SharePoint', 'Search, manage and organize sites, lists, files and pages'],
  ['Shippo', 'Manage orders, shipping, fulfillment and inventory'],
  ['Shopify', 'Manage products, orders, customers, inventory and fulfillment'],
  ['Slack', 'Search, read channels & threads, upload files, send messages'],
  ['Slackbot', 'Search, draft, read and organize Slackbot messages'],
  ['Snowflake', 'Run queries & jobs; manage warehouses, tables and schemas'],
  ['Splitwise', 'Manage expenses, groups, friends and balances'],
  ['Stripe', 'Manage payments, customers, invoices, subscriptions & payouts'],
  ['Supabase', 'Search, read, upload and update files, documents and metadata'],
  ['SurveyMonkey', 'Manage surveys, collectors, responses and reports'],
  ['Tableau', 'Inspect workbooks, views, data sources and dashboards'],
  ['Ticketmaster', 'Check availability, manage schedules and events'],
  ['TickTick', 'Manage tasks, lists, schedules and reminders'],
  ['TikTok Ads', 'Search, draft, read and analyze ad campaigns & delivery'],
  ['Timely', 'Track time automatically; manage projects and reports'],
  ['Todoist', 'Create, update, complete, search and organize tasks & projects'],
  ['Trello', 'Manage boards, lists, cards, checklists, labels and comments'],
  ['Twilio', 'Send SMS & messages, manage numbers, calls and verifications'],
  ['Twitch', 'Inspect, upload, organize and update media assets & metadata'],
  ['Typeform', 'Manage forms, responses, fields, logic and webhooks'],
  ['Vercel', 'Manage projects, deployments, domains and environment config'],
  ['Webflow', 'Manage sites, CMS collections, items, forms and publishing'],
  ['WhatsApp', 'Read and send WhatsApp Business messages and templates'],
  ['WooCommerce', 'Manage products, orders, customers, coupons and reports'],
  ['WordPress', 'Create, edit and publish posts, pages, media and comments'],
  ['Workday', 'Manage workers, time off, org data and HR workflows'],
  ['Wrike', 'Manage projects, tasks, folders, approvals and workflows'],
  ['Xero', 'Manage invoices, bills, contacts, accounts and reconciliation'],
  ['Yandex', 'Search, draft, send and organize mail, contacts and data'],
  ['YNAB', 'Manage budgets, accounts, transactions and categories'],
  ['YouTube', 'Manage videos, playlists & channels; read & reply to comments'],
  ['Zapier', 'Trigger Zaps and automate actions across thousands of apps'],
  ['Zendesk', 'Search & manage tickets, users, orgs, macros and help content'],
  ['Zeplin', 'Create, search, update and organize design projects & specs'],
  ['Zoho', 'Search, draft, send and organize mail, contacts and data'],
  ['Zoho Bigin', 'Manage pipelines, contacts, deals and CRM activity'],
  ['Zoho Desk', 'Manage support tickets, customers and help desk workflows'],
  ['Zoho Inventory', 'Manage items, orders, warehouses and stock'],
  ['Zoho Invoice', 'Manage invoices, customers, estimates and payments'],
  ['Zoho Mail', 'Search, draft, send and organize mail and contacts'],
  ['Zoho Sign', 'Prepare, send and track documents for e-signature'],
  ['Zoho WorkDrive', 'Search, read, upload and update files and folders'],
  ['Zoom', 'Check availability, manage schedules and coordinate meetings'],
];
let intgState = { hasComposioKey: false, apps: {} };
const DIRECT_HINTS = {
  obsidian: { placeholder: 'Obsidian vault folder path', url: '', pickFolder: true },
  github: { placeholder: 'GitHub token (ghp_…)', url: 'https://github.com/settings/tokens' },
  notion: { placeholder: 'Notion secret (ntn_…)', url: 'https://www.notion.so/profile/integrations' },
  linear: { placeholder: 'Linear API key (lin_api_…)', url: 'https://linear.app/settings/api' },
  slack: { placeholder: 'Slack token (xoxb-… / xoxp-…)', url: 'https://api.slack.com/apps' },
  todoist: { placeholder: 'Todoist API token', url: 'https://app.todoist.com/app/settings/integrations/developer' },
  discord: { placeholder: 'Discord Webhook URL or Bot token', url: 'https://discord.com/developers/applications' },
  'discord-bot': { placeholder: 'Discord Bot token or Webhook URL', url: 'https://discord.com/developers/applications' },
  gitlab: { placeholder: 'GitLab Personal Access Token', url: 'https://gitlab.com/-/user_settings/personal_access_tokens' },
  vercel: { placeholder: 'Vercel API token', url: 'https://vercel.com/account/tokens' },
  'hugging-face': { placeholder: 'Hugging Face token (hf_…)', url: 'https://huggingface.co/settings/tokens' },
  openai: { placeholder: 'OpenAI API key (sk-…)', url: 'https://platform.openai.com/api-keys' },
};
function intgSlug(name) { return String(name || '').trim().toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, ''); }
// Starter "try asking" prompts per app; clicking a chip asks pip right away in the notch.
const INTG_TRY = {
  gmail: ['Summarize my unread emails', 'Find the last email from my boss'],
  'google-calendar': ["What's on my calendar today?", 'Find a free hour this week'],
  'google-drive': ['Find my most recent docs', 'Search my Drive for invoices'],
  'google-docs': ['Summarize my latest Google Doc'],
  'google-sheets': ['What sheets did I edit this week?'],
  github: ['Which pull requests need my review?', 'List my open issues'],
  gitlab: ['Which merge requests need my review?'],
  notion: ['Search my Notion for meeting notes', 'Make a Notion page with my to-dos'],
  obsidian: ['What did I write in my notes this week?', 'Find my notes about this project'],
  linear: ['What Linear issues are assigned to me?', 'Create a bug issue for the login crash'],
  jira: ['What Jira tickets are assigned to me?'],
  slack: ['What did I miss in Slack today?', 'Any messages mentioning me?'],
  todoist: ["What's on my to-do list today?", 'Add "call mom" for tomorrow'],
  outlook: ['Summarize my unread Outlook email'],
  'microsoft-teams': ['What did I miss in Teams?'],
  hubspot: ['Show my open deals'],
  stripe: ["How much did we make this week?"],
  vercel: ['Did my last deploy succeed?'],
  zoom: ['What Zoom meetings do I have today?'],
  discord: ['What did people say in my server today?'],
  'discord-bot': ['Post "hello" in my server\'s general channel'],
};
const BUILTIN_TRY = {
  discord: ['Read the chat I have open in Discord', 'Message Sam on Discord: running late'],
  word: ['Write a one-page cover letter in Word', 'Proofread my open Word doc'],
  excel: ['Make a monthly budget sheet in Excel', 'Chart the data in my open sheet'],
  powerpoint: ['Make a 5-slide deck about our launch', 'Start my presentation'],
  outlook: ['Summarize my Outlook inbox', 'What meetings do I have tomorrow?'],
};
const BUILTIN_DESC = {
  discord: 'Read and send messages in the Discord app as you',
  word: 'Write, format and save documents',
  excel: 'Fill sheets, formulas, charts and formatting',
  powerpoint: 'Build decks, add slides and present',
  outlook: 'Read mail and calendar, draft emails and events',
};
const BRIEF_NAME = 'Daily brief';
const BRIEF_PROMPT = 'Give me my daily brief. Use my connected apps (email, calendar, tasks, issues, messages) and anything open on my PC: what needs me today, meetings and times, anything urgent or waiting on me, then one line on what to do first. Keep it short and skimmable.';
let builtinApps = [];
let briefRoutine = null;
const intgChecking = new Set();
let intgLoading = false, intgLoadError = '';

function askPipFromNotch(text) {
  selectTab('quick');
  const inp = $('quickInput');
  if (!inp) return;
  inp.value = text;
  $('quickForm')?.requestSubmit();
}

async function refreshIntegrations() {
  intgLoading = true;
  intgLoadError = '';
  renderIntgCatalog($('intgSearch')?.value || '');
  const [st, apps, routines] = await Promise.all([
    g.integrationsStatus?.().catch(() => null),
    g.builtinApps?.().catch(() => []),
    g.listRoutines?.().catch(() => []),
  ]);
  intgLoading = false;
  intgLoadError = st ? '' : 'Could not load integration status. Check your connection and retry.';
  intgState = st || { apps: {} };
  builtinApps = Array.isArray(apps) ? apps : [];
  briefRoutine = (Array.isArray(routines) ? routines : []).find((r) => r && r.name === BRIEF_NAME) || null;
  renderIntgCatalog($('intgSearch')?.value || '');
  // First look at a freshly connected app: ask it which actions it really offers.
  for (const [slug, v] of Object.entries(intgState.apps || {})) {
    if (v && v.connected && v.actions == null && !v.checkError && !intgChecking.has(slug)) checkIntegration(slug);
  }
}

async function checkIntegration(slug) {
  if (intgChecking.has(slug)) return;
  intgChecking.add(slug);
  renderIntgCatalog($('intgSearch')?.value || '');
  try {
    const r = await g.integrationsCheck?.(slug);
    const cur = intgState.apps?.[slug];
    if (cur && r) { cur.actions = r.ok ? r.actions : null; cur.checkError = r.ok ? null : (r.error || 'Could not check what this app can do. Click recheck or reconnect it.'); }
  } catch (err) {
    const cur = intgState.apps?.[slug];
    if (cur) cur.checkError = String(err?.message || err || 'Could not check what this app can do. Click recheck or reconnect it.');
  } finally {
    intgChecking.delete(slug);
    renderIntgCatalog($('intgSearch')?.value || '');
  }
}

function intgSection(label) {
  const h = document.createElement('div');
  h.className = 'intg-section';
  h.textContent = label;
  return h;
}

function intgChips(list) {
  const row = document.createElement('div');
  row.className = 'intg-try';
  for (const text of list.slice(0, 2)) {
    const chip = document.createElement('button');
    chip.type = 'button'; chip.className = 'intg-chip'; chip.dataset.ask = text;
    chip.textContent = text;
    chip.title = 'Ask pip: ' + text;
    row.append(chip);
  }
  return row;
}

function intgBriefCard(connectedCount) {
  const card = document.createElement('div');
  card.className = 'intg-card intg-brief intg-anim';
  const row = document.createElement('div'); row.className = 'intg-row';
  const logo = document.createElement('span'); logo.className = 'intg-logo intg-brief-ico'; logo.setAttribute('aria-hidden', 'true');
  logo.innerHTML = '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><circle cx="12" cy="12" r="4"/><path d="M12 2v2M12 20v2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M2 12h2M20 12h2M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4"/></svg>';
  const meta = document.createElement('div'); meta.className = 'intg-meta';
  const b = document.createElement('b'); b.textContent = 'Daily brief';
  const sm = document.createElement('small');
  const on = briefRoutine && briefRoutine.enabled !== false;
  sm.textContent = on ? 'Every morning at 8:30 · from ' + (connectedCount ? connectedCount + ' connected app' + (connectedCount > 1 ? 's' : '') : 'your PC')
    : (connectedCount ? 'pip sums up mail, calendar and tasks in one go' : 'Connect apps below and pip sums them up for you');
  if (on) sm.classList.add('ok');
  meta.append(b, sm);
  const now = document.createElement('button'); now.type = 'button'; now.className = 'intg-btn intg-brief-now'; now.textContent = 'Brief me';
  row.append(logo, meta, now);
  const foot = document.createElement('label'); foot.className = 'intg-brief-auto';
  const box = document.createElement('input'); box.type = 'checkbox'; box.className = 'intg-brief-toggle'; box.checked = Boolean(on);
  const lab = document.createElement('span'); lab.textContent = 'Every morning at 8:30';
  foot.append(box, lab);
  card.append(row, foot);
  return card;
}

function intgCard(i, { slug, name, desc, conn, kind }) {
  const card = document.createElement('div');
  card.className = 'intg-card intg-anim' + (conn && (kind !== 'builtin' || conn.installed) ? ' is-connected' : '') + (kind === 'builtin' ? ' is-builtin' : '');
  card.dataset.slug = slug;
  card.dataset.name = name;
  if (kind === 'builtin') card.dataset.builtin = '1';
  card.style.animationDelay = Math.min(i * 10, 220) + 'ms';
  const row = document.createElement('div'); row.className = 'intg-row';
  const logo = document.createElement('span'); logo.className = 'intg-logo brand'; logo.setAttribute('aria-hidden', 'true');
  const logoName = kind === 'builtin' && slug !== 'discord' ? 'Microsoft ' + name : name;
  if (window.PipBrandIcons) window.PipBrandIcons.apply(logo, logoName);
  else logo.textContent = name[0].toUpperCase();
  const meta = document.createElement('div'); meta.className = 'intg-meta';
  const b = document.createElement('b'); b.textContent = name;
  const sm = document.createElement('small');
  if (kind === 'builtin') {
    sm.textContent = conn.running ? 'Open now · pip can use it' : (conn.installed ? 'Installed · pip opens it when needed' : 'Not installed on this PC');
    if (conn.installed) sm.classList.add('ok');
  } else if (conn) {
    let health = '';
    if (intgChecking.has(slug)) health = 'checking what pip can do…';
    else if (conn.checkError) health = 'needs attention';
    else if (typeof conn.actions === 'number') health = conn.actions + ' action' + (conn.actions === 1 ? '' : 's') + ' ready for pip';
    else if (conn.actions) health = 'ready for pip';
    sm.textContent = 'Connected' + (health ? ' · ' + health : (conn.label && conn.label !== 'Connected' ? ' · ' + conn.label : ''));
    sm.classList.add(conn.checkError ? 'warn' : 'ok');
    if (conn.checkError) sm.title = conn.checkError;
  } else {
    sm.textContent = desc;
  }
  meta.append(b, sm);
  row.append(logo, meta);
  if (kind !== 'builtin') {
    const btn = document.createElement('button');
    btn.className = 'intg-btn ' + (conn ? 'ghost' : 'intg-connect ghost') + ' intg-action';
    btn.type = 'button';
    btn.textContent = conn ? 'Disconnect' : 'Connect';
    if (conn && conn.checkError) {
      const re = document.createElement('button');
      re.type = 'button'; re.className = 'intg-btn ghost intg-recheck'; re.textContent = 'Retry';
      row.append(re);
    }
    row.append(btn);
  }
  card.append(row);
  const tries = kind === 'builtin' ? (conn.installed ? BUILTIN_TRY[slug] : null)
    : (conn && !conn.checkError ? (INTG_TRY[slug] || ['What can you do with ' + name + '?', "What's new in " + name + '?']) : null);
  if (tries && tries.length) card.append(intgChips(tries));
  return card;
}

function renderIntgCatalog(filter = '') {
  const host = document.getElementById('intgCatalog');
  if (!host) return;
  const q = String(filter || '').trim().toLowerCase();
  const hit = (n, d) => !q || n.toLowerCase().includes(q) || String(d || '').toLowerCase().includes(q);
  const appsMap = intgState.apps || {};
  const spCard = document.querySelector('.intg-card[data-intg="spotify"]');
  if (spCard) spCard.hidden = Boolean(q && !'spotify music song play'.includes(q));

  const connected = [], rest = [];
  for (const [name, desc] of INTEGRATIONS) {
    if (!hit(name, desc)) continue;
    const slug = intgSlug(name);
    const conn = appsMap[slug] && appsMap[slug].connected ? appsMap[slug] : null;
    (conn ? connected : rest).push({ slug, name, desc, conn });
  }
  // Apps connected outside the catalog (custom MCP URLs, synced Composio accounts).
  for (const [slug, v] of Object.entries(appsMap)) {
    if (!v || !v.connected || INTEGRATIONS.some(([n]) => intgSlug(n) === slug)) continue;
    const name = v.name || slug;
    if (hit(name, '')) connected.push({ slug, name, desc: '', conn: v });
  }
  const builtins = builtinApps.filter((a) => hit(a.name, BUILTIN_DESC[a.id]));

  host.replaceChildren();
  const frag = document.createDocumentFragment();
  let i = 0;
  if (!q) frag.append(intgBriefCard(connected.length));
  if (connected.length) {
    frag.append(intgSection('Connected'));
    for (const c of connected) frag.append(intgCard(i++, c));
  }
  if (builtins.length) {
    frag.append(intgSection('On this PC · no sign-in'));
    for (const a of builtins) frag.append(intgCard(i++, { slug: a.id, name: a.name, desc: BUILTIN_DESC[a.id] || '', conn: a, kind: 'builtin' }));
  }
  if (rest.length) {
    frag.append(intgSection(connected.length || builtins.length ? 'Add more' : 'Apps'));
    for (const c of rest) frag.append(intgCard(i++, c));
  }
  if (intgLoading || intgLoadError) {
    const status = document.createElement('div');
    status.className = intgLoadError ? 'intg-load-error' : 'intg-load-status';
    status.setAttribute('role', intgLoadError ? 'alert' : 'status');
    status.textContent = intgLoading ? 'Loading integrations…' : intgLoadError;
    frag.prepend(status);
    if (intgLoadError) {
      const retry = document.createElement('button');
      retry.type = 'button'; retry.className = 'intg-retry'; retry.textContent = 'Retry';
      retry.addEventListener('click', refreshIntegrations);
      status.append(' ', retry);
    }
  }
  if (q && !intgLoading && !intgLoadError && !connected.length && !builtins.length && !rest.length && (!spCard || spCard.hidden)) {
    const empty = document.createElement('div');
    empty.className = 'intg-empty'; empty.setAttribute('role', 'status');
    empty.textContent = `No integrations match “${filter.trim()}”.`;
    const clear = document.createElement('button');
    clear.type = 'button'; clear.className = 'intg-retry'; clear.textContent = 'Clear search';
    clear.addEventListener('click', () => { const input = $('intgSearch'); if (input) { input.value = ''; renderIntgCatalog(''); input.focus(); } });
    empty.append(' ', clear); frag.append(empty);
  }
  host.append(frag);
}

async function toggleDailyBrief(on) {
  try {
    if (on) {
      const saved = await g.saveRoutine({ id: briefRoutine?.id, name: BRIEF_NAME, prompt: BRIEF_PROMPT, schedule: 'every day at 08:30', enabled: true });
      briefRoutine = saved || briefRoutine;
      showToast({ text: 'Daily brief every morning at 8:30' });
    } else if (briefRoutine) {
      await g.pauseRoutine(briefRoutine.id, true);
      showToast({ text: 'Daily brief turned off' });
    }
  } catch (err) {
    showToast({ text: `Could not change the daily brief${err?.message ? ': ' + err.message : ''}. Try the toggle again.`, kind: 'warn' });
  }
  refreshIntegrations();
}
function openConnectDrawer(card, slug, name, initialErr = '') {
  const existing = card.querySelector('.intg-drawer');
  if (existing && !initialErr) { existing.remove(); return; }
  existing?.remove();
  const drawer = document.createElement('div');
  drawer.className = 'intg-drawer';
  const hint = DIRECT_HINTS[slug] || { placeholder: 'API token or Custom MCP URL (https://…)', url: '' };
  if (initialErr) {
    const err = document.createElement('div'); err.className = 'intg-drawer-err'; err.textContent = initialErr; drawer.append(err);
  }
  const cid = document.createElement('div'); cid.className = 'intg-cid';
  const inp = document.createElement('input'); inp.className = 'intg-input'; inp.type = hint.pickFolder ? 'text' : 'password';
  inp.placeholder = hint.placeholder; inp.spellcheck = false; inp.autocomplete = 'off';
  const go = document.createElement('button'); go.type = 'button'; go.className = 'intg-btn'; go.textContent = 'Connect';
  cid.append(inp, go);
  drawer.append(cid);
  const foot = document.createElement('div'); foot.className = 'intg-drawer-actions';
  if (hint.pickFolder) {
    const pick = document.createElement('button'); pick.type = 'button'; pick.className = 'intg-mini-btn'; pick.textContent = 'Browse vault folder…';
    pick.onclick = async () => {
      try { const r = await g.integrationsPickFolder?.(); if (r && r.path) { inp.value = r.path; go.click(); } } catch {}
    };
    foot.append(pick);
  }
  if (hint.url) {
    const lnk = document.createElement('button'); lnk.type = 'button'; lnk.className = 'intg-link'; lnk.textContent = `Get ${name} token ↗`;
    lnk.onclick = () => g.openExternalUrl?.(hint.url).catch(() => {});
    foot.append(lnk);
  }
  if (foot.children.length) drawer.append(foot);
  const errBox = document.createElement('div'); errBox.className = 'intg-drawer-err'; errBox.hidden = true; drawer.append(errBox);
  const submit = async () => {
    const val = inp.value.trim(); if (!val) { inp.focus(); return; }
    go.disabled = true; go.textContent = 'Verifying…'; errBox.hidden = true;
    try {
      intgState = await g.integrationsConnectDirect(slug, name, val, '');
      renderIntgCatalog($('intgSearch')?.value || '');
    } catch (e) {
      go.disabled = false; go.textContent = 'Connect';
      errBox.textContent = String((e && e.message) || e || 'Could not connect. Check the token or URL, then click Connect to try again.'); errBox.hidden = false;
    }
  };
  go.onclick = submit;
  inp.addEventListener('keydown', (e) => { if (e.key === 'Enter') { e.preventDefault(); submit(); } });
  card.append(drawer);
  inp.focus();
}
$('intgSearch')?.addEventListener('input', (e) => renderIntgCatalog(e.target.value));
document.getElementById('intgCatalog')?.addEventListener('change', (e) => {
  if (e.target.closest('.intg-brief-toggle')) toggleDailyBrief(e.target.checked);
});
document.getElementById('intgCatalog')?.addEventListener('click', async (e) => {
  const chip = e.target.closest('.intg-chip');
  if (chip) { askPipFromNotch(chip.dataset.ask || chip.textContent); return; }
  if (e.target.closest('.intg-brief-now')) { askPipFromNotch(BRIEF_PROMPT); return; }
  const re = e.target.closest('.intg-recheck');
  if (re) { const c = re.closest('.intg-card'); if (c?.dataset.slug) checkIntegration(c.dataset.slug); return; }
  const btn = e.target.closest('.intg-action');
  if (!btn || btn.disabled) return;
  const card = btn.closest('.intg-card'); if (!card) return;
  const slug = card.dataset.slug || '', name = card.dataset.name || slug;
  const isConn = Boolean(intgState.apps?.[slug]?.connected);
  if (isConn) {
    btn.disabled = true; btn.textContent = 'Disconnecting…';
    try { intgState = await g.integrationsDisconnect(slug); }
    catch (err) { showToast({ text: `Could not disconnect ${name}${err?.message ? ': ' + err.message : ''}. Try again.`, kind: 'warn' }); }
    renderIntgCatalog($('intgSearch')?.value || '');
    return;
  }
  if (slug === 'obsidian') {
    try {
      const r = await g.integrationsPickFolder?.();
      if (r && r.path) {
        btn.disabled = true; btn.textContent = 'Linking…';
        intgState = await g.integrationsConnectDirect('obsidian', 'Obsidian', r.path, '');
        renderIntgCatalog($('intgSearch')?.value || '');
        return;
      }
    } catch {}
    openConnectDrawer(card, slug, name);
    return;
  }
  // Browser sign-in: direct official MCP OAuth 2.1 DCR or the zero-key Connect bridge.
  btn.disabled = true; btn.textContent = 'Connecting…';
  try {
    intgState = await g.integrationsConnectOAuth(slug, name);
    renderIntgCatalog($('intgSearch')?.value || '');
  } catch (err) {
    btn.disabled = false; btn.textContent = 'Connect';
    openConnectDrawer(card, slug, name, String((err && err.message) || err || 'Browser sign-in did not finish. Paste a token or URL below, or click Connect to try again.').replace(/^[A-Z_]+:\s*/, ''));
  }
});
$('askClipHead')?.addEventListener('click', () => { expand(false); g.askClipboard(); });
$('openSettings').addEventListener('click', () => { expand(false); g.openSettings(); });
$('quitApp').addEventListener('click', () => g.quitApp());
$('voiceStatus')?.addEventListener('click', () => { if ($('voiceStatus')?.classList.contains('error')) g.openSettings(); });

g.onState(applyState); g.getState().then(applyState).catch(() => {});
g.onVoiceLevel?.((lvl) => setVoiceLevel(lvl));
if (g.onBodyState) g.onBodyState(applyBody);
if (g.getBodyState) g.getBodyState().then(applyBody).catch(() => {});
g.onAgentsChanged((list) => { agents = list || []; renderAgents(); updateLabel(); if (pet) pet.setBusy(petBusy()); });
const loadJobs = () => g.listJobs?.().then((list) => { jobs = list || []; renderAgents(); updateLabel(); if (pet) pet.setBusy(petBusy()); }).catch(() => {});
let jobTimer = null;
g.onJobUpdated?.(() => { clearTimeout(jobTimer); jobTimer = setTimeout(loadJobs, 150); });
g.onJobApproval?.(() => { Earcons?.play('needsYou'); loadJobs(); });
g.onJobsSpawned?.(() => { Earcons?.play('agentStart'); loadJobs(); });
g.onJobDone?.(() => Earcons?.play('agentDone'));
g.onNotchToast?.(showToast);
g.onNotchLiveEvent?.(handleLiveEvent);
g.onNotchDocked?.(({ docked }) => {
  if (docked && !wasDocked) bump();
  wasDocked = Boolean(docked);
});
loadJobs();
g.listAgents().then((list) => { agents = list || []; renderAgents(); updateLabel(); if (pet) pet.setBusy(petBusy()); }).catch(() => renderAgents());
g.onNotchGreet(({ text }) => { if (currentState !== 'idle') return; greetUntil = Date.now() + 5000; $('sub').textContent = text; bump(); setTimeout(updateLabel, 5100); });
if (g.getAudioStatus) g.getAudioStatus().then(audioStatus).catch(() => {});
if (g.onAudioStatus) g.onAudioStatus(audioStatus);
Promise.all([g.listProviders().catch(() => []), g.getSettings()]).then(([p, s]) => { providers = p; settings = s; updateModel(); }).catch(() => {});
g.onSettingsChanged((s) => { settings = s; updateModel(); });
setMascot(M.forState('idle')); renderAgents(); updateLabel(); updateStatusCircle();
