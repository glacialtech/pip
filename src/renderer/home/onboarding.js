'use strict';
// First-run walkthrough (Material 3 Expressive). Main opens the REAL island; this
// reveals its own controls one at a time as Pip names them. Pip is the blue pixel
// cloud (same mascot as everywhere else), it "talks" each line in with a typewriter
// reveal, reacts with expressions, glides to each real control and rings it, and
// throws pixel confetti at the finish. Tap Pip for a little hello. Runs once,
// gated by settings.onboardingDone.
(() => {
  const STEPS = [
    { sel: null, expr: 'happy',
      title: "Hey — I'm Pip",
      body: "I live right here on your PC, in this little island. Give me ten seconds and I'll show you around." },
    { sel: '#input', expr: 'curious',
      title: 'Ask me anything',
      body: "Type it right here. I don't just chat — I can actually do things on your computer." },
    { sel: '#micBtn', reveal: '#micBtn', kind: 'talk', expr: 'happy',
      title: 'Or just talk',
      body: "Hold these two keys together and say something. Go on, try it now — I light up the moment I hear you." },
    { sel: '#modeBadge', reveal: '#modeBadge', expr: 'curious',
      title: 'Your brain, your rules',
      body: "Run a model free on your own PC with Ollama, or plug in an API key for Claude, OpenAI, Gemini, Groq, and more. Flip between them whenever." },
    { sel: '#openSettings', reveal: '#openSettings', expr: 'proud',
      title: 'Let me really help',
      body: "Flip one switch in Settings and I can see your screen and use your computer — files, apps, clicks and all. You stay in charge." },
    { sel: '#island', expr: 'love', kind: 'finish',
      title: "That's the tour!",
      body: "I'll tuck back into the notch up top. Tap your hotkey or click me anytime. Let's go." }
  ];
  const REVEAL_AT = { '#micBtn': 2, '#modeBadge': 3, '#openSettings': 4 };
  const CONF = ['#4c8dff', '#8fb6ff', '#ff7bac', '#ffe08a', '#eef4ff'];

  let g, i = 0, island, scrim, pip, pipImg, mascot, bubble, keys, lit = null, started = false;
  let typeTimer = 0, typing = false, fullText = '', tapAt = 0;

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
      '<div class="pt-progress"><span></span></div>' +
      '<button class="pt-skip" type="button">Skip</button>' +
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
    pipImg = document.createElement('img'); pipImg.className = 'pt-pip-img'; pipImg.alt = '';
    pip.appendChild(pipImg);
    document.body.append(scrim, pip, bubble);
    keys = bubble.querySelector('.pt-keys');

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
    document.addEventListener('keydown', onKey, true);
    document.addEventListener('keydown', onMod, true);
    document.addEventListener('keyup', onMod, true);
    window.addEventListener('blur', releaseKeys);
    window.addEventListener('resize', relayout);

    requestAnimationFrame(() => { scrim.classList.add('in'); pip.classList.add('in'); bubble.classList.add('in'); });
    i = 0;
    setTimeout(() => go(0), 520);
  }

  // Next, or complete the typewriter first if it's still running.
  function advance() {
    if (typing) { finishTyping(); return; }
    (i >= STEPS.length - 1 ? finish() : go(i + 1));
  }

  function onKey(e) {
    if (!scrim) return;
    if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); finish(); }
    else if (e.key === 'ArrowRight' || e.key === 'Enter') { e.preventDefault(); e.stopPropagation(); advance(); }
    else if (e.key === 'ArrowLeft') { e.preventDefault(); e.stopPropagation(); go(i - 1); }
  }

  // Live push-to-talk feedback on the "talk" step.
  function onMod(e) {
    if (!scrim || !STEPS[i] || STEPS[i].kind !== 'talk') return;
    setListening(e.ctrlKey && e.altKey);
  }
  function releaseKeys() { setListening(false); }
  function setListening(on) {
    if (!keys) return;
    keys.classList.toggle('live', on);
    keys.querySelectorAll('.m3-key').forEach((k) => k.classList.toggle('down', on));
    keys.querySelector('.pt-hint').textContent = on ? "I'm listening…" : 'Hold both to talk';
    if (pip) pip.classList.toggle('listening', on);
    if (mascot) mascot.setExpression(on ? 'surprised' : STEPS[i].expr);
  }

  // Tap Pip for a quick hello (unless it's busy listening).
  function tapPip() {
    if (!pip || (STEPS[i] && STEPS[i].kind === 'talk' && pip.classList.contains('listening'))) return;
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
    const p = bubble.querySelector('p'); p.textContent = '';
    if (pip) pip.classList.add('talking');
    let n = 0;
    const tick = () => {
      if (!scrim) return;
      p.textContent = text.slice(0, ++n);
      if (n < text.length) { const c = text[n - 1]; typeTimer = setTimeout(tick, c === ' ' ? 14 : /[.,!?—]/.test(c) ? 150 : 20); }
      else finishTyping();
    };
    typeTimer = setTimeout(tick, 220);
  }
  function finishTyping() {
    clearTimeout(typeTimer); typing = false;
    if (bubble) bubble.querySelector('p').textContent = fullText;
    if (pip) pip.classList.remove('talking');
    if (mascot && STEPS[i]) mascot.setExpression(STEPS[i].expr);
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
    bubble.querySelector('.pt-progress span').style.width = `${((i + 1) / STEPS.length) * 100}%`;
    keys.classList.toggle('show', step.kind === 'talk');
    bubble.querySelector('[data-act="back"]').style.visibility = i === 0 ? 'hidden' : 'visible';
    bubble.querySelector('[data-act="next"]').textContent = i >= STEPS.length - 1 ? "Let's go" : 'Next';
    bubble.querySelectorAll('.pt-dot').forEach((d, k) => { d.classList.toggle('on', k === i); d.classList.toggle('seen', k < i); });

    if (lit) { lit.classList.remove('pip-tour-lit'); lit = null; }
    const target = step.sel ? q(step.sel) : null;
    if (target && (step.sel === '#island' || vis(target))) { target.classList.add('pip-tour-lit'); lit = target; }

    if (mascot) mascot.setExpression(step.expr);
    pip.classList.remove('hop'); void pip.offsetWidth; pip.classList.add('hop');
    typeBody(step.body);
    if (step.kind === 'finish') setTimeout(() => { burst(26); pip.classList.add('cheer'); }, 360);
    requestAnimationFrame(() => layout(target));
    setTimeout(() => layout(target), 200);
  }

  // Pixel confetti thrown from Pip.
  function burst(count) {
    if (!pip) return;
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
    clearTimeout(typeTimer); typing = false;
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
    setTimeout(() => { try { mascot && mascot.destroy(); } catch {} nodes.forEach((n) => n && n.remove()); }, 380);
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
