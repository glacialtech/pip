'use strict';

(() => {
  const STEPS = [
    { sel: null, expr: 'happy',
      title: 'Meet pip',
      body: 'Your desktop companion lives in this island at the top of your screen. Here is a quick walkthrough of the main controls.' },
    { sel: '#input', expr: 'curious',
      title: 'Ask or run a task',
      body: 'Type a question or task here. Turn on computer access in Settings when you want pip to inspect the screen or control an app.' },
    { sel: '#micBtn', reveal: '#micBtn', expr: 'happy',
      title: 'Speak instead of typing',
      body: 'Click the microphone button to dictate a message. You can change its shortcut in Settings.' },
    { sel: '#modeBadge', reveal: '#modeBadge', expr: 'curious',
      title: 'Choose a model',
      body: 'Run a model on your PC with Ollama, or connect a provider such as Claude, OpenAI, Gemini, or Groq. Change providers in Settings.' },
    { sel: '#openSettings', reveal: '#openSettings', expr: 'proud',
      title: 'Set computer access',
      body: 'Enable screen and computer access in Settings when you want pip to inspect the screen or control apps. You can turn it off there.' },
    { sel: '#island', expr: 'love', kind: 'finish',
      title: 'Ready in the notch',
      body: 'Reopen pip anytime with your hotkey or by hovering the notch at the top of your screen.' }
  ];
  const REVEAL_AT = { '#micBtn': 2, '#modeBadge': 3, '#openSettings': 4 };
  const CONF = ['#4c8dff', '#38bdf8', '#4cc38a', '#f0b44c', '#eef0f5'];
  const reduced = () => matchMedia('(prefers-reduced-motion: reduce)').matches;

  let g, i = 0, island, scrim, spot, ring, pip, pipImg, mascot, bubble, tail, lit = null, started = false;
  let typeTimer = 0, typing = false, fullText = '', tapAt = 0, moveTimer = 0, layoutTimer = 0;
  let lastBubble = null, lastPip = null, previousFocus = null;

  const q = (s) => document.querySelector(s);
  const vis = (el) => { const r = el && el.getBoundingClientRect(); return r && r.width > 1 && r.height > 1; };
  const clamp = (v, lo, hi) => (v < lo ? lo : v > hi ? hi : v);

  async function maybeStart(settings, gateway) {
    if (window.__pipTourRan) return;
    g = gateway || window.pip || null;
    try { if (!settings && g && g.getSettings) settings = await g.getSettings(); } catch {  }
    if (settings && settings.onboardingDone) return;
    start(settings || {});
  }

  function start(settings) {
    if (started) return;
    started = true; window.__pipTourRan = true; window.__pipTourActive = true;
    previousFocus = document.activeElement;
    g = g || window.pip || null;

    // Cover the whole monitor so the dim reaches every corner of the screen.
    try { g && g.tourFullscreen && g.tourFullscreen(true); } catch {  }

    island = q('#island');
    if (window.islandSetPinned) window.islandSetPinned(true);
    if (island) { island.classList.add('pip-tour-focus'); island.setAttribute('data-m3', 'dark'); }

    Object.keys(REVEAL_AT).forEach((sel) => {
      const el = q(sel); if (el) el.classList.add('pip-tour-anim', 'pip-tour-hide');
    });

    scrim = document.createElement('div'); scrim.id = 'pip-tour-scrim'; scrim.setAttribute('data-m3', 'dark');
    spot = document.createElement('div'); spot.className = 'pt-spot';
    ring = document.createElement('div'); ring.className = 'pt-ring';
    scrim.append(spot, ring);

    bubble = document.createElement('div'); bubble.id = 'pip-tour-bubble'; bubble.setAttribute('data-m3', 'dark');
    bubble.setAttribute('role', 'dialog'); bubble.setAttribute('aria-modal', 'true'); bubble.setAttribute('aria-label', 'Pip welcome tour');
    bubble.innerHTML =
      '<span class="pt-tail" aria-hidden="true"></span>' +
      '<div class="pt-progress"><span></span></div>' +
      '<button class="pt-skip" type="button">Skip</button>' +
      '<div class="pt-content"><div class="pt-step"></div><h3></h3><p></p></div>' +
      '<div class="pt-foot"><div class="pt-dots"></div>' +
      '<button class="m3-btn text" data-act="back" type="button">Back</button>' +
      '<button class="m3-btn" data-act="next" type="button">Next</button></div>';
    pip = document.createElement('div'); pip.id = 'pip-tour-pip'; pip.setAttribute('data-m3', 'dark');
    pip.setAttribute('role', 'button'); pip.setAttribute('tabindex', '0'); pip.setAttribute('aria-label', 'Make Pip react');
    pipImg = document.createElement('img'); pipImg.className = 'pt-pip-img'; pipImg.alt = '';
    pip.appendChild(pipImg);
    document.body.append(scrim, pip, bubble);
    tail = bubble.querySelector('.pt-tail');

    const dots = bubble.querySelector('.pt-dots');
    STEPS.forEach(() => { const d = document.createElement('span'); d.className = 'pt-dot'; dots.appendChild(d); });

    if (window.PixelMascot) {
      mascot = window.PixelMascot.mount(pipImg, { px: 76 });
    } else if (window.PipBlob) {
      mascot = window.PipBlob.mountMascot(pip, { size: 76 });
    }

    bubble.querySelector('.pt-skip').onclick = () => finish();
    bubble.querySelector('[data-act="back"]').onclick = () => go(i - 1);
    bubble.querySelector('[data-act="next"]').onclick = advance;
    pip.addEventListener('click', tapPip);
    pip.addEventListener('keydown', (e) => {
      if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); tapPip(); }
    });
    document.addEventListener('keydown', trapFocus, true);
    document.addEventListener('keydown', onKey, true);
    window.addEventListener('resize', relayout);

    // Spotlight opens wide over the whole screen, then irises in on the island.
    const vw = window.innerWidth, vh = window.innerHeight;
    placeSpot({ left: -40, top: -40, width: vw + 80, height: vh + 80 }, 0, true);
    requestAnimationFrame(() => { scrim.classList.add('in'); pip.classList.add('in'); bubble.classList.add('in'); });
    bubble.querySelector('.pt-skip').focus();
    i = 0;
    setTimeout(() => go(0), reduced() ? 0 : 420);
  }

  function advance() {
    if (typing) { finishTyping(); return; }
    (i >= STEPS.length - 1 ? finish() : go(i + 1));
  }

  function onKey(e) {
    if (!scrim) return;
    if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); finish(); }
    else if (e.key === 'Enter' && (e.target === pip || e.target instanceof HTMLButtonElement)) return;
    else if (e.key === 'ArrowRight' || e.key === 'Enter') { e.preventDefault(); e.stopPropagation(); advance(); }
    else if (e.key === 'ArrowLeft') { e.preventDefault(); e.stopPropagation(); go(i - 1); }
  }

  function trapFocus(e) {
    if (e.key !== 'Tab' || !bubble) return;
    const controls = [...bubble.querySelectorAll('button:not([disabled])')]
      .filter((el) => el.getClientRects().length && getComputedStyle(el).visibility !== 'hidden');
    if (!controls.length) { e.preventDefault(); return; }
    const first = controls[0], last = controls[controls.length - 1];
    if (e.shiftKey && (document.activeElement === first || !bubble.contains(document.activeElement))) {
      e.preventDefault(); last.focus();
    } else if (!e.shiftKey && (document.activeElement === last || !bubble.contains(document.activeElement))) {
      e.preventDefault(); first.focus();
    }
  }

  function tapPip() {
    if (!pip) return;
    tapAt = Date.now();
    pip.classList.remove('wiggle'); void pip.offsetWidth; pip.classList.add('wiggle');
    if (mascot) {
      mascot.setExpression('love'); burst(6);
      const at = tapAt;
      setTimeout(() => { if (mascot && at === tapAt) mascot.setExpression(STEPS[i] ? STEPS[i].expr : 'happy'); }, 850);
    }
  }

  function typeBody(text) {
    clearTimeout(typeTimer); typing = true; fullText = text;
    if (reduced()) { finishTyping(); return; }
    // Reserve the final height first so layout() measures the full card, not an empty one.
    const p = bubble.querySelector('p');
    p.style.minHeight = ''; p.textContent = text; p.style.minHeight = p.offsetHeight + 'px';
    p.textContent = '';
    bubble.classList.add('typing');
    if (pip) pip.classList.add('talking');
    let n = 0;
    const tick = () => {
      if (!scrim) return;
      p.textContent = text.slice(0, ++n);
      if (n < text.length) { const c = text[n - 1]; typeTimer = setTimeout(tick, c === ' ' ? 14 : /[.,!?, ]/.test(c) ? 150 : 20); }
      else finishTyping();
    };
    typeTimer = setTimeout(tick, 420);
  }
  function finishTyping() {
    clearTimeout(typeTimer); typing = false;
    if (bubble) { const p = bubble.querySelector('p'); p.textContent = fullText; p.style.minHeight = ''; bubble.classList.remove('typing'); }
    if (pip) pip.classList.remove('talking');
    if (mascot && STEPS[i]) mascot.setExpression(STEPS[i].expr);
  }

  function go(n) {
    const prev = i;
    i = clamp(n, 0, STEPS.length - 1);
    const step = STEPS[i];

    Object.entries(REVEAL_AT).forEach(([sel, at]) => {
      const el = q(sel); if (el) el.classList.toggle('pip-tour-hide', i < at);
    });

    bubble.querySelector('.pt-step').textContent = `Step ${i + 1} of ${STEPS.length}`;
    bubble.querySelector('h3').textContent = step.title;
    bubble.querySelector('.pt-progress span').style.width = `${((i + 1) / STEPS.length) * 100}%`;
    const backBtn = bubble.querySelector('[data-act="back"]');
    if (i === 0 && document.activeElement === backBtn) bubble.querySelector('[data-act="next"]').focus();
    backBtn.style.visibility = i === 0 ? 'hidden' : 'visible';
    bubble.querySelector('[data-act="next"]').textContent = i >= STEPS.length - 1 ? 'Finish' : 'Next';
    bubble.querySelectorAll('.pt-dot').forEach((d, k) => { d.classList.toggle('on', k === i); d.classList.toggle('seen', k < i); });

    // Re-run the staggered content entrance, sliding in from the direction of travel.
    const content = bubble.querySelector('.pt-content');
    content.style.setProperty('--from', i >= prev ? '14px' : '-14px');
    content.classList.remove('swap'); void content.offsetWidth; content.classList.add('swap');

    if (lit) { lit.classList.remove('pip-tour-lit'); lit = null; }
    const target = step.sel ? q(step.sel) : null;
    if (target && (step.sel === '#island' || vis(target))) { target.classList.add('pip-tour-lit'); lit = target; }

    if (mascot) mascot.setExpression(step.expr);
    typeBody(step.body);
    if (step.kind === 'finish' && !reduced()) setTimeout(() => { burst(26); pip.classList.add('cheer'); }, 520);

    // Revealed controls animate in, so measure again once they've settled.
    clearTimeout(layoutTimer);
    requestAnimationFrame(() => layout(target, true));
    layoutTimer = setTimeout(() => layout(target, false), 260);
  }

  function burst(count) {
    if (!pip || reduced()) return;
    const r = pip.getBoundingClientRect();
    const cx = r.left + r.width / 2, cy = r.top + r.height / 2;
    for (let k = 0; k < count; k++) {
      const c = document.createElement('span'); c.className = 'pt-conf';
      const ang = Math.random() * Math.PI * 2, dist = 40 + Math.random() * 120;
      c.style.left = cx + 'px'; c.style.top = cy + 'px';
      c.style.background = CONF[k % CONF.length];
      c.style.setProperty('--dx', `${Math.cos(ang) * dist}px`);
      c.style.setProperty('--dy', `${Math.sin(ang) * dist - 40}px`);
      c.style.setProperty('--rot', `${(Math.random() * 540 - 270)}deg`);
      c.style.animationDelay = `${Math.random() * 60}ms`;
      document.body.appendChild(c);
      setTimeout(() => c.remove(), 1100);
    }
  }

  // Rounded cutout that glides between targets; its giant box-shadow is the screen dim.
  function placeSpot(r, radius, instant) {
    if (!spot) return;
    if (instant) spot.classList.add('no-anim');
    spot.style.left = r.left + 'px'; spot.style.top = r.top + 'px';
    spot.style.width = r.width + 'px'; spot.style.height = r.height + 'px';
    spot.style.borderRadius = radius;
    ring.style.left = r.left + 'px'; ring.style.top = r.top + 'px';
    ring.style.width = r.width + 'px'; ring.style.height = r.height + 'px';
    ring.style.borderRadius = radius;
    if (instant) { void spot.offsetWidth; spot.classList.remove('no-anim'); }
  }

  function padRadius(el, pad) {
    const cs = el ? getComputedStyle(el) : null;
    const corner = (v) => `${(parseFloat(v) || 0) + pad}px`;
    if (!cs) return `${pad + 10}px`;
    return [cs.borderTopLeftRadius, cs.borderTopRightRadius, cs.borderBottomRightRadius, cs.borderBottomLeftRadius].map(corner).join(' ');
  }

  // Glide an element to (x, y); it leans into the direction of travel, then lands with a squash.
  function glide(el, x, y, last) {
    const dx = last ? x - last.x : 0, dy = last ? y - last.y : 0;
    const dist = Math.hypot(dx, dy);
    el.style.left = x + 'px'; el.style.top = y + 'px';
    if (dist > 8 && !reduced()) {
      el.style.setProperty('--tilt', `${clamp(dx / 28, -7, 7)}deg`);
      el.style.setProperty('--lift', `${clamp(-dist / 18, -14, -4)}px`);
      el.classList.remove('landing'); el.classList.add('moving');
      clearTimeout(el._moveTimer);
      el._moveTimer = setTimeout(() => { el.classList.remove('moving'); el.classList.add('landing'); }, 460);
    }
    return { x, y };
  }

  function layout(target, stepChanged) {
    if (!scrim) return;
    const vw = window.innerWidth, vh = window.innerHeight;
    const step = STEPS[i];
    const isl = island && island.getBoundingClientRect();
    const usable = target && vis(target) ? target : island;
    const t = usable ? usable.getBoundingClientRect() : { left: vw / 2 - 200, top: 0, width: 400, height: 200, right: vw / 2 + 200, bottom: 200 };

    // Spotlight: snug around small controls, roomier around the whole island.
    const whole = !target || target === island;
    const pad = whole ? 10 : 9;
    placeSpot({ left: t.left - pad, top: t.top - pad, width: t.width + pad * 2, height: t.height + pad * 2 }, padRadius(usable, pad), false);

    // Card: right under what's spotlighted (above it if there's no room), pointing at it.
    const bw = bubble.offsetWidth || 384, bh = bubble.offsetHeight || 190;
    const gap = 22;
    const cx = t.left + t.width / 2;
    let by = (whole && isl ? isl.bottom : t.bottom) + pad + gap;
    let below = true;
    if (by + bh > vh - 14) { by = t.top - pad - gap - bh; below = false; }
    let bx = cx - bw / 2;
    // Leave room above the card for pip to perch without covering its content.
    bx = clamp(bx, 14, vw - bw - 14); by = clamp(by, 60, vh - bh - 14);
    lastBubble = glide(bubble, bx, by, lastBubble);
    bubble.classList.toggle('above', !below);
    tail.style.left = clamp(cx - bx, 26, bw - 26) + 'px';

    // Pip perches on the card's top edge, clear of Skip and the footer buttons, leaning toward the target.
    const pw = 76, ph = 76;
    const towardRight = cx > bx + bw / 2;
    let px = towardRight ? bx + bw - pw - 80 : bx + 14;
    let py = by - ph * 0.7;
    if (whole) { px = bx + 10; py = by - ph * 0.68; }
    px = clamp(px, 6, vw - pw - 6); py = clamp(py, 6, vh - ph - 6);
    pip.style.setProperty('--lean', whole ? '0deg' : `${towardRight ? 8 : -8}deg`);
    lastPip = glide(pip, px, py, lastPip);
    if (stepChanged && step.kind !== 'finish') { pip.classList.remove('hop'); void pip.offsetWidth; pip.classList.add('hop'); }
  }

  function relayout() { layout(lit, false); }

  function cleanup() {
    clearTimeout(typeTimer); clearTimeout(moveTimer); clearTimeout(layoutTimer); typing = false;
    Object.keys(REVEAL_AT).forEach((sel) => {
      const el = q(sel); if (el) el.classList.remove('pip-tour-anim', 'pip-tour-hide');
    });
    if (lit) { lit.classList.remove('pip-tour-lit'); lit = null; }
    if (island) { island.classList.remove('pip-tour-focus'); island.removeAttribute('data-m3'); }
    document.removeEventListener('keydown', onKey, true);
    document.removeEventListener('keydown', trapFocus, true);
    window.removeEventListener('resize', relayout);
    window.__pipTourActive = false;
    if (previousFocus && previousFocus.isConnected) previousFocus.focus();
    previousFocus = null;
  }

  function finish() {
    if (!scrim) return;
    cleanup();
    if (window.islandSetPinned) window.islandSetPinned(false);
    try { g && g.setSettings && g.setSettings({ onboardingDone: true }); } catch {  }
    try { g && g.finishOnboarding && g.finishOnboarding(); } catch {  }
    // Iris back out to the whole screen while everything fades.
    const vw = window.innerWidth, vh = window.innerHeight;
    placeSpot({ left: -40, top: -40, width: vw + 80, height: vh + 80 }, '0px', false);
    const nodes = [scrim, pip, bubble]; scrim = null;
    nodes.forEach((n) => n && n.classList.remove('in'));
    lastBubble = null; lastPip = null;
    setTimeout(() => {
      try { mascot && mascot.destroy(); } catch {}
      nodes.forEach((n) => n && n.remove());
      try { g && g.tourFullscreen && g.tourFullscreen(false); } catch {  }
    }, reduced() ? 0 : 420);
  }

  if (window.pip && window.pip.onOnboarding) {
    window.pip.onOnboarding(() => { g = window.pip; if (!window.__pipTourRan) start(); });
  }

  window.PipTour = {
    maybeStart,
    start: (s) => { window.__pipTourRan = false; started = false; start(s || {}); },
    active: () => Boolean(scrim)
  };
})();
