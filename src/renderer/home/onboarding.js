'use strict';
// First-run walkthrough (Material 3 Expressive). Main opens the REAL island; this
// reveals its own controls one at a time as Pip names them, and on the "talk"
// step it invites you to hold Ctrl + Alt and speak (live key feedback). Pip glides
// to each real control and rings it. Runs once, gated by settings.onboardingDone.
(() => {
  const STEPS = [
    { sel: null, expr: 'happy',
      title: "Hi, I'm Pip",
      body: "I live on your PC. This is your island — where we talk. Let me show you what's here." },
    { sel: '#input', expr: 'attentive',
      title: 'Ask me anything',
      body: "Type whatever you need right here. I answer, and I can actually do things on your computer — not just chat." },
    { sel: '#micBtn', reveal: '#micBtn', kind: 'talk', expr: 'excited',
      title: 'Just talk to me',
      body: "Hold these two keys together and speak — I listen, then reply out loud. Give it a try." },
    { sel: '#modeBadge', reveal: '#modeBadge', expr: 'curious',
      title: 'Your brain, your call',
      body: "Run a model free on your own PC, or sign in to Pip Cloud and skip the setup. Switch whenever you like." },
    { sel: '#openSettings', reveal: '#openSettings', expr: 'proud',
      title: 'Let me help for real',
      body: "In Settings, let me see your screen and use your computer — files, apps, clicks and all. You stay in control." },
    { sel: '#island', expr: 'laughing',
      title: "That's me",
      body: "I'll fold back into the notch at the top of your screen. Press your hotkey or click me anytime. Let's go." }
  ];
  const REVEAL_AT = { '#micBtn': 2, '#modeBadge': 3, '#openSettings': 4 };

  let g, i = 0, island, scrim, pip, bubble, keys, blob, accent, lit = null, started = false;

  const q = (s) => document.querySelector(s);
  const vis = (el) => { const r = el && el.getBoundingClientRect(); return r && r.width > 1 && r.height > 1; };
  const clamp = (v, lo, hi) => (v < lo ? lo : v > hi ? hi : v);

  async function maybeStart(settings, gateway) {
    if (window.__pipTourRan) return;
    g = gateway || window.pip || null;
    try { if (!settings && g && g.getSettings) settings = await g.getSettings(); } catch { /* fall through */ }
    if (settings && settings.onboardingDone) return;
    start(settings || {});
  }

  function start(settings) {
    if (started) return;
    started = true; window.__pipTourRan = true; window.__pipTourActive = true;
    g = g || window.pip || null;

    island = q('#island');
    if (window.islandSetPinned) window.islandSetPinned(true);
    if (island) { island.classList.add('pip-tour-focus'); island.setAttribute('data-m3', 'dark'); }

    Object.keys(REVEAL_AT).forEach((sel) => {
      const el = q(sel); if (el) el.classList.add('pip-tour-anim', 'pip-tour-hide');
    });

    scrim = document.createElement('div'); scrim.id = 'pip-tour-scrim'; scrim.setAttribute('data-m3', 'dark');
    bubble = document.createElement('div'); bubble.id = 'pip-tour-bubble'; bubble.setAttribute('data-m3', 'dark');
    bubble.innerHTML =
      '<button class="pt-skip" type="button">Skip tour</button>' +
      '<div class="pt-step"></div><h3></h3><p></p>' +
      '<div class="pt-keys">' +
        '<span class="m3-key" data-k="ctrl">Ctrl</span>' +
        '<span class="pt-plus">+</span>' +
        '<span class="m3-key" data-k="alt">Alt</span>' +
        '<span class="pt-hint">Hold both to talk</span>' +
      '</div>' +
      '<div class="pt-foot"><div class="pt-dots"></div>' +
      '<button class="m3-btn text" data-act="back" type="button">Back</button>' +
      '<button class="m3-btn" data-act="next" type="button">Next</button></div>';
    pip = document.createElement('div'); pip.id = 'pip-tour-pip'; pip.setAttribute('data-m3', 'dark');
    document.body.append(scrim, pip, bubble);
    keys = bubble.querySelector('.pt-keys');

    accent = getComputedStyle(scrim).getPropertyValue('--m3-primary').trim() || '#adc6ff';
    const dots = bubble.querySelector('.pt-dots');
    STEPS.forEach(() => { const d = document.createElement('span'); d.className = 'pt-dot'; dots.appendChild(d); });

    if (window.PipBlob) {
      blob = window.PipBlob.createBlob(pip, { size: 76, ink: accent, paper: '#fcf8ff', autoShapes: true, expression: 'happy', shapeHoldMs: 2600 });
    }

    bubble.querySelector('.pt-skip').onclick = () => finish();
    bubble.querySelector('[data-act="back"]').onclick = () => go(i - 1);
    bubble.querySelector('[data-act="next"]').onclick = () => (i >= STEPS.length - 1 ? finish() : go(i + 1));
    document.addEventListener('keydown', onKey, true);
    document.addEventListener('keydown', onMod, true);
    document.addEventListener('keyup', onMod, true);
    window.addEventListener('blur', releaseKeys);
    window.addEventListener('resize', relayout);

    requestAnimationFrame(() => { scrim.classList.add('in'); pip.classList.add('in'); bubble.classList.add('in'); });
    i = 0;
    setTimeout(() => go(0), 520);
  }

  function onKey(e) {
    if (!scrim) return;
    if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); finish(); }
    else if (e.key === 'ArrowRight' || e.key === 'Enter') { e.preventDefault(); e.stopPropagation(); (i >= STEPS.length - 1 ? finish() : go(i + 1)); }
    else if (e.key === 'ArrowLeft') { e.preventDefault(); e.stopPropagation(); go(i - 1); }
  }

  // Live push-to-talk feedback on the "talk" step.
  function onMod(e) {
    if (!scrim || !STEPS[i] || STEPS[i].kind !== 'talk') return;
    const holding = e.ctrlKey && e.altKey;
    setListening(holding);
  }
  function releaseKeys() { setListening(false); }
  function setListening(on) {
    if (!keys) return;
    keys.classList.toggle('live', on);
    keys.querySelectorAll('.m3-key').forEach((k) => k.classList.toggle('down', on));
    keys.querySelector('.pt-hint').textContent = on ? "I'm listening…" : 'Hold both to talk';
    if (pip) pip.classList.toggle('listening', on);
    if (blob) blob.setExpression(on ? 'surprised' : STEPS[i].expr);
  }

  function go(n) {
    i = clamp(n, 0, STEPS.length - 1);
    const step = STEPS[i];
    setListening(false);

    Object.entries(REVEAL_AT).forEach(([sel, at]) => {
      const el = q(sel); if (el) el.classList.toggle('pip-tour-hide', i < at);
    });

    bubble.querySelector('.pt-step').textContent = `Step ${i + 1} of ${STEPS.length}`;
    bubble.querySelector('h3').textContent = step.title;
    bubble.querySelector('p').textContent = step.body;
    keys.classList.toggle('show', step.kind === 'talk');
    bubble.querySelector('[data-act="back"]').style.visibility = i === 0 ? 'hidden' : 'visible';
    bubble.querySelector('[data-act="next"]').textContent = i >= STEPS.length - 1 ? 'Start using Pip' : 'Next';
    bubble.querySelectorAll('.pt-dot').forEach((d, k) => d.classList.toggle('on', k === i));

    if (lit) { lit.classList.remove('pip-tour-lit'); lit = null; }
    let target = step.sel ? q(step.sel) : null;
    if (target && (step.sel === '#island' || vis(target))) { target.classList.add('pip-tour-lit'); lit = target; }

    if (blob) blob.setExpression(step.expr);
    pip.classList.remove('hop'); void pip.offsetWidth; pip.classList.add('hop');
    requestAnimationFrame(() => layout(target));
    setTimeout(() => layout(target), 200);
  }

  function layout(target) {
    if (!scrim) return;
    const vw = window.innerWidth, vh = window.innerHeight;
    const isl = island && island.getBoundingClientRect();

    const bw = bubble.offsetWidth || 384, bh = bubble.offsetHeight || 180;
    let bx = isl ? isl.left + isl.width / 2 - bw / 2 : vw / 2 - bw / 2;
    let by = isl ? isl.bottom + 30 : vh * 0.6;
    if (by + bh > vh - 14 && isl) by = isl.top - bh - 30;
    bx = clamp(bx, 14, vw - bw - 14); by = clamp(by, 14, vh - bh - 14);
    bubble.style.left = bx + 'px'; bubble.style.top = by + 'px';

    const pw = 76, ph = 76;
    let px, py;
    const t = target && target !== island && vis(target) ? target.getBoundingClientRect() : null;
    if (t) {
      px = t.left + t.width / 2 - pw / 2 + (t.left + t.width / 2 > vw * 0.55 ? -pw * 0.32 : pw * 0.32);
      py = t.top - ph * 0.72;
    } else {
      px = bx + 6; py = by - ph * 0.66;
    }
    pip.style.left = clamp(px, 6, vw - pw - 6) + 'px';
    pip.style.top = clamp(py, 6, vh - ph - 6) + 'px';
  }

  function relayout() { layout(lit); }

  function cleanup() {
    Object.keys(REVEAL_AT).forEach((sel) => {
      const el = q(sel); if (el) el.classList.remove('pip-tour-anim', 'pip-tour-hide');
    });
    if (lit) { lit.classList.remove('pip-tour-lit'); lit = null; }
    if (island) { island.classList.remove('pip-tour-focus'); island.removeAttribute('data-m3'); }
    document.removeEventListener('keydown', onKey, true);
    document.removeEventListener('keydown', onMod, true);
    document.removeEventListener('keyup', onMod, true);
    window.removeEventListener('blur', releaseKeys);
    window.removeEventListener('resize', relayout);
    window.__pipTourActive = false;
  }

  function finish() {
    if (!scrim) return;
    cleanup();
    if (window.islandSetPinned) window.islandSetPinned(false);
    try { g && g.setSettings && g.setSettings({ onboardingDone: true }); } catch { /* best effort */ }
    try { g && g.finishOnboarding && g.finishOnboarding(); } catch { /* best effort */ }
    const nodes = [scrim, pip, bubble]; scrim = null;
    nodes.forEach((n) => n && n.classList.remove('in'));
    setTimeout(() => { try { blob && blob.destroy(); } catch {} nodes.forEach((n) => n && n.remove()); }, 380);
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
