'use strict';
// Developer settings panel. Everything here drives the REAL app through the existing
// gateway and shared modules — nothing is mocked. Replay the onboarding tour, preview
// every pixel-cloud mascot expression, simulate assistant states, fire earcons, test
// the voice engine, and copy a secret-free diagnostics dump.
(() => {
  const g = window.pip;
  const $ = (id) => document.getElementById(id);

  let toastT = 0;
  function toast(msg, err) {
    const el = $('toast'); if (!el) return;
    el.textContent = msg; el.classList.toggle('error', Boolean(err)); el.hidden = false;
    clearTimeout(toastT); toastT = setTimeout(() => { el.hidden = true; }, err ? 6000 : 2200);
  }

  const EXPR = ['neutral', 'happy', 'curious', 'proud', 'love', 'wink', 'surprised', 'focused', 'sleepy', 'sad', 'angry'];
  const STATES = ['idle', 'listening', 'thinking', 'speaking', 'working', 'alert', 'needs', 'notify', 'sleep'];
  const SOUNDS = ['listen', 'agentStart', 'agentDone', 'needsYou', 'tap', 'drop', 'undock', 'sketch'];

  let mascot = null, inited = false;

  function chip(label, onClick) {
    const b = document.createElement('button');
    b.type = 'button'; b.className = 'btn small'; b.textContent = label; b.onclick = onClick;
    return b;
  }

  function init() {
    if (inited || !$('devExpr')) return; inited = true;

    // Onboarding
    $('devReplayTour')?.addEventListener('click', () => {
      if (!window.PipTour) return toast('Tour unavailable', true);
      $('settingsBack')?.click();                    // close settings so the tour shows over the island
      setTimeout(() => window.PipTour.start({}), 180);
    });
    $('devResetTour')?.addEventListener('click', async () => {
      try { await g?.setSettings?.({ onboardingDone: false }); toast('Tour will show on next launch.'); }
      catch { toast('Could not update settings.', true); }
    });

    // Mascot lab
    const img = $('devMascot');
    if (img && window.PixelMascot) mascot = window.PixelMascot.mount(img, { px: 64 });
    else if (img && window.Mascot) img.src = window.Mascot.STATE.idle.src;
    const exprWrap = $('devExpr');
    if (exprWrap) EXPR.forEach((e) => exprWrap.appendChild(chip(e, () => {
      mascot?.setExpression(e);
      const n = $('devMascotName'); if (n) n.textContent = e;
    })));

    // Simulate state
    const stWrap = $('devStates');
    if (stWrap) STATES.forEach((s) => stWrap.appendChild(chip(s, () => {
      try { g?.setState?.(s); } catch { /* ignore */ }
      try { if (mascot && window.Mascot) mascot.apply(window.Mascot.forState(s)); } catch { /* ignore */ }
    })));

    // Sounds
    const sWrap = $('devSounds');
    if (sWrap) SOUNDS.forEach((k) => sWrap.appendChild(chip(k, () => {
      if (!window.PipEarcons || !window.PipEarcons.play(k)) toast('Sounds are off or unavailable.', true);
    })));

    // Voice
    $('devSpeak')?.addEventListener('click', async () => {
      try { await g?.speak?.("Hi, I'm Pip. This is a voice test."); toast('Speaking…'); }
      catch { toast('Voice test failed.', true); }
    });

    // Diagnostics
    renderDiag();
    $('devCopyDiag')?.addEventListener('click', async () => {
      try { await navigator.clipboard.writeText(await diagText()); toast('Diagnostics copied.'); }
      catch { toast('Copy failed.', true); }
    });
    $('devReload')?.addEventListener('click', () => location.reload());
  }

  function versions() {
    const ua = navigator.userAgent;
    const pick = (re) => (ua.match(re) || [])[1] || '?';
    return {
      runtime: window.__TAURI__ ? 'Tauri 2 (Rust)' : 'WebView',
      chrome: pick(/(?:Edg|Chrome)\/([\d.]+)/)
    };
  }

  function renderDiag() {
    const el = $('devDiag'); if (!el) return;
    const v = versions();
    const rows = [
      ['Runtime', v.runtime],
      ['WebView2', v.chrome],
      ['Platform', navigator.platform],
      ['Screen', `${screen.width}×${screen.height} @ ${window.devicePixelRatio}x`],
      ['Language', navigator.language]
    ];
    el.replaceChildren();
    rows.forEach(([k, val]) => {
      const r = document.createElement('div'); r.className = 'dev-diag-row';
      const b = document.createElement('b'); b.textContent = k;
      const s = document.createElement('span'); s.textContent = String(val);
      r.append(b, s); el.appendChild(r);
    });
  }

  async function diagText() {
    const v = versions();
    let st = '';
    try { const s = await g?.getSettings?.(); if (s) st = redact(s); } catch { /* ignore */ }
    return [
      'pip diagnostics',
      `${v.runtime} · WebView2 ${v.chrome}`,
      `Platform ${navigator.platform} · ${screen.width}x${screen.height}@${window.devicePixelRatio}x · ${navigator.language}`,
      `UA ${navigator.userAgent}`,
      '',
      'Settings (secrets removed):',
      st
    ].join('\n');
  }

  function redact(obj) {
    const SECRET = /key|token|pass|secret|authorization|cookie/i;
    const walk = (o) => {
      if (!o || typeof o !== 'object') return o;
      if (Array.isArray(o)) return o.map(walk);
      const out = {};
      for (const [k, val] of Object.entries(o)) out[k] = SECRET.test(k) ? (val ? '«redacted»' : val) : walk(val);
      return out;
    };
    try { return JSON.stringify(walk(obj), null, 2); } catch { return '{}'; }
  }

  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', init);
  else init();
})();
