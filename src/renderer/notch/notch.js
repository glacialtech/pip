'use strict';
const $ = (id) => document.getElementById(id);
const g = window.pip, M = window.Mascot, Cards = window.PipCards, Earcons = window.PipEarcons;
const notch = $('notch');
let expanded = false, interactive = false, currentState = 'idle', agents = [], greetUntil = 0;
let openTimer = null, closeTimer = null, toastTimer = null, latestBody = null, tab = 'home';
let providers = [], settings = null, jobs = [], wasDocked = false;
let quickLocked = false, quickBusy = false, quickThreadId = null, quickBuffer = '', quickOpenedAt = 0, quickReqSeq = 0;
let suppressHoverUntil = 0;

// Soft click feedback on the notch's controls (honors the companion sounds toggle).
Earcons?.configure({ enabled: () => settings?.companion?.sounds !== false });
Earcons?.bindClicks(document);

// Hold-to-open countdown ring that follows the cursor while you rest on the bar.
// Lives on <body> so the notch's overflow:hidden never clips it.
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
function startHold(x, y) {
  const rn = notch.getBoundingClientRect();
  holdRelX = Math.max(0, Math.min(rn.width || 118, x - rn.left));
  holdRelY = Math.max(0, Math.min(rn.height || 11, y - rn.top));
  holdStart = performance.now();
  if (!holdActive) {
    holdActive = true;
    reportHitRegion();
  }
  holdRing.style.display = 'block'; hrFill.style.strokeDashoffset = HR_C.toFixed(2); placeHold();
  requestAnimationFrame(() => holdRing.classList.add('on'));
  cancelAnimationFrame(holdRaf);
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
  holdRelX = Math.max(0, Math.min(rn.width || 118, x - rn.left));
  holdRelY = Math.max(0, Math.min(rn.height || 11, y - rn.top));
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
  working: 'On it', approval: 'Needs your approval', speaking: 'Talking with you', error: 'Needs a moment'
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

function showToast(payload) {
  const text = String(payload?.text || '').trim();
  if (!text) return;
  greetUntil = Date.now() + 4200;
  $('sub').textContent = text;
  bump();
  const pt = $('panelToast');
  pt.textContent = text;
  pt.className = 'panel-toast' + (payload?.kind === 'warn' ? ' warn' : '');
  pt.hidden = false;
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => { pt.hidden = true; updateLabel(); }, 4200);
}

function handleLiveEvent(evt) {
  if (!evt) return;
  if (evt.type === 'meeting') {
    const text = evt.pillText || `Meeting: ${evt.title}`;
    greetUntil = Date.now() + 8000;
    $('sub').textContent = text;
    bump();
    showToast({ text: `${text} — click to join`, kind: 'info' });
    if (evt.joinUrl) {
      $('sub').style.cursor = 'pointer';
      $('sub').onclick = (e) => { e.stopPropagation(); g.openExternalUrl?.(evt.joinUrl).catch(() => {}); };
    }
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
    error: 'pip · needs a moment'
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

function selectTab(next, { selectAll = false } = {}) {
  const prev = tab;
  tab = next;
  for (const b of document.querySelectorAll('.tab')) { const on = b.dataset.tab === next; b.classList.toggle('active', on); b.setAttribute('aria-selected', String(on)); }
  for (const v of document.querySelectorAll('.view')) v.hidden = v.dataset.view !== next;
  notch.classList.toggle('quick-active', next === 'quick');
  if (next === 'quick') {
    quickLocked = true;
    quickOpenedAt = Date.now();
    focusQuickInput(selectAll);
    g.setNotchFocus?.(true).then(() => focusQuickInput(selectAll)).catch(() => focusQuickInput(selectAll));
  } else if (prev === 'quick' && quickLocked) {
    quickLocked = false;
    g.setNotchFocus?.(false).catch(() => {});
  }
  syncQuickHeight();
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
  if (on !== interactive) { interactive = on; g.setNotchInteractive(on).catch(() => {}); }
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

// The pet lives in the panel "home": a fixed blue cloud blob (no shape morphing,
// no state recolouring), driven by the pet engine — smooth roaming, petting,
// feeding, level/XP. Separate from the state-driven pill mascot.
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

function expand(on, preferredTab = null) {
  clearTimeout(openTimer); clearTimeout(closeTimer); openTimer = null; closeTimer = null;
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
  $('presence').setAttribute('aria-expanded', String(on));
  $('presence').setAttribute('aria-label', on ? 'collapse pip' : 'expand pip');
  $('panel').inert = !on;
  setInteractive(on || orbOpen);
  if (!on && notch.contains(document.activeElement)) document.activeElement.blur();
  if (on) {
    const nextTab = preferredTab || (tab === 'quick' ? 'home' : tab);
    selectTab(nextTab, { selectAll: preferredTab === 'quick' });
    ensurePet(); if (pet) pet.setActive(true);
  } else {
    notch.classList.remove('quick-has-reply');
    if (pet) pet.setActive(false);
  }
  reportHitRegion();
}

function scheduleClose() {
  if (quickLocked) return;
  clearTimeout(openTimer); clearTimeout(closeTimer); openTimer = null;
  closeTimer = setTimeout(() => expand(false), 220);
}

function pointInRect(x, y, r, pad = 6) {
  return r && r.width > 0 && x >= r.left - pad && x <= r.right + pad && y >= r.top - pad && y <= r.bottom + pad;
}

let waitForPointerExit = false;
function handleHover(x, y) {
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
    // Hold the pointer on the bar for 2s to open the notch; the ring by the cursor counts it down.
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

// Report the notch's visible hit-region to the backend so the window is clipped to the
// exact pill / dock / expanded panel — zero empty transparent area around the pill catches
// clicks (so close/maximize buttons and tabs right next to the pill stay 100% clickable).
let hitRaf = 0, lastSentW = 0, lastSentH = 0;
function reportHitRegion() {
  if (!g.setNotchHitRegion) return;
  cancelAnimationFrame(hitRaf);
  hitRaf = requestAnimationFrame(() => {
    const cx = window.innerWidth / 2;
    // Use the exact target CSS footprint of .notch rather than mid-transition rects so
    // collapsing immediately releases the surrounding titlebar area instead of holding it
    // for 460ms while CSS width/height animate down.
    const quickActive = expanded && notch.classList.contains('quick-active');
    const quickReply = expanded && notch.classList.contains('quick-has-reply');
    const targetNotchW = expanded ? (quickActive ? 660 : 480) : 118;
    const targetNotchH = expanded ? (quickReply ? 238 : (quickActive ? 196 : 188)) : 11;

    let maxExt = targetNotchW / 2;
    let maxBottom = targetNotchH;

    // While the hold-to-open countdown ring is actively animating next to the cursor on
    // the collapsed 118x11 pill, temporarily expand the transparent canvas to 176x42 so the
    // 15x15 ring at (x+13, y+9) is never clipped; stopHold() snaps it right back to 118x11.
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
    if (nextW <= 0 || nextH <= 0 || (nextW === lastSentW && nextH === lastSentH)) return;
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
} catch { /* observers unavailable */ }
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
  $('quickSend').textContent = '…';
  renderQuickReply('Thinking…', true);
  try {
    const res = await g.askNotch(text, quickThreadId);
    if (reqId !== quickReqSeq) return;
    quickThreadId = res?.threadId || quickThreadId;
    $('quickOpenChat').hidden = !quickThreadId;
    renderQuickReply(res?.text || quickBuffer || '(no reply)', false);
    focusQuickInput();
  } catch (err) {
    if (reqId !== quickReqSeq) return;
    $('quickInput').value = text;
    renderQuickReply(err?.message || 'Stopped.', true);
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
g.onNotchQuickError?.(({ error }) => renderQuickReply(error || 'Stopped.', true));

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
$('quickBackBtn')?.addEventListener('click', () => selectTab('home'));
$('openChatHead')?.addEventListener('click', () => { expand(false); g.focusHome(); });
$('askClipHead')?.addEventListener('click', () => { expand(false); g.askClipboard(); });
$('openSettings').addEventListener('click', () => { expand(false); g.openSettings(); });
$('quitApp').addEventListener('click', () => g.quitApp());
$('voiceStatus')?.addEventListener('click', () => { if ($('voiceStatus')?.classList.contains('error')) g.openSettings(); });

g.onState(applyState); g.getState().then(applyState).catch(() => {});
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
setMascot(M.forState('idle')); renderAgents(); updateLabel(); updateStatusCircle(); ensurePet();
