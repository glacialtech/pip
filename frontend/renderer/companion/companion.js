'use strict';
const $ = (id) => document.getElementById(id);
const g = window.pip, M = window.Mascot, Cards = window.PipCards, Earcons = window.PipEarcons;
const buddy = $('buddy'), mascotEl = $('mascot'), bubble = $('bubble'), canvas = $('draw');
const MASCOT = 46;
// The mascot redraws itself all the time, so it only exists while it is on screen.
let mascotView = null, mascotArt = null, mascotTint = null;
function mountMascot() {
  if (mascotView) return;
  mascotView = window.PixelMascot ? window.PixelMascot.mount(mascotEl, { px: MASCOT }) : (window.PipBlob ? window.PipBlob.mountMascot(mascotEl, { size: MASCOT }) : null);
  if (mascotTint) mascotView?.setColors?.(mascotTint);
  if (mascotArt) mascotView?.apply(mascotArt);
}
function unmountMascot() {
  mascotView?.destroy?.();
  mascotView = null;
}
const ctx = canvas.getContext('2d');
const penTip = $('screenPenTip');
const pipPointer = $('pipPointer');
const pointerFlight = { fromX: 0, fromY: 0, x: 0, y: 0, toX: 0, toY: 0, start: 0, ms: 0, active: false };
function movePipPointer(x, y, ms) {
  if (!pipPointer) return;
  pointerFlight.fromX = pointerFlight.active ? pointerFlight.x : x;
  pointerFlight.fromY = pointerFlight.active ? pointerFlight.y : y;
  pointerFlight.toX = x; pointerFlight.toY = y;
  pointerFlight.start = performance.now();
  pointerFlight.ms = motionPreference.matches ? 0 : Math.max(0, Math.min(1000, Number(ms) || 0));
  pointerFlight.active = true;
  pipPointer.hidden = false;
  wake();
}
function updatePipPointer(t) {
  if (!pointerFlight.active || !pipPointer) return false;
  const p = pointerFlight.ms ? clamp((t - pointerFlight.start) / pointerFlight.ms, 0, 1) : 1;
  const curved = ease(p);
  pointerFlight.x = pointerFlight.fromX + (pointerFlight.toX - pointerFlight.fromX) * curved;
  pointerFlight.y = pointerFlight.fromY + (pointerFlight.toY - pointerFlight.fromY) * curved;
  const angle = motionPreference.matches ? 0 : 360 * curved;
  pipPointer.style.transform = `translate3d(${(pointerFlight.x - 2).toFixed(1)}px, ${(pointerFlight.y - 2).toFixed(1)}px, 0) rotate(${angle.toFixed(1)}deg)`;
  return p < 1;
}
const FONT_FAMILY = '"Shantell Sans", "Comic Neue", "Patrick Hand", "Comic Sans MS", cursive, sans-serif';

const screenPen = { x: 0, y: 0, angle: -15, active: false };
function updateScreenPenTip(x, y, active, dt = 16) {
  if (!penTip) return;
  if (!active) {
    penTip.hidden = true;
    screenPen.active = false;
    return;
  }
  penTip.hidden = false;
  if (!screenPen.active) {
    screenPen.x = x;
    screenPen.y = y;
    screenPen.angle = -15;
    screenPen.active = true;
  } else {
    const clampedDt = Math.min(64, Math.max(4, dt));
    const k = 1 - Math.exp(-clampedDt * 0.032);
    const prevX = screenPen.x;
    screenPen.x += (x - screenPen.x) * k;
    screenPen.y += (y - screenPen.y) * k;
    const vx = (screenPen.x - prevX) * (16 / clampedDt);
    const targetAng = Math.max(-28, Math.min(-4, -15 + vx * 0.35));
    screenPen.angle += (targetAng - screenPen.angle) * k;
  }
  penTip.style.transform = `translate3d(${(screenPen.x - 3).toFixed(2)}px, ${(screenPen.y - 27).toFixed(2)}px, 0) rotate(${screenPen.angle.toFixed(2)}deg)`;
}
const motionPreference = window.matchMedia('(prefers-reduced-motion: reduce)');
const clamp = (v, lo, hi) => Math.max(lo, Math.min(hi, v));

// The question before a risky action. The core keeps the real deadline and every
// rule about what counts as an answer; this only draws it and passes clicks on.
const YES_LABEL = { send: 'Send', pay: 'Pay', delete: 'Delete', close: 'Close', confirm: 'Do it' };
// The core ignores a yes in the first half second. The button waits a little longer.
const SETTLE_MS = 600;
const EDGE = 12, TASKBAR = 52, BESIDE = 36, BESIDE_WIDE = 110;
const reviewCard = $('review'), reviewTime = $('reviewTime'), reviewRing = $('reviewRing');
let activeReview = null, latestReviewId = 0, closedReviewId = 0;
let reviewEnds = 0, reviewLast = 0, reviewTick = null, reviewArm = null, reviewNoteUntil = 0, hovering = false;

const overlaps = (a, b) => a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h;

// Below the control, else above or beside it, always whole on the screen. `keepOff`
// holds what pip already draws. Without a place that fits it goes bottom centre.
function placePill(w, h, at, keepOff) {
  const chip = keepOff.find((r) => r.chip);
  const maxX = Math.max(EDGE, innerWidth - w - EDGE), maxY = Math.max(EDGE, innerHeight - h - TASKBAR);
  const spots = !at ? [] : [
    { x: clamp(at.x - w / 2, EDGE, maxX), y: at.y + BESIDE },
    { x: clamp(at.x - w / 2, EDGE, maxX), y: at.y - BESIDE - h },
    { x: at.x + BESIDE_WIDE, y: clamp(at.y - h / 2, EDGE, maxY) },
    { x: at.x - BESIDE_WIDE - w, y: clamp(at.y - h / 2, EDGE, maxY) }
  ];
  if (at && chip && at.y > chip.y) spots.push({ x: spots[0].x, y: chip.y - EDGE - h });
  const free = (p) => p.x >= EDGE && p.x <= maxX && p.y >= EDGE && p.y <= maxY && !keepOff.some((r) => overlaps({ ...p, w, h }, r));
  return spots.find(free) || { x: clamp((innerWidth - w) / 2, EDGE, maxX), y: Math.max(EDGE, Math.min(maxY, chip ? chip.y - EDGE - h : maxY)) };
}

function pillKeepOff() {
  // The closed notch sits in its own window above this one.
  const taken = [{ x: innerWidth / 2 - 65, y: 0, w: 130, h: 14 }];
  const chip = document.querySelector('.control-chip').getBoundingClientRect();
  if (chip.width) taken.push({ x: chip.x - 8, y: chip.y - 8, w: chip.width + 16, h: chip.height + 16, chip: true });
  return taken;
}

function placeReview() {
  if (!activeReview) return;
  const at = Number.isFinite(activeReview.x) && Number.isFinite(activeReview.y)
    ? { x: activeReview.x * innerWidth, y: activeReview.y * innerHeight } : null;
  const w = reviewCard.offsetWidth, h = reviewCard.offsetHeight;
  const spot = placePill(w, h, at, pillKeepOff());
  reviewCard.style.left = `${Math.round(spot.x)}px`;
  reviewCard.style.top = `${Math.round(spot.y)}px`;
  reportReviewArea();
  const left = spot.x - MASCOT - 8;
  const x = left >= EDGE ? left : spot.x + w + 8, y = spot.y + (h - MASCOT) / 2;
  if (act?.x !== x || act?.y !== y) flyMascot(x, y);
}

function reportReviewArea() {
  const rect = reviewCard.getBoundingClientRect();
  g?.setReviewArea?.(activeReview ? { x: rect.x, y: rect.y, w: rect.width, h: rect.height } : null)?.catch?.(() => {});
}

function drawReviewTime() {
  const question = activeReview;
  if (!question) return;
  const left = question.held
    ? Math.max(0, Math.min(Number.isFinite(question.timeoutMs) ? question.timeoutMs : 15000, reviewLast - now()))
    : Math.max(0, reviewEnds - now());
  reviewRing.style.strokeDashoffset = String(100 - 100 * clamp(left / (question.totalMs || 15000), 0, 1));
  if (now() >= reviewNoteUntil) reviewTime.textContent = `${Math.ceil(left / 1000)} s`;
  // The core closes the question itself. This only catches a missed event.
  const hardEnd = question.held ? reviewLast : reviewEnds;
  if (now() > hardEnd + 1500) {
    if (question.held) reviewLast = now(); else reviewEnds = now();
    g?.getReview?.().then((current) => applyReview(current || { id: question.id, open: false })).catch(() => {});
  }
}

function applyReview(question) {
  if (question && (!Number.isSafeInteger(question.id) || question.id < latestReviewId)) return;
  if (question?.open && question.id <= closedReviewId) return;
  if (question) latestReviewId = question.id;
  if (!question?.open) {
    if (!activeReview) { closedReviewId = Math.max(closedReviewId, question?.id || 0); return; }
    closedReviewId = Math.max(closedReviewId, activeReview.id);
    clearInterval(reviewTick); clearTimeout(reviewArm);
    reviewTick = reviewArm = null; activeReview = null; hovering = false;
    reviewCard.hidden = true;
    $('reviewSay').textContent = '';
    reportReviewArea();
    setPhase({ phase: 'working' });
    endAct();
    return;
  }
  const isNew = activeReview?.id !== question.id;
  activeReview = question;
  reviewEnds = now() + (Number.isFinite(question.timeoutMs) ? question.timeoutMs : 15000);
  if (Number.isFinite(question.longestMs)) reviewLast = now() + question.longestMs;
  else if (isNew) reviewLast = now() + 60000;
  reviewCard.classList.toggle('held', Boolean(question.held));
  if (isNew) {
    const summary = String(question.summary || 'Do this'), yes = YES_LABEL[question.kind] || YES_LABEL.confirm;
    reviewNoteUntil = 0; hovering = false;
    $('reviewSummary').textContent = $('reviewSummary').title = summary;
    $('reviewYes').textContent = yes;
    $('reviewAll').hidden = !question.allowAll;
    $('reviewAll').title = question.app ? `pip stops asking about this in ${question.app} until this task is done` : '';
    $('reviewNo').disabled = false;
    armReview(false);
    clearTimeout(reviewArm);
    reviewArm = setTimeout(() => armReview(true), SETTLE_MS);
    reviewCard.hidden = false;
    setPhase({ phase: 'waiting' });
    $('reviewSay').textContent = `pip asks: ${summary}? Press ${yes} or Cancel with the mouse. Escape cancels. If a chat asked, you can answer yes or no there. ${Math.ceil((reviewEnds - now()) / 1000)} seconds left.`;
    clearInterval(reviewTick);
    reviewTick = setInterval(drawReviewTime, 250);
  }
  drawReviewTime();
  if (isNew) placeReview();
}

function armReview(on) { $('reviewYes').disabled = $('reviewAll').disabled = !on; }

async function replyReview(yes, all = false) {
  const question = activeReview;
  if (!question) return;
  armReview(false);
  $('reviewNo').disabled = yes === false;
  try {
    const accepted = await g.answerReview(question.id, yes, all);
    if (accepted) { applyReview({ id: question.id, open: false }); return; }
    const current = await g.getReview();
    if (activeReview?.id !== question.id) return;
    if (!current) { applyReview({ id: question.id, open: false }); return; }
    applyReview(current);
    noteReview('Press again');
  } catch {
    if (activeReview?.id === question.id) noteReview('Not sent, press again');
  }
  if (activeReview?.id === question.id) { armReview(true); $('reviewNo').disabled = false; }
}
function noteReview(text) { reviewNoteUntil = now() + 2000; reviewTime.textContent = text; }

// Only a pointer says yes. Return on its way from pip's own typing, or a press that
// comes through UI Automation, arrives as a click without a pointer.
const byHand = (event) => event.isTrusted && event.detail > 0 && Boolean(event.pointerType);
$('reviewNo').addEventListener('click', () => replyReview(false));
$('reviewYes').addEventListener('click', (event) => { if (byHand(event)) replyReview(true); });
$('reviewAll').addEventListener('click', (event) => { if (byHand(event)) replyReview(true, true); });
document.addEventListener('keydown', (event) => {
  if (activeReview && event.key === 'Escape') { event.preventDefault(); replyReview(false); }
});

function hoverReview(on) {
  if (on === hovering || !activeReview) return;
  hovering = on;
  g?.hoverReview?.(activeReview.id, on).then((current) => { if (current && hovering === on) applyReview(current); }).catch(() => {});
}
reviewCard.addEventListener('pointerenter', () => hoverReview(true));
reviewCard.addEventListener('pointerleave', () => hoverReview(false));
// The overlay stops getting the mouse once the pointer is off the pill, so the
// pointer position from the core decides as well.
function hoverAt(x, y) {
  if (!activeReview) return;
  const rect = reviewCard.getBoundingClientRect();
  hoverReview(x >= rect.left && x < rect.right && y >= rect.top && y < rect.bottom);
}
new ResizeObserver(() => { if (activeReview) placeReview(); }).observe(reviewCard);
window.addEventListener('resize', placeReview);

// How the run is doing. The chip and the mascot's face follow it.
const PHASES = { working: 'pip is using your computer', paused: 'Paused', waiting: 'Waiting for you' };
let phase = 'working', runLabel = '';
function setPhase(event) {
  phase = PHASES[event?.phase] ? event.phase : 'working';
  const text = PHASES[phase], extra = phase === 'working' ? runLabel : String(event?.label || '');
  $('control').dataset.phase = phase;
  if ($('controlState').textContent !== text) $('controlState').textContent = text;
  $('controlLabel').textContent = extra === text ? '' : extra;
  // While pip waits, Escape answers the question, and the pill says so.
  $('controlStop').hidden = phase === 'waiting';
  showFace();
}

// Where pip acts: the mascot flies there, a click leaves a ripple.
const HOLD_MS = 1800, RIPPLE_MS = 520, LABEL_MAX = 28;
const actLabel = $('actLabel');
let act = null, ripple = null, actTimer = null;

function shortLabel(text) {
  const chars = [...String(text || '').replace(/\s+/g, ' ').trim()];
  return chars.length > LABEL_MAX ? chars.slice(0, LABEL_MAX - 1).join('').trimEnd() + '…' : chars.join('');
}

// Top left of the mascot itself. The buddy box also holds the label and the bubble.
function mascotAt() {
  if (act) return act.flight ? window.PipFlight.poseAt(act.flight, now() / 1000).point : { x: act.x, y: act.y };
  if (hiddenNow) {
    return mascot.cursor.x > 0 ? { x: mascot.cursor.x + 16, y: mascot.cursor.y + 6 } : { x: innerWidth / 2 - MASCOT / 2, y: 6 };
  }
  return { x: flipped ? mascot.x + bw - MASCOT : mascot.x, y: mascot.y + (bh - MASCOT) / 2 };
}

function flyMascot(x, y, { label = '', click = null, hold = 0 } = {}) {
  const from = mascotAt();
  buddy.classList.add('acting');
  // The next action came before the mascot arrived. Its click still happened.
  if (act?.click) startRipple(act.click);
  clearTimeout(actTimer); actTimer = null;
  clearTimeout(dockTimer); dockTimer = null;
  actLabel.textContent = shortLabel(label);
  actLabel.hidden = !actLabel.textContent;
  const flies = !motionPreference.matches && window.PipFlight && Math.hypot(x - from.x, y - from.y) > 2;
  act = { x, y, click, hold, landed: false, flight: flies ? window.PipFlight.planFlight(from, { x, y }, now() / 1000, 'fast') : null };
  if (mascot.dockedNotified) { mascot.dockedNotified = false; g?.notifyDocked?.(false); }
  wake();
}

function startRipple(spot) { ripple = { ...spot, start: now() }; }

function showControlAct(event) {
  const { x, y, kind, label, ms } = event || {};
  if (![x, y].every((v) => Number.isFinite(v) && v >= 0 && v <= 1) || kind === 'review' || activeReview) return;
  const px = x * innerWidth, py = y * innerHeight;
  movePipPointer(px, py, ms);
  // Above the spot, so the face does not cover what pip works on.
  const above = py - MASCOT - 18;
  flyMascot(clamp(px - MASCOT / 2, EDGE, innerWidth - MASCOT - EDGE), above >= EDGE ? above : py + 28,
    { label, click: kind === 'click' ? { x: px, y: py } : null, hold: HOLD_MS });
}

function endAct() {
  clearTimeout(actTimer); actTimer = null;
  if (act) {
    const at = mascotAt();
    buddy.classList.remove('acting');
    act = null;
    actLabel.hidden = true;
    mascotEl.style.rotate = mascotEl.style.scale = '';
    mascot.x = flipped ? at.x + MASCOT - bw : at.x;
    mascot.y = at.y;
    mascot.mode = 'cursor';
  }
  syncCursorPresence();
  wake();
}

function moveAct(t) {
  const flying = act.flight && !motionPreference.matches && !window.PipFlight.finishedAt(act.flight, t / 1000);
  const pose = flying ? window.PipFlight.poseAt(act.flight, t / 1000) : { point: { x: act.x, y: act.y }, tilt: 0, scale: 1 };
  if (flying) drawTrail(window.PipFlight.trailAt(act.flight, t / 1000));
  else act.flight = null;
  if (!flying && !act.landed) {
    act.landed = true;
    if (act.click) { startRipple(act.click); act.click = null; }
    if (act.hold) actTimer = setTimeout(endAct, act.hold);
  }
  setHidden(false);
  const flip = act.x > innerWidth * 0.65;
  if (flip !== flipped) { flipped = flip; buddy.classList.toggle('flip', flip); }
  mascot.x = flip ? pose.point.x + MASCOT - bw : pose.point.x;
  mascot.y = pose.point.y - (bh - MASCOT) / 2;
  lastTransform = `translate3d(${mascot.x.toFixed(1)}px, ${mascot.y.toFixed(1)}px, 0)`;
  buddy.style.transform = lastTransform;
  // Only the mascot tilts, so the label beside it stays readable.
  mascotEl.style.rotate = `${pose.tilt.toFixed(2)}deg`;
  mascotEl.style.scale = pose.scale.toFixed(3);
  return Boolean(flying);
}

function drawTrail(dots) {
  ctx.fillStyle = '#8fb6ff';
  for (const dot of dots) {
    ctx.globalAlpha = dot.alpha;
    ctx.beginPath(); ctx.arc(dot.point.x + MASCOT / 2, dot.point.y + MASCOT / 2, dot.size, 0, Math.PI * 2); ctx.fill();
  }
  ctx.globalAlpha = 1;
}

function drawRipple(t) {
  if (!ripple) return false;
  const p = (t - ripple.start) / RIPPLE_MS;
  if (p >= 1) { ripple = null; return false; }
  const still = motionPreference.matches;
  ctx.globalAlpha = still ? 1 : 1 - Math.max(0, p);
  ctx.beginPath(); ctx.arc(ripple.x, ripple.y, still ? 18 : 8 + 24 * ease(p), 0, Math.PI * 2);
  ctx.strokeStyle = CASING; ctx.lineWidth = 5; ctx.stroke();
  ctx.strokeStyle = '#8fb6ff'; ctx.lineWidth = 2.4; ctx.stroke();
  ctx.globalAlpha = 1;
  return true;
}

function resize() {
  const dpr = window.devicePixelRatio || 1;
  canvas.width = Math.round(innerWidth * dpr);
  canvas.height = Math.round(innerHeight * dpr);
  ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
}
canvas.width = canvas.height = 1;
window.addEventListener('resize', () => { if (shapes.length) { resize(); wake(); } });
const now = () => performance.now();
const ease = (t) => t < 0 ? 0 : t > 1 ? 1 : 1 - Math.pow(1 - t, 3);

function normCoord(raw, maxDim) {
  if (raw == null) return 0;
  let num = raw;
  if (typeof raw === 'string') {
    const s = raw.trim();
    if (s.endsWith('%')) {
      const p = parseFloat(s);
      return !isNaN(p) ? (p / 100) * maxDim : 0;
    }
    num = parseFloat(s);
  }
  if (typeof num !== 'number' || isNaN(num)) return 0;
  if (num >= 0 && num <= 1) return num * maxDim;
  if (num > 1 && num <= 1000) return (num / 1000) * maxDim;
  return Math.min(maxDim, Math.max(0, num));
}

function parsePoint(p) {
  if (!p) return [innerWidth * 0.5, innerHeight * 0.5];
  let x = 0, y = 0;
  if (Array.isArray(p)) { x = p[0]; y = p[1]; }
  else if (typeof p === 'object') { x = p.x ?? p.left ?? p.cx ?? 0; y = p.y ?? p.top ?? p.cy ?? 0; }
  return [normCoord(x, innerWidth), normCoord(y, innerHeight)];
}

function parseSize(s) {
  if (!s) return [innerWidth * 0.2, innerHeight * 0.1];
  let w = 0, h = 0;
  if (Array.isArray(s)) { w = s[0]; h = s[1]; }
  else if (typeof s === 'object') { w = s.w ?? s.width ?? 0; h = s.h ?? s.height ?? 0; }
  return [normCoord(w, innerWidth), normCoord(h, innerHeight)];
}

const P = (a) => parsePoint(a);

let compCfg = { dockWhenIdle: true, shakeToDetach: true, sounds: true };
if (Earcons) { Earcons.configure({ enabled: () => compCfg.sounds !== false }); Earcons.bindClicks(document); }
function applySettings(s) {
  if (!s) return;
  const prevDock = compCfg.dockWhenIdle;
  if (s.companion) compCfg = { ...compCfg, ...s.companion };
  const squadId = s.squad_pack_id || s.mascot?.squadPack || 'classicClouds';
  const squad = M?.getSquad ? M.getSquad(squadId) : null;
  if (squad && mascotEl) {
    mascotEl.style.filter = squad.filter !== 'none' ? `${squad.filter} drop-shadow(0 4px 10px rgba(0,0,0,.45))` : 'drop-shadow(0 4px 10px rgba(0,0,0,.45))';
    mascotTint = squad.filter === 'none' ? '#4c8dff' : (squad.accent || '#4c8dff');
    mascotView?.setColors?.(mascotTint);
  }
  syncCursorPresence();
}

const IDLE_DOCK_MS = 180;
const mascot = { mode: 'docked', x: innerWidth * 0.5, y: -8, tx: innerWidth * 0.5, ty: -8, cursor: { x: -200, y: -200 }, bornTarget: 0, bob: Math.random() * 6, dockedNotified: true };
let state = 'idle', bodyState = null, assetSrc = '', dockTimer = null;
let activeAgentList = [], activeJobList = [];

function countActiveTasks() {
  const TERMINAL = new Set(['done', 'failed', 'stopped', 'interrupted', 'error']);
  const liveAgents = activeAgentList.filter((a) => a && !TERMINAL.has(a.state));
  const liveJobs = activeJobList.filter((t) => {
    const phase = t?.details?.phase || t?.status || '';
    return phase && !TERMINAL.has(phase) && phase !== 'paused';
  });
  return liveAgents.length + liveJobs.length;
}

function shouldShowByCursor() {
  return Boolean(activeReview) || Boolean(act) || state !== 'idle'
    || Boolean(bodyState?.state && bodyState.state !== 'idle')
    || bubble.classList.contains('show')
    || Boolean($('control')?.classList.contains('on'))
    || shapes.length > 0
    || crewActors.size > 0
    || countActiveTasks() > 0;
}

function syncCursorPresence() {
  if (shouldShowByCursor()) {
    if (mascot.mode === 'docked' || mascot.mode === 'hidden') undock(false);
    else if (mascot.mode !== 'point') setMode('cursor');
  } else {
    scheduleDock(IDLE_DOCK_MS);
  }
}

function refreshActiveTasks() {
  Promise.all([
    g?.listAgents?.().catch(() => []) ?? [],
    g?.listJobs?.().catch(() => []) ?? []
  ]).then(([ag, jb]) => {
    activeAgentList = Array.isArray(ag) ? ag : [];
    activeJobList = Array.isArray(jb) ? jb : [];
    syncCursorPresence();
  }).catch(() => {});
}

// A run that waits or steps back shows on the face too.
function showFace() {
  if (phase === 'waiting') showAsset(M.forState('needs'));
  else if (phase === 'paused') showAsset(M.forBody({ expression: 'sleepy' }));
  else showAsset(bodyState ? M.forBody(bodyState) : M.forState(state));
}
function showAsset(art) {
  mascotArt = art;
  if (mascotView) mascotView.apply(art);
  else if (!window.PixelMascot && !window.PipBlob && art.src !== assetSrc) { mascotEl.src = art.src; assetSrc = art.src; }
  mascotEl.classList.toggle('animated', art.anim);
  mascotEl.classList.toggle('speaking', state === 'speaking' && !art.anim);
}
try { showAsset(M.forState('idle')); } catch {}

function canDock() {
  return !shouldShowByCursor();
}
function scheduleDock(delay = IDLE_DOCK_MS) {
  clearTimeout(dockTimer); dockTimer = null;
  if (!canDock() || mascot.mode === 'docked' || mascot.mode === 'hidden') return;
  dockTimer = setTimeout(() => { dockTimer = null; if (canDock()) setMode('docked'); }, delay);
}
function undock(playCue = false) {
  clearTimeout(dockTimer); dockTimer = null;
  if (!shouldShowByCursor()) return;
  if (mascot.mode === 'docked' || mascot.mode === 'hidden') {
    mascot.x = mascot.cursor.x > 0 ? mascot.cursor.x + 16 : Math.round(innerWidth / 2 - bw / 2);
    mascot.y = mascot.cursor.y > 0 ? mascot.cursor.y + 6 : 6;
    if (mascot.dockedNotified) { mascot.dockedNotified = false; g?.notifyDocked?.(false); }
    if (playCue) Earcons?.play('undock');
  }
  setMode('cursor');
}

const shake = { lastX: null, anchorX: null, dir: 0, flips: [] };
function observeCursorShake(x) {
  shake.lastX = x;
  shake.anchorX = x;
}

function pulseControlGlow(xFrac, yFrac, colorHex) {
  const ctrlEl = $('control');
  if (!ctrlEl) return;
  if (colorHex) ctrlEl.style.setProperty('--ctrl-color', colorHex);
}

if (g) {
  g.onReviewState?.(applyReview);
  g.onControlAct?.(showControlAct);
  g.onControlPhase?.(setPhase);
  g.getSettings?.().then(applySettings).catch(() => {});
  g.onSettingsChanged?.(applySettings);
  g.onCursorPos((p) => {
    mascot.cursor.x = p.x; mascot.cursor.y = p.y; observeCursorShake(p.x);
    hoverAt(p.x, p.y);
    if (mascot.mode === 'cursor' && !act) wake();
  });
  g.onState(applyState); g.getState().then(applyState).catch(() => {});
  g.onBodyState?.(applyBody);
  g.getBodyState?.().then(applyBody).catch(() => {});
  g.onBubbleStart(() => bubbleStart());
  g.onBubbleDelta(({ delta }) => bubbleDelta(delta));
  g.onBubbleDone(({ text }) => bubbleDone(text));
  g.onBubbleCancel(() => hideBubble());
  g.onDrawCommands(({ commands }) => runDraw(commands || []));
  g.onControlState?.(({ on, label, color }) => {
    const ctrlEl = $('control');
    ctrlEl.classList.toggle('on', Boolean(on));
    runLabel = on && label != null ? String(label) : on ? runLabel : '';
    if (!on) {
      pointerFlight.active = false;
      if (pipPointer) pipPointer.hidden = true;
      if (!activeReview) { setPhase({ phase: 'working' }); endAct(); }
    }
    else if (phase === 'working') setPhase({ phase });
    // The chip came or went, and the pill keeps clear of it.
    placeReview();
    if (color) ctrlEl.style.setProperty('--ctrl-color', color);
    else if (!on) {
      ctrlEl.style.removeProperty('--ctrl-color');
      clearAllCrewActors();
      scheduleDock();
    }
    if (on) {
      pulseControlGlow(mascot.cursor.x > 0 ? mascot.cursor.x : 0.5, mascot.cursor.y > 0 ? mascot.cursor.y : 0.5, color);
      syncCursorPresence();
    }
  });
  g.onAgentStep?.(handleAgentStep);
  g.onAgentsChanged?.((list) => { activeAgentList = Array.isArray(list) ? list : []; syncCursorPresence(); });
  g.onJobsSpawned?.(refreshActiveTasks);
  g.onJobUpdated?.(refreshActiveTasks);
  g.onJobDone?.(refreshActiveTasks);
  refreshActiveTasks();
}

function applyState(s) {
  const prev = state;
  state = (s && s.state) || 'idle';
  if (state === 'listening' && prev !== 'listening') Earcons?.play('listen');
  if (!bodyState) showFace();
  mascotEl.classList.toggle('speaking', state === 'speaking' && !M.forBody(bodyState).anim);
  syncCursorPresence();
}
function applyBody(body) {
  bodyState = body || null;
  showFace();
  syncCursorPresence();
}
function setMode(mode, target) {
  if (mode !== 'docked' && mascot.mode === 'docked') {
    mascot.x = Math.round(innerWidth / 2 - bw / 2); mascot.y = 6;
    if (mascot.dockedNotified) { mascot.dockedNotified = false; g?.notifyDocked?.(false); }
  }
  if (mode === 'point' && target) {
    const tx = Math.max(16, Math.min(innerWidth - bw - 16, target[0] - bw / 2));
    const ty = target[1] > 110 ? Math.max(16, target[1] - bh - 18) : Math.min(innerHeight - bh - 16, target[1] + 28);
    mascot.tx = tx;
    mascot.ty = ty;
    mascot.bornTarget = now();
  }
  if (mode !== mascot.mode) { mascot.mode = mode; if (mode !== 'hidden' && mode !== 'docked') mascot.bornTarget = now(); }
  wake();
}

const MAX_BUBBLE = 220;
let bubbleText = '', hideTimer = null, overflowed = false;
const cleanCards = (s) => Cards ? Cards.stripCards(s) : String(s || '');
function previewOf(t) {
  t = cleanCards(t).trim();
  if (t.length <= MAX_BUBBLE) return t;
  let cut = t.slice(0, MAX_BUBBLE);
  const stop = Math.max(cut.lastIndexOf('. '), cut.lastIndexOf('! '), cut.lastIndexOf('? '));
  if (stop > 80) cut = cut.slice(0, stop + 1);
  else { const sp = cut.lastIndexOf(' '); if (sp > 80) cut = cut.slice(0, sp); }
  return cut.trim() + ' …\n\n→ full reply is in the chat';
}
function bubbleStart() {
  clearTimeout(dockTimer); bubbleText = ''; overflowed = false;
  bubble.textContent = '…'; bubble.classList.add('show'); bubble.classList.remove('empty');
  clearTimeout(hideTimer); if (mascot.mode === 'docked') undock(false); else setMode('cursor');
}
function bubbleDelta(d) {
  if (bubble.textContent === '…') bubble.textContent = '';
  bubbleText += d;
  const shown = cleanCards(bubbleText);
  if (shown.length <= MAX_BUBBLE) bubble.textContent = shown;
  else if (!overflowed) { overflowed = true; bubble.textContent = previewOf(bubbleText); }
}
function bubbleDone(text) {
  const full = cleanCards(M.visibleText(text || bubbleText, true)).trim();
  if (!full) { hideBubble(); return; }
  const long = full.length > MAX_BUBBLE;
  bubble.textContent = previewOf(full);
  clearTimeout(hideTimer);
  hideTimer = setTimeout(hideBubble, long ? 5200 : Math.min(12000, 2600 + full.length * 40));
}
function hideBubble() {
  bubble.classList.remove('show');
  setTimeout(() => { bubble.classList.add('empty'); bubble.textContent = ''; syncCursorPresence(); }, 240);
}

const shapes = [];
let drawSeq = 0;

const PALETTES = {
  blue:   { stroke: '#3b82f6', fill: 'rgba(59, 130, 246, 0.20)', text: '#dbeafe', glow: 'rgba(59, 130, 246, 0.5)' },
  coral:  { stroke: '#ef4444', fill: 'rgba(239, 68, 68, 0.20)', text: '#fee2e2', glow: 'rgba(239, 68, 68, 0.5)' },
  red:    { stroke: '#ef4444', fill: 'rgba(239, 68, 68, 0.20)', text: '#fee2e2', glow: 'rgba(239, 68, 68, 0.5)' },
  peach:  { stroke: '#f97316', fill: 'rgba(249, 115, 22, 0.20)', text: '#ffedd5', glow: 'rgba(249, 115, 22, 0.5)' },
  purple: { stroke: '#a855f7', fill: 'rgba(168, 85, 247, 0.22)', text: '#f3e8ff', glow: 'rgba(168, 85, 247, 0.5)' },
  orange: { stroke: '#ea580c', fill: 'rgba(234, 88, 12, 0.20)', text: '#ffedd5', glow: 'rgba(234, 88, 12, 0.5)' },
  green:  { stroke: '#22c55e', fill: 'rgba(34, 197, 94, 0.20)', text: '#dcfce7', glow: 'rgba(34, 197, 94, 0.5)' },
  yellow: { stroke: '#eab308', fill: 'rgba(234, 179, 8, 0.24)', text: '#fef9c3', glow: 'rgba(234, 179, 8, 0.5)' },
  grey:   { stroke: '#94a3b8', fill: 'rgba(148, 163, 184, 0.20)', text: '#f1f5f9', glow: 'rgba(148, 163, 184, 0.35)' },
  dark:   { stroke: '#cbd5e1', fill: 'rgba(15, 23, 42, 0.70)', text: '#f8fafc', glow: 'rgba(203, 213, 225, 0.35)' }
};

function resolvePalette(colorKey, defaultKey = 'blue') {
  if (!colorKey) return PALETTES[defaultKey] || PALETTES.blue;
  const k = String(colorKey).toLowerCase();
  if (PALETTES[k]) return PALETTES[k];
  if (k.startsWith('#') || k.startsWith('rgb')) {
    return {
      stroke: k,
      fill: k.startsWith('#') ? k + '33' : k.replace(')', ', 0.22)').replace('rgb', 'rgba'),
      text: '#f8fafc',
      glow: k
    };
  }
  return PALETTES[defaultKey] || PALETTES.blue;
}

function handLinePts(x1, y1, x2, y2, segments = 14) {
  const pts = [];
  const dx = x2 - x1, dy = y2 - y1;
  const len = Math.hypot(dx, dy) || 1;
  const nx = -dy / len, ny = dx / len;
  const amp = Math.min(2.0, Math.max(0.5, len * 0.007));
  for (let i = 0; i <= segments; i++) {
    const t = i / segments;
    const wave = Math.sin(t * Math.PI) * amp * (0.8 + 0.35 * Math.sin(t * 8.5));
    pts.push([x1 + dx * t + nx * wave, y1 + dy * t + ny * wave]);
  }
  return pts;
}

function handRectPts(x, y, w, h, r = 12) {
  const x0 = Math.min(x, x + w), y0 = Math.min(y, y + h);
  const ww = Math.abs(w), hh = Math.abs(h);
  const rr = Math.max(4, Math.min(r, ww / 3, hh / 3));
  const pts = [];
  pts.push(...handLinePts(x0 + rr, y0, x0 + ww - rr, y0, 8));
  for (let i = 1; i <= 4; i++) {
    const a = -Math.PI / 2 + (Math.PI / 2) * (i / 4);
    pts.push([x0 + ww - rr + Math.cos(a) * rr, y0 + rr + Math.sin(a) * rr]);
  }
  pts.push(...handLinePts(x0 + ww, y0 + rr, x0 + ww, y0 + hh - rr, 8));
  for (let i = 1; i <= 4; i++) {
    const a = (Math.PI / 2) * (i / 4);
    pts.push([x0 + ww - rr + Math.cos(a) * rr, y0 + hh - rr + Math.sin(a) * rr]);
  }
  pts.push(...handLinePts(x0 + ww - rr, y0 + hh, x0 + rr, y0 + hh, 8));
  for (let i = 1; i <= 4; i++) {
    const a = Math.PI / 2 + (Math.PI / 2) * (i / 4);
    pts.push([x0 + rr + Math.cos(a) * rr, y0 + hh - rr + Math.sin(a) * rr]);
  }
  pts.push(...handLinePts(x0, y0 + hh - rr, x0, y0 + rr, 8));
  for (let i = 1; i <= 4; i++) {
    const a = Math.PI + (Math.PI / 2) * (i / 4);
    pts.push([x0 + rr + Math.cos(a) * rr, y0 + rr + Math.sin(a) * rr]);
  }
  pts.push(pts[0]);
  return { pts, x0, y0, ww, hh, rr };
}

function handCirclePts(cx, cy, rx, ry = rx) {
  const pts = [];
  const n = 36;
  for (let i = 0; i <= n; i++) {
    const a = (i / n) * Math.PI * 2;
    const wobble = 1 + (Math.sin(a * 3) * 0.022);
    pts.push([cx + Math.cos(a) * rx * wobble, cy + Math.sin(a) * ry * wobble]);
  }
  return pts;
}

function clipScreenArrows(cmds) {
  const copy = JSON.parse(JSON.stringify(cmds));
  const boxes = copy
    .filter((c) => c && (c.op === 'box' || c.op === 'rect') && c.at && c.size)
    .map((c) => {
      const [x, y] = P(c.at), [w, h] = parseSize(c.size);
      const x0 = Math.min(x, x + w) - 6, y0 = Math.min(y, y + h) - 6;
      const x1 = x0 + Math.abs(w) + 12, y1 = y0 + Math.abs(h) + 12;
      return { x0, y0, x1, y1, cx: (x0 + x1) * 0.5, cy: (y0 + y1) * 0.5 };
    });
  const exitBox = (pt, other, b) => {
    const dx = other[0] - pt[0], dy = other[1] - pt[1];
    if (Math.hypot(dx, dy) < 1) return pt;
    let tMin = Infinity;
    if (dx > 1e-4) tMin = Math.min(tMin, (b.x1 - pt[0]) / dx);
    else if (dx < -1e-4) tMin = Math.min(tMin, (b.x0 - pt[0]) / dx);
    if (dy > 1e-4) tMin = Math.min(tMin, (b.y1 - pt[1]) / dy);
    else if (dy < -1e-4) tMin = Math.min(tMin, (b.y0 - pt[1]) / dy);
    return (tMin > 0 && tMin <= 1) ? [pt[0] + dx * tMin, pt[1] + dy * tMin] : pt;
  };
  const inside = (p, b) => p[0] >= b.x0 && p[0] <= b.x1 && p[1] >= b.y0 && p[1] <= b.y1;
  for (const c of copy) {
    if (!c || (c.op !== 'arrow' && c.op !== 'line') || !c.from || !c.to) continue;
    let a = P(c.from), b = P(c.to);
    for (const bx of boxes) {
      const aIn = inside(a, bx), bIn = inside(b, bx);
      if (aIn && bIn) {
        b = [bx.cx, bx.y0];
        a = [bx.cx, Math.max(24, bx.y0 - 80)];
      } else if (aIn && !bIn) {
        a = exitBox(a, b, bx);
      } else if (bIn && !aIn) {
        b = exitBox(b, a, bx);
      }
    }
    c._pxFrom = a;
    c._pxTo = b;
  }
  return copy;
}

function runDraw(rawCmds) {
  if (!Array.isArray(rawCmds)) return;
  if (!rawCmds.length) {
    shapes.length = 0;
    wake();
    return;
  }
  if (rawCmds.some((c) => c && c.clear)) {
    shapes.length = 0;
  }
  const cmds = clipScreenArrows(rawCmds);
  clearTimeout(dockTimer);
  Earcons?.play('sketch');
  const t0 = now();
  const reducedMotion = motionPreference.matches;
  let delay = 0;
  let customHoldMs = 0;
  cmds.forEach((c, i) => {
    if (c && typeof c.holdMs === 'number' && c.holdMs > customHoldMs) customHoldMs = c.holdMs;
    const s = buildShape(c, drawSeq + i);
    if (!s) return;
    s.start = t0 + delay;
    s.drawDur = reducedMotion ? 0 : s.type === 'text' || s.type === 'ring' ? 320 : 500;
    if (!reducedMotion) delay += s.drawDur * 0.72 + 80;
    shapes.push(s);
  });
  drawSeq += cmds.length;
  syncCursorPresence();
  wake();
  const last = shapes[shapes.length - 1];
  if (!last) return;
  const holdDuration = customHoldMs > 0 ? customHoldMs : 8500;
  const holdUntil = last.start + last.drawDur + holdDuration;
  for (const s of shapes) { s.holdUntil = holdUntil; s.fadeDur = 750; }
  scheduleMascotTour(cmds, t0, holdDuration);
}

function scheduleMascotTour(cmds, t0, holdDuration = 8500) {
  let delay = 0;
  cmds.forEach((c) => {
    const focal = focalOf(c);
    const at = t0 + delay;
    delay += (c.op === 'text' || c.op === 'ring' ? 320 : 500) * 0.72 + 80;
    setTimeout(() => {
      if (focal) setMode('point', focal);
      if (compCfg.sounds !== false && Earcons) Earcons.play('sketch');
    }, Math.max(0, at - now()));
  });
  setTimeout(() => { syncCursorPresence(); }, delay + holdDuration);
}

function focalOf(c) {
  if (!c || typeof c !== 'object') return null;
  const op = String(c.op || '').toLowerCase();
  if (op === 'arrow' || op === 'line') return P(c.to);
  if (op === 'highlight') return c.to ? P(c.to) : c.at ? P(c.at) : null;
  if (op === 'box' || op === 'rect') {
    const [x, y] = P(c.at), [w, h] = parseSize(c.size);
    return [x + w / 2, y + h / 2];
  }
  if (op === 'circle' || op === 'node' || op === 'ring' || op === 'text') return P(c.at);
  return null;
}

function buildShape(c, idx) {
  if (!c || typeof c !== 'object') return null;
  const op = String(c.op || '').toLowerCase();
  const palette = resolvePalette(c.color, idx % 2 === 0 ? 'blue' : 'coral');

  if (op === 'arrow' || op === 'line') {
    if (!c.from || !c.to) return null;
    const a = c._pxFrom || P(c.from), b = c._pxTo || P(c.to);
    return {
      type: 'arrow', head: op === 'arrow', a, b, pts: handLinePts(a[0], a[1], b[0], b[1], 16), palette,
      label: c.label || c.text || '',
      lineWidth: op === 'arrow' ? 3.4 : 2.8
    };
  }

  if (op === 'box' || op === 'rect') {
    if (!c.at || !c.size) return null;
    const [x, y] = P(c.at), [w, h] = parseSize(c.size);
    const boxMeta = handRectPts(x, y, w, h, 14);
    const baseLbl = String(c.label || c.text || '').trim();
    const subLbl = String(c.sub || '').trim();
    const fullLbl = (subLbl && !baseLbl.toLowerCase().includes(subLbl.toLowerCase()))
      ? (baseLbl ? `${baseLbl} · ${subLbl}` : subLbl)
      : baseLbl;
    return {
      type: 'box',
      pts: boxMeta.pts,
      box: boxMeta,
      palette,
      label: fullLbl,
      fill: c.fill !== false,
      lineWidth: 3.2
    };
  }

  if (op === 'circle' || op === 'node') {
    if (!c.at) return null;
    const [cx, cy] = P(c.at);
    const rad = Math.abs(Number(c.r) || 0.04) * Math.min(innerWidth, innerHeight);
    const pts = handCirclePts(cx, cy, rad, rad);
    return {
      type: 'circle',
      pts, cx, cy, rad,
      palette: resolvePalette(c.color, 'purple'),
      label: c.label || c.text || '',
      fill: c.fill !== false,
      lineWidth: 3.2
    };
  }

  if (op === 'ring') {
    if (!c.at) return null;
    const [x, y] = P(c.at);
    const rad = Math.max(16, (typeof c.r === 'number' ? Math.abs(c.r) : 0.028) * Math.min(innerWidth, innerHeight));
    return {
      type: 'ring',
      x, y, r: rad,
      palette: resolvePalette(c.color, 'coral'),
      label: String(c.label || c.text || '').slice(0, 60)
    };
  }

  if (op === 'highlight') {
    let a, b, thickness = 22;
    if (c.from && c.to) { a = P(c.from); b = P(c.to); }
    else if (c.at && c.size) {
      const [x, y] = P(c.at), [w, h] = parseSize(c.size);
      a = [x, y + h / 2]; b = [x + w, y + h / 2];
      thickness = Math.max(16, Math.min(48, Math.abs(h)));
    } else {
      return null;
    }
    const pts = handLinePts(a[0], a[1], b[0], b[1], 16);
    return {
      type: 'highlight',
      pts, thickness,
      palette: resolvePalette(c.color, 'yellow')
    };
  }

  if (op === 'text') {
    const [x, y] = P(c.at || [0.5, 0.5]);
    return {
      type: 'text',
      x, y,
      text: String(c.text || '').slice(0, 80),
      size: Number(c.size) || 16,
      palette: resolvePalette(c.color, 'blue')
    };
  }

  return null;
}

function buildPathGeo(pts) {
  if (pts._geo) return pts._geo;
  const n = pts ? pts.length : 0;
  const cum = new Float64Array(Math.max(1, n));
  let totalLen = 0;
  for (let i = 1; i < n; i++) {
    totalLen += Math.hypot(pts[i][0] - pts[i - 1][0], pts[i][1] - pts[i - 1][1]);
    cum[i] = totalLen;
  }
  const geo = { cum, totalLen };
  pts._geo = geo;
  return geo;
}

const CASING = 'rgba(10, 11, 16, 0.88)';

function strokePath(pts, upto, width, color, alpha, casing = false) {
  ctx.globalAlpha = alpha;
  ctx.strokeStyle = color;
  ctx.lineWidth = width;
  ctx.lineCap = 'round';
  ctx.lineJoin = 'round';

  const count = pts.length;
  if (count < 2) return pts[0] || [0, 0];

  const { cum, totalLen } = buildPathGeo(pts);
  const clampP = Math.max(0, Math.min(1, upto));
  const targetDist = clampP * totalLen;

  let k = 0;
  if (totalLen > 1e-6) {
    while (k < count - 2 && cum[k + 1] < targetDist) k++;
  } else {
    k = Math.min(count - 2, Math.floor(clampP * (count - 1)));
  }

  const segStart = cum[k];
  const segLen = cum[k + 1] - segStart;
  const subT = segLen > 1e-6 ? Math.max(0, Math.min(1, (targetDist - segStart) / segLen)) : (clampP >= 1 ? 1 : 0);
  const tipX = pts[k][0] + (pts[k + 1][0] - pts[k][0]) * subT;
  const tipY = pts[k][1] + (pts[k + 1][1] - pts[k][1]) * subT;

  const active = [];
  for (let i = 0; i <= k; i++) active.push(pts[i]);
  if (Math.hypot(tipX - active[active.length - 1][0], tipY - active[active.length - 1][1]) > 0.25 || active.length < 2) {
    active.push([tipX, tipY]);
  }

  ctx.beginPath();
  ctx.moveTo(active[0][0], active[0][1]);
  if (active.length === 2) {
    ctx.lineTo(active[1][0], active[1][1]);
  } else {
    for (let i = 1; i < active.length - 1; i++) {
      const mx = (active[i][0] + active[i + 1][0]) * 0.5;
      const my = (active[i][1] + active[i + 1][1]) * 0.5;
      ctx.quadraticCurveTo(active[i][0], active[i][1], mx, my);
    }
    const lastPt = active[active.length - 1];
    ctx.lineTo(lastPt[0], lastPt[1]);
  }
  if (casing) {
    ctx.save();
    ctx.shadowBlur = 0;
    ctx.strokeStyle = CASING;
    ctx.lineWidth = width + 3;
    ctx.stroke();
    ctx.restore();
  }
  ctx.stroke();
  return [tipX, tipY];
}

let raf = 0, lastFrame = 0, canvasDirty = false;
function wake() { if (!raf) { lastFrame = 0; raf = requestAnimationFrame(draw); } }

function drawPillLabel(x, y, text, alpha, palette = PALETTES.blue, fontSize = 14, ring = null) {
  if (!text) return;
  ctx.save();
  ctx.font = `600 ${fontSize}px ${FONT_FAMILY}`;
  const padX = 11, padY = 5;
  const maxText = Math.max(40, Math.min(360, innerWidth - 24) - padX * 2);
  let label = String(text);
  if (ctx.measureText(label).width > maxText) {
    while (label.length > 1 && ctx.measureText(label + '…').width > maxText) label = label.slice(0, -1);
    label = label.trimEnd() + '…';
  }
  const w = ctx.measureText(label).width + padX * 2;
  const h = fontSize + padY * 2;
  let cx = x;
  if (ring) {
    // Sit beside the ring instead of on top of it; flip left near the right edge.
    cx = ring.x + ring.r + 14 + w / 2;
    if (cx + w / 2 > innerWidth - 12) cx = ring.x - ring.r - 14 - w / 2;
  }
  const rx = Math.max(12, Math.min(innerWidth - w - 12, Math.round(cx - w / 2)));
  const ry = Math.max(12, Math.min(innerHeight - h - 12, Math.round(y - h / 2)));

  ctx.globalAlpha = alpha * 0.95;
  ctx.fillStyle = 'rgba(15, 18, 26, 0.94)';
  ctx.shadowColor = 'rgba(0, 0, 0, 0.45)';
  ctx.shadowBlur = 10;
  ctx.shadowOffsetY = 3;
  roundRect(ctx, rx, ry, w, h, 8);
  ctx.fill();

  ctx.shadowBlur = 0;
  ctx.shadowOffsetY = 0;
  ctx.strokeStyle = palette.stroke || 'rgba(255,255,255,0.2)';
  ctx.lineWidth = 1.3;
  ctx.stroke();

  ctx.fillStyle = palette.text || '#ffffff';
  ctx.textAlign = 'center';
  ctx.textBaseline = 'middle';
  ctx.fillText(label, rx + w / 2, ry + h / 2 + 0.5);
  ctx.restore();
}

function drawStraightArrow(a, b, hasHead, drawP, alpha, palette, label = '', cachedPts = null) {
  const dx = b[0] - a[0], dy = b[1] - a[1];
  const ang = Math.atan2(dy, dx);
  const pts = cachedPts || handLinePts(a[0], a[1], b[0], b[1], 16);

  const tip = strokePath(pts, drawP, 3.4, palette.stroke, alpha, true);

  if (hasHead && drawP >= 0.8) {
    const finP = Math.max(0, Math.min(1, (drawP - 0.8) / 0.2));
    const L = 16 * finP, spread = 0.44;
    ctx.globalAlpha = alpha;
    ctx.strokeStyle = palette.stroke;
    ctx.lineWidth = 3.2;
    ctx.lineCap = 'round';
    ctx.lineJoin = 'round';
    ctx.beginPath();
    ctx.moveTo(b[0] - L * Math.cos(ang - spread), b[1] - L * Math.sin(ang - spread));
    ctx.lineTo(b[0], b[1]);
    ctx.lineTo(b[0] - L * Math.cos(ang + spread), b[1] - L * Math.sin(ang + spread));
    ctx.strokeStyle = CASING;
    ctx.lineWidth = 6.2;
    ctx.stroke();
    ctx.strokeStyle = palette.stroke;
    ctx.lineWidth = 3.2;
    ctx.stroke();
  }

  if (label && drawP >= 0.5) {
    const labelA = alpha * Math.min(1, (drawP - 0.5) / 0.3);
    const midX = (a[0] + b[0]) / 2;
    const midY = (a[1] + b[1]) / 2;
    drawPillLabel(midX, midY, label, labelA, palette, 13);
  }

  return tip;
}

function draw() {
  raf = 0;
  const t = now(), dt = lastFrame ? Math.min(64, t - lastFrame) : 16;
  lastFrame = t;
  if (shapes.length || ripple || act?.flight) {
    if (!canvasDirty) resize();
    ctx.clearRect(0, 0, innerWidth, innerHeight);
    canvasDirty = true;
  } else if (canvasDirty) {
    canvas.width = canvas.height = 1;
    canvasDirty = false;
    scheduleDock();
  }

  for (let i = shapes.length - 1; i >= 0; i--) {
    const s = shapes[i];
    if (t > s.holdUntil && (motionPreference.matches || 1 - (t - s.holdUntil) / s.fadeDur <= 0)) {
      shapes.splice(i, 1);
    }
  }

  let activeTip = null;

  for (let i = 0; i < shapes.length; i++) {
    const s = shapes[i];
    try {
      const reducedMotion = motionPreference.matches;
      const drawP = reducedMotion ? 1 : ease((t - s.start) / s.drawDur);
      let alpha = 1;
      if (t < s.start) continue;
      if (t > s.holdUntil) alpha = reducedMotion ? 0 : 1 - (t - s.holdUntil) / s.fadeDur;
      if (alpha <= 0) continue;
      const appear = reducedMotion ? 1 : Math.min(1, (t - s.start) / 140);
      const a = alpha * appear;

      if (s.type === 'highlight') {
        ctx.save();
        const tip = strokePath(s.pts, drawP, s.thickness, s.palette.fill || 'rgba(234, 179, 8, 0.35)', a * 0.95);
        if (!s.underPts) s.underPts = s.pts.map((p) => [p[0], p[1] + s.thickness / 2]);
        strokePath(s.underPts, drawP, 2.5, s.palette.stroke || '#eab308', a, true);
        if (drawP < 0.99) activeTip = tip;
        ctx.restore();
        continue;
      }

      if (s.type === 'ring') {
        const cycle = reducedMotion ? 0 : ((t - s.start) % 1400) / 1400;
        const ringColor = s.palette.stroke || '#4c8dff';
        ctx.save();
        if (!reducedMotion) {
          ctx.globalAlpha = a * (1 - cycle) * 0.65;
          ctx.strokeStyle = ringColor; ctx.lineWidth = 2.4;
          ctx.beginPath(); ctx.arc(s.x, s.y, s.r * (1 + 0.65 * cycle), 0, Math.PI * 2); ctx.stroke();
        }

        ctx.globalAlpha = a;
        ctx.beginPath(); ctx.arc(s.x, s.y, s.r * (0.7 + 0.3 * drawP), 0, Math.PI * 2);
        ctx.strokeStyle = CASING; ctx.lineWidth = 6.2; ctx.stroke();
        ctx.strokeStyle = ringColor; ctx.lineWidth = 3.2; ctx.stroke();
        ctx.restore();

        if (s.label) {
          drawPillLabel(s.x, s.y, s.label, a, s.palette, 14, { x: s.x, r: s.r });
        }
        if (drawP < 0.99) activeTip = [s.x + Math.cos(drawP * Math.PI * 2) * s.r, s.y + Math.sin(drawP * Math.PI * 2) * s.r];
        continue;
      }

      if (s.type === 'text') {
        const scale = 0.85 + 0.15 * drawP;
        ctx.save(); ctx.translate(s.x, s.y); ctx.scale(scale, scale); ctx.translate(-s.x, -s.y);
        drawPillLabel(s.x, s.y, s.text, a, s.palette, s.size || 16);
        ctx.restore();
        continue;
      }

      if (s.type === 'arrow') {
        const tip = drawStraightArrow(s.a, s.b, s.head, drawP, a, s.palette, s.label, s.pts);
        if (drawP < 0.99) activeTip = tip;
        continue;
      }

      if (s.type === 'box') {
        if (s.fill && s.pts.length > 2) {
          ctx.save();
          ctx.globalAlpha = a * 0.92;
          ctx.fillStyle = s.palette.fill;
          ctx.beginPath();
          ctx.moveTo(s.pts[0][0], s.pts[0][1]);
          for (let k = 1; k < s.pts.length; k++) ctx.lineTo(s.pts[k][0], s.pts[k][1]);
          ctx.closePath();
          ctx.fill();
          ctx.restore();
        }

        const tip = strokePath(s.pts, drawP, s.lineWidth || 3.2, s.palette.stroke, a, true);
        if (drawP < 0.99) activeTip = tip;

        if (s.label && drawP >= 0.6) {
          const la = a * Math.min(1, (drawP - 0.6) / 0.3);
          const cx = s.box.x0 + s.box.ww / 2;

          const cy = s.box.hh > 70
            ? (s.box.y0 > 34 ? s.box.y0 - 2 : Math.min(innerHeight - 24, s.box.y0 + s.box.hh + 14))
            : (s.box.y0 + s.box.hh / 2);
          drawPillLabel(cx, cy, s.label, la, s.palette, 14);
        }
        continue;
      }

      if (s.type === 'circle') {
        if (s.fill && s.pts.length > 2) {
          ctx.save();
          ctx.globalAlpha = a * 0.92;
          ctx.fillStyle = s.palette.fill;
          ctx.beginPath();
          ctx.moveTo(s.pts[0][0], s.pts[0][1]);
          for (let k = 1; k < s.pts.length; k++) ctx.lineTo(s.pts[k][0], s.pts[k][1]);
          ctx.closePath();
          ctx.fill();
          ctx.restore();
        }

        const tip = strokePath(s.pts, drawP, s.lineWidth || 3.2, s.palette.stroke, a, true);
        if (drawP < 0.99) activeTip = tip;

        if (s.label && drawP >= 0.6) {
          const la = a * Math.min(1, (drawP - 0.6) / 0.3);
          drawPillLabel(s.cx, s.cy, s.label, la, s.palette, 14);
        }
        continue;
      }
    } catch (_e) {}
  }

  if (activeTip) {
    updateScreenPenTip(activeTip[0], activeTip[1], true, dt);
  } else {
    updateScreenPenTip(0, 0, false, dt);
  }

  ctx.shadowBlur = 0; ctx.globalAlpha = 1;
  const moving = moveMascot(t, dt);
  const pointerMoving = updatePipPointer(t);
  const rippling = drawRipple(t);
  const crewMoving = moveCrew(t, dt);
  // Under reduced motion the shapes are a static frame, so they need no per-frame redraw.
  const shapesAnimating = shapes.length > 0 && !motionPreference.matches;
  if (moving || pointerMoving || rippling || crewMoving || shapesAnimating || (canvasDirty && !shapes.length)) {
    raf = requestAnimationFrame(draw);
    return;
  }
  // Nothing is moving: wake once when the next shape or crew card expires.
  let next = Infinity;
  for (const s of shapes) next = Math.min(next, s.start > t ? s.start : s.holdUntil);
  for (const actor of crewActors.values()) next = Math.min(next, actor.activeUntil);
  if (next < Infinity) wakeAt(next - t + 20);
}

let wakeTimer = 0;
function wakeAt(ms) {
  clearTimeout(wakeTimer);
  wakeTimer = setTimeout(wake, Math.max(0, ms));
}

function roundRect(c, x, y, w, h, r) { c.beginPath(); c.moveTo(x + r, y); c.arcTo(x + w, y, x + w, y + h, r); c.arcTo(x + w, y + h, x, y + h, r); c.arcTo(x, y + h, x, y, r); c.arcTo(x, y, x + w, y, r); c.closePath(); }

let bw = 46, bh = 46, flipped = false, hiddenNow = buddy.classList.contains('hidden'), lastTransform = '';
new ResizeObserver(() => { bw = buddy.offsetWidth; bh = buddy.offsetHeight; wake(); }).observe(buddy);
function setHidden(hide) {
  if (hide === hiddenNow) return;
  hiddenNow = hide;
  buddy.classList.toggle('hidden', hide);
  if (hide) unmountMascot(); else mountMascot();
}
function moveMascot(t, dt) {
  if (act) return moveAct(t);
  if (mascot.mode === 'hidden') {
    setHidden(true);
    return false;
  }
  if (mascot.mode === 'docked') {
    mascot.tx = Math.round(innerWidth / 2 - bw / 2);
    mascot.ty = -8;
  } else if (mascot.mode === 'cursor') {
    const flip = mascot.cursor.x > innerWidth * 0.65;
    if (flip !== flipped) { flipped = flip; buddy.classList.toggle('flip', flip); }
    mascot.tx = flip ? mascot.cursor.x - bw - 16 : mascot.cursor.x + 16;
    mascot.ty = mascot.cursor.y + 6;
  }
  const tau = mascot.mode === 'point' || mascot.mode === 'docked' ? 115 : 38;
  const k = motionPreference.matches ? 1 : 1 - Math.exp(-dt / tau);
  mascot.x += (mascot.tx - mascot.x) * k; mascot.y += (mascot.ty - mascot.y) * k;
  const settled = Math.abs(mascot.tx - mascot.x) < 0.4 && Math.abs(mascot.ty - mascot.y) < 0.4;
  if (settled) { mascot.x = mascot.tx; mascot.y = mascot.ty; }

  if (mascot.mode === 'docked' && settled) {
    setHidden(true);
    if (!mascot.dockedNotified) { mascot.dockedNotified = true; g?.notifyDocked?.(true); }
    return false;
  }
  setHidden(false);

  const reducedMotion = motionPreference.matches;
  const bobbing = !reducedMotion && mascot.mode === 'point';
  const bob = bobbing ? Math.sin(t / 520 + mascot.bob) * 2 : 0;
  const popping = !reducedMotion && mascot.mode !== 'docked' && t - mascot.bornTarget < 260;
  const pop = mascot.mode === 'docked' ? Math.max(0.55, (mascot.y + 16) / 60) : popping ? 1 + 0.08 * (1 - (t - mascot.bornTarget) / 260) : 1;
  const x = Math.max(10, Math.min(innerWidth - bw - 12, mascot.x));
  const y = mascot.mode === 'docked' ? mascot.y : Math.max(10, Math.min(innerHeight - bh - 12, mascot.y + bob));
  const tf = `translate3d(${x.toFixed(1)}px, ${y.toFixed(1)}px, 0) scale(${pop.toFixed(3)})`;
  if (tf !== lastTransform) { lastTransform = tf; buddy.style.transform = tf; }
  return !settled || bobbing || popping;
}

const crewRoot = $('agentCrew');
const crewActors = new Map();
const CREW_ZONES = [
  [0.24, 0.28], [0.74, 0.28], [0.26, 0.66], [0.74, 0.66],
  [0.50, 0.26], [0.50, 0.68], [0.34, 0.46], [0.66, 0.46]
];
const FALLBACK_MASCOT_SRC = '../../../assets/mascot/anim/thinking-extra.gif';

function resolveCoord(val, maxDim, fallbackFrac) {
  if (typeof val !== 'number' || Number.isNaN(val)) return Math.round(maxDim * fallbackFrac);
  if (val >= 0 && val <= 1) return Math.round(maxDim * val);
  return Math.max(24, Math.min(maxDim - 64, Math.round(val)));
}

function removeCrewActor(key) {
  const actor = crewActors.get(key);
  if (!actor) return;
  crewActors.delete(key);
  actor.el.classList.remove('visible');
  setTimeout(() => { try { actor.el.remove(); } catch {} }, 260);
  syncCursorPresence();
}

function clearAllCrewActors() {
  for (const key of [...crewActors.keys()]) removeCrewActor(key);
}

function ensureCrewActor(key, meta = {}, idx = 0) {
  let actor = crewActors.get(key);
  const [zx, zy] = CREW_ZONES[idx % CREW_ZONES.length];
  if (!actor) {
    const el = document.createElement('div');
    el.className = 'crew-actor visible';
    const wrap = document.createElement('div');
    wrap.className = 'crew-mascot-wrap';
    const img = document.createElement('img');
    img.className = 'crew-mascot';
    img.src = M?.forState?.('working')?.src || FALLBACK_MASCOT_SRC;
    img.alt = '';
    img.draggable = false;
    wrap.appendChild(img);

    const pill = document.createElement('div');
    pill.className = 'crew-pill';
    const top = document.createElement('div');
    top.className = 'crew-pill-top';
    const nameEl = document.createElement('span');
    nameEl.className = 'crew-name';
    const provEl = document.createElement('span');
    provEl.className = 'crew-provider';
    top.append(nameEl, provEl);

    const sayEl = document.createElement('div');
    sayEl.className = 'crew-say';
    pill.append(top, sayEl);
    el.append(wrap, pill);
    crewRoot?.appendChild(el);

    const startX = Math.round(innerWidth * 0.5 - 24);
    const startY = 38;
    actor = {
      key, el, img, nameEl, provEl, sayEl,
      view: window.PixelMascot ? window.PixelMascot.mount(img, { fitParent: true }) : (window.PipBlob ? window.PipBlob.mountMascot(img, {}) : null),
      x: startX, y: startY,
      tx: resolveCoord(meta.targetX ?? meta.x, innerWidth, zx),
      ty: resolveCoord(meta.targetY ?? meta.y, innerHeight, zy),
      waypointIdx: idx,
      lastStepAt: now(),
      activeUntil: now() + 9000,
      colorKey: '',
      hex: '#4c8dff',
      state: 'working',
      lastTf: ''
    };
    crewActors.set(key, actor);
  }
  const colorKey = meta.blobColor || meta.role || meta.color || actor.colorKey || 'blue';
  const stateStr = meta.state || actor.state || 'working';
  let mascotName = meta.mascotName || '';
  if (M?.styleJobMascot) {
    const palette = M.styleJobMascot(actor.img, colorKey, stateStr);
    if (actor.view) { if (actor.view.setColors) actor.view.setColors(palette?.hex || '#4c8dff'); actor.view.apply(window.PixelMascot ? window.PixelMascot.moodArt(stateStr) : palette); }
    actor.hex = meta.color || palette?.hex || '#4c8dff';
    actor.colorKey = palette?.key || colorKey;
    mascotName = mascotName || palette?.name || palette?.label || '';
  } else {
    actor.img.src = M?.forState?.('working')?.src || FALLBACK_MASCOT_SRC;
  }
  actor.state = stateStr;
  actor.el.style.setProperty('--agent-color', actor.hex);
  actor.el.classList.toggle('waiting', stateStr === 'waiting');
  const titleText = String(meta.name || 'Agent').slice(0, 28);
  actor.nameEl.textContent = mascotName && !titleText.toLowerCase().startsWith(mascotName.toLowerCase())
    ? `${mascotName} · ${titleText}`.slice(0, 36)
    : titleText;
  const provName = String(meta.providerName || '').trim();
  actor.provEl.textContent = provName;
  actor.provEl.style.display = provName ? '' : 'none';
  actor.sayEl.textContent = String(meta.say || 'Using your computer…').slice(0, 72);

  if (typeof meta.targetX === 'number' || typeof meta.x === 'number') {
    actor.tx = resolveCoord(meta.targetX ?? meta.x, innerWidth, zx);
  }
  if (typeof meta.targetY === 'number' || typeof meta.y === 'number') {
    actor.ty = resolveCoord(meta.targetY ?? meta.y, innerHeight, zy);
  }
  actor.lastStepAt = now();
  actor.activeUntil = now() + 9000;
  return actor;
}

function handleAgentStep(ev) {
  if (!ev) return;
  const key = String(ev.agentId || ev.taskId || ev.name || 'agent');
  if (ev.done || ev.usingComputer === false) {
    removeCrewActor(key);
    if (ev.taskId) removeCrewActor(String(ev.taskId));
    return;
  }
  if (!ev.usingComputer) return;

  const actor = crewActors.get(key) || [...crewActors.values()].find((a) => a.key === String(ev.taskId)) || ensureCrewActor(key, ev, crewActors.size);
  if (actor) {
    ensureCrewActor(actor.key, ev, actor.waypointIdx);
    if (typeof ev.x !== 'number' && typeof ev.targetX !== 'number') {
      actor.waypointIdx = (actor.waypointIdx + 1) % CREW_ZONES.length;
      const [wx, wy] = CREW_ZONES[actor.waypointIdx];
      actor.tx = resolveCoord(wx, innerWidth, 0.5);
      actor.ty = resolveCoord(wy, innerHeight, 0.4);
    }
    const t0 = now();
    pulseControlGlow(actor.tx, actor.ty, actor.hex);
    shapes.push({
      type: 'ring',
      x: actor.tx + 22,
      y: actor.ty + 22,
      r: 22,
      color: actor.hex,
      label: '',
      start: t0,
      drawDur: 260,
      holdUntil: t0 + 1600,
      fadeDur: 450,
      seed: ++drawSeq
    });
    wake();
  }
}

function moveCrew(t, dt) {
  if (!crewActors.size) return false;
  let anyActive = false;
  const reducedMotion = motionPreference.matches;
  for (const [key, actor] of [...crewActors.entries()]) {
    if (t > actor.activeUntil) {
      removeCrewActor(key);
      continue;
    }
    const k = reducedMotion ? 1 : 1 - Math.exp(-dt / 85);
    actor.x += (actor.tx - actor.x) * k;
    actor.y += (actor.ty - actor.y) * k;
    const settled = Math.abs(actor.tx - actor.x) < 0.6 && Math.abs(actor.ty - actor.y) < 0.6;
    if (settled) { actor.x = actor.tx; actor.y = actor.ty; }
    const bobbing = !reducedMotion && actor.state === 'working';
    const bob = bobbing ? Math.sin(t / 460 + actor.waypointIdx) * 2.5 : 0;
    const flip = actor.x > innerWidth * 0.62;
    actor.el.classList.toggle('flip', flip);
    const actorW = actor.el.offsetWidth || 306;
    const x = Math.max(14, Math.min(innerWidth - actorW - 14, actor.x));
    const y = Math.max(48, Math.min(innerHeight - 96, actor.y + bob));
    const tf = `translate3d(${x.toFixed(1)}px, ${y.toFixed(1)}px, 0)`;
    if (tf !== actor.lastTf) { actor.lastTf = tf; actor.el.style.transform = tf; }
    if (!settled || bobbing) anyActive = true;
  }
  return anyActive;
}

syncCursorPresence();

window.__demo = {
  draw: runDraw, setMode, dock: () => setMode('docked'), undock: () => undock(false),
  setMascot: (src) => { mascotEl.src = src; },
  bubble: (txt) => { bubble.textContent = txt; bubble.classList.add('show'); bubble.classList.remove('empty'); },
  still: (cmds) => { runDraw(cmds); const t0 = now() - 6000; for (const s of shapes) { s.start = t0; s.holdUntil = now() + 9e6; } draw(); }
};
