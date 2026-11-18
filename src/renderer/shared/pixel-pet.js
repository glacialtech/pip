'use strict';
// Shared pixel-art Pip mascot — the blue pixel cloud, used everywhere the mascot
// shows (notch pill, cursor companion, island header, tour). It renders a tiny 16x16
// canvas to the host <img>'s src as a data URL, so all existing positioning and class
// code keeps working.
//
// Two modes: expressions (static faces, idle-animated with blink / puff / glance) and
// ANIMATIONS — pixelized versions of the app's lifecycle animations (wide-eyes while
// listening, thinking dots, working pause-bars, the "!" for needs, the alert triangle,
// the notification badge, sleep Z's). Switching between any of them MORPHS: a quick
// pixel dissolve from the old shape into the new one.
(() => {
  const PAL = { B: '#4c8dff', S: '#8fb6ff', D: '#2b5fd1', W: '#eef4ff', K: '#17213b', P: '#ff7bac', Y: '#ffe08a' };
  const CLOUD_A = ['....SSS...SS....', '..SSBBSS.SBBBS..', '.SBBBBBBBBBBBBB.', 'SBBBBBBBBBBBBBBB', 'BBBBBBBBBBBBBBBB', 'BBBBBBBBBBBBBBBB', 'BBBBBBBBBBBBBBBD', 'DBBBBBBBBBBBBBDD', '.DBBBBBBBBBBBBD.', '..DDDDDDDDDDDD..', '....DDDDDDDD....'];
  const CLOUD_B = ['.....SS..SSS....', '..SBBSS.SSBBBS..', '.SBBBBBBBBBBBBB.', 'SBBBBBBBBBBBBBBB', 'BBBBBBBBBBBBBBBB', 'BBBBBBBBBBBBBBBB', 'DBBBBBBBBBBBBBBB', 'DDBBBBBBBBBBBBBD', '.DBBBBBBBBBBBBD.', '..DDDDDDDDDDDD..', '.....DDDDDDD....'];
  const rnd = (a, b) => a + Math.random() * (b - a);
  // Fixed per-cell order for the dissolve morph (looks like a pixel wipe, not static).
  const DISS = Array.from({ length: 256 }, () => Math.random());
  const MORPH = 300;

  const MAP = { neutral: 'neutral', happy: 'happy', proud: 'proud', sad: 'sad', sleepy: 'sleepy', curious: 'curious', angry: 'angry', surprised: 'surprised', love: 'love', wink: 'wink', focused: 'focused', excited: 'happy' };
  const ANIM_NAMES = ['wide-eyes', 'thinking', 'thinking-extra', 'alert', 'exclamation', 'notification', 'sleep'];
  function animFromLabel(label) {
    const L = String(label || '').toLowerCase();
    if (L.includes('listen')) return 'wide-eyes';
    if (L.includes('work')) return 'thinking-extra';
    if (L.includes('think')) return 'thinking';
    if (L.includes('head') || L.includes('alert')) return 'alert';
    if (L.includes('need') || L.includes('attention')) return 'exclamation';
    if (L.includes('new') || L.includes('done') || L.includes('notif') || L.includes('success')) return 'notification';
    if (L.includes('rest') || L.includes('sleep')) return 'sleep';
    return null;
  }
  function exprFromArt(art) {
    if (!art) return 'neutral';
    if (art.expression && MAP[art.expression]) return MAP[art.expression];
    const L = String(art.label || art.state || '').toLowerCase();
    if (L.includes('talk') || L.includes('speak')) return 'happy';
    if (L.includes('done') || L.includes('success')) return 'proud';
    if (L.includes('error') || L.includes('fail')) return 'sad';
    return 'neutral';
  }

  function mount(img, opts = {}) {
    if (!img) return null;
    const px = opts.px || 32;
    const cv = document.createElement('canvas'); cv.width = 16; cv.height = 16;
    const ctx = cv.getContext('2d');
    // fitParent: let the host CSS size the <img> (used by the colored job avatars);
    // otherwise pin it to px so standalone mounts have a definite size.
    try { img.style.imageRendering = 'pixelated'; if (!opts.fitParent) { img.style.width = px + 'px'; img.style.height = px + 'px'; } } catch { /* ok */ }
    let wasConnected = false;

    let grid = new Array(256).fill(null);
    let mode = 'expr', expr = 'neutral', animName = null;
    let look = 0, blink = false, bob = 0, frameB = false;
    let morphStart = -9999, prevGrid = null;
    let raf = 0, drawAt = 0, blinkAt = performance.now() + rnd(1500, 4000);
    let idleAt = performance.now() + rnd(4000, 9000), idleExpr = null, idleUntil = 0;
    let destroyed = false;

    const P = (x, y, c) => { x |= 0; y |= 0; if (c && x >= 0 && x < 16 && y >= 0 && y < 16) grid[y * 16 + x] = c; };
    const clearG = () => grid.fill(null);
    function blit() {
      ctx.clearRect(0, 0, 16, 16);
      for (let k = 0; k < 256; k++) { const c = grid[k]; if (c) { ctx.fillStyle = c; ctx.fillRect(k % 16, (k / 16) | 0, 1, 1); } }
    }
    function cloud(yOff, fB) {
      const rows = fB ? CLOUD_B : CLOUD_A;
      for (let y = 0; y < rows.length; y++) for (let x = 0; x < 16; x++) { const c = PAL[rows[y][x]]; if (c) P(x, y + yOff, c); }
    }

    // ---- expressions (static faces, idle-animated) ----
    function eyesOpen(ey, up) {
      for (const bx of [4, 10]) { P(bx, ey, PAL.W); P(bx + 1, ey, PAL.W); P(bx, ey + 1, PAL.W); P(bx + 1, ey + 1, PAL.W); P(bx + (look > 0 ? 1 : 0), ey + (up ? 0 : 1), PAL.K); }
    }
    function closed(ey) { P(4, ey + 1, PAL.K); P(5, ey + 1, PAL.K); P(10, ey + 1, PAL.K); P(11, ey + 1, PAL.K); }
    function drawExpr() {
      const yOff = 3 + (bob ? -1 : 0);
      cloud(yOff, frameB);
      const ey = yOff + 4, my = yOff + 7;
      const e = idleUntil > performance.now() && idleExpr ? idleExpr : expr;
      if (blink && (e === 'neutral' || e === 'focused' || e === 'curious')) { closed(ey); return; }
      switch (e) {
        case 'happy': case 'proud':
          eyesOpen(ey, true); P(2, my - 1, PAL.P); P(13, my - 1, PAL.P); P(6, my, PAL.K); P(7, my, PAL.K); P(8, my, PAL.K); P(9, my, PAL.K);
          if (e === 'proud') { P(14, ey - 2, PAL.Y); P(13, ey - 1, PAL.Y); P(15, ey - 1, PAL.Y); P(14, ey, PAL.Y); }
          break;
        case 'sad':
          P(4, ey - 1, PAL.D); P(11, ey - 1, PAL.D); for (const bx of [4, 10]) { P(bx, ey, PAL.W); P(bx + 1, ey, PAL.W); P(bx, ey + 1, PAL.W); P(bx + 1, ey + 1, PAL.W); P(bx, ey + 1, PAL.K); } P(6, my + 1, PAL.K); P(7, my, PAL.K); P(8, my, PAL.K); P(9, my + 1, PAL.K);
          break;
        case 'sleepy':
          closed(ey); P(13, yOff, PAL.W); P(14, yOff - 1, PAL.W); P(13, yOff + 1, PAL.W); P(14, yOff + 1, PAL.W);
          break;
        case 'curious':
          P(4, ey - 1, PAL.S); P(5, ey - 1, PAL.S); eyesOpen(ey, true); P(8, my, PAL.K);
          break;
        case 'angry':
          P(3, ey - 1, PAL.D); P(4, ey, PAL.D); P(11, ey - 1, PAL.D); P(10, ey, PAL.D); P(4, ey + 1, PAL.K); P(5, ey + 1, PAL.K); P(10, ey + 1, PAL.K); P(11, ey + 1, PAL.K); P(6, my, PAL.K); P(7, my, PAL.K); P(8, my, PAL.K); P(9, my, PAL.K);
          break;
        case 'surprised':
          for (const bx of [4, 10]) { for (let dx = -1; dx <= 1; dx++) for (let dy = -1; dy <= 1; dy++) P(bx + dx, ey + dy, PAL.W); P(bx, ey, PAL.K); } P(7, my, PAL.K); P(8, my, PAL.K); P(7, my + 1, PAL.K); P(8, my + 1, PAL.K);
          break;
        case 'love':
          for (const bx of [3, 9]) { P(bx, ey, PAL.P); P(bx + 1, ey, PAL.P); P(bx + 2, ey, PAL.P); P(bx + 3, ey, PAL.P); P(bx, ey + 1, PAL.P); P(bx + 1, ey + 1, PAL.P); P(bx + 2, ey + 1, PAL.P); P(bx + 3, ey + 1, PAL.P); P(bx + 1, ey + 2, PAL.P); P(bx + 2, ey + 2, PAL.P); } P(6, my, PAL.K); P(7, my, PAL.K); P(8, my, PAL.K); P(9, my, PAL.K);
          break;
        case 'wink':
          P(4, ey + 1, PAL.K); P(5, ey + 1, PAL.K); P(10, ey, PAL.W); P(11, ey, PAL.W); P(10, ey + 1, PAL.W); P(11, ey + 1, PAL.W); P(10, ey + 1, PAL.K); P(6, my, PAL.K); P(7, my, PAL.K); P(8, my, PAL.K); P(9, my, PAL.K);
          break;
        case 'focused':
          P(4, ey + 1, PAL.W); P(5, ey + 1, PAL.W); P(10, ey + 1, PAL.W); P(11, ey + 1, PAL.W); P(5, ey + 1, PAL.K); P(10, ey + 1, PAL.K); P(7, my, PAL.K); P(8, my, PAL.K);
          break;
        default:
          eyesOpen(ey, false); P(7, my, PAL.K);
      }
    }

    // ---- pixelized lifecycle animations (faithful to the original GIFs) ----
    function disc(cx, cy, r, c) { for (let y = -r; y <= r; y++) for (let x = -r; x <= r; x++) if (x * x + y * y <= r * r + r * 0.4) P(cx + x, cy + y, c); }

    // wide-eyes: cloud with two rounded pause-bar eyes (❚❚).
    function aWideEyes(t) {
      const up = Math.sin(t / 460) > 0.55 ? -1 : 0;
      cloud(3 + up, false);
      const ey = 6 + up;
      for (let y = ey; y <= ey + 3; y++) { P(5, y, PAL.W); P(6, y, PAL.W); P(9, y, PAL.W); P(10, y, PAL.W); }
      P(5, ey - 1, PAL.W); P(6, ey - 1, PAL.W); P(9, ey - 1, PAL.W); P(10, ey - 1, PAL.W); // rounded tops
    }

    // thinking: three dots bouncing in a wave (the loading "...").
    function aThinking(t) {
      const xs = [3, 7, 11];
      xs.forEach((x, i) => {
        const off = Math.round(Math.max(0, Math.sin(t / 170 - i * 0.95)) * -3);
        for (let dx = 0; dx < 3; dx++) for (let dy = 0; dy < 3; dy++) P(x + dx, 7 + dy + off, PAL.B);
        P(x, 7 + off, PAL.S); P(x + 2, 9 + off, PAL.D);
      });
    }

    // thinking-extra: the orbit — a little core with colored rings spinning like an atom.
    const RINGS = ['#39d98a', '#ff7bac', '#ffb24d'];
    function aOrbit(t) {
      for (let r = 0; r < 3; r++) {
        const tilt = t / 820 + r * (Math.PI / 3), ca = Math.cos(tilt), sa = Math.sin(tilt), rx = 7, ry = 2.5;
        for (let s = 0; s < 22; s++) { const a = s / 22 * Math.PI * 2, bx = rx * Math.cos(a), by = ry * Math.sin(a); P(Math.round(8 + bx * ca - by * sa), Math.round(8 + bx * sa + by * ca), RINGS[r]); }
        const ea = t / 240 + r * 2.1, bx = rx * Math.cos(ea), by = ry * Math.sin(ea), ex = Math.round(8 + bx * ca - by * sa), ey = Math.round(8 + bx * sa + by * ca);
        P(ex, ey, PAL.W); P(ex + 1, ey, RINGS[r]); P(ex, ey + 1, RINGS[r]);
      }
      disc(8, 8, 2, PAL.B); P(7, 7, PAL.S); P(9, 9, PAL.D); // core on top
    }

    // exclamation: an upright "!" that bobs (needs you).
    function aExclaim(t) {
      const by = Math.round(Math.abs(Math.sin(t / 240)) * -2);
      for (let y = 2; y <= 8; y++) { P(6, y + by, PAL.B); P(7, y + by, PAL.B); P(8, y + by, PAL.B); }
      P(6, 1 + by, PAL.S); P(7, 1 + by, PAL.S); P(8, 1 + by, PAL.S);
      P(6, 8 + by, PAL.D); P(7, 8 + by, PAL.D); P(8, 8 + by, PAL.D);
      for (const dx of [6, 7, 8]) { P(dx, 11 + by, PAL.B); P(dx, 12 + by, PAL.D); }
    }

    // alert: a tilted "!" shaking urgently.
    function aAlert(t) {
      const sh = Math.round(Math.sin(t / 55) * 1.2);
      for (let y = 2; y <= 8; y++) { const skew = Math.round((8 - y) * 0.6); P(6 + skew + sh, y, PAL.B); P(7 + skew + sh, y, PAL.B); }
      for (let y = 2; y <= 8; y++) { const skew = Math.round((8 - y) * 0.6); P(5 + skew + sh, y, PAL.S); }
      const skewTop = Math.round(6 * 0.6);
      P(6 + skewTop + sh, 1, PAL.S); P(7 + skewTop + sh, 1, PAL.S);
      for (const dx of [6, 7]) { P(dx + sh, 11, PAL.B); P(dx + sh, 12, PAL.B); } P(6 + sh, 12, PAL.D); P(7 + sh, 12, PAL.D);
    }

    // notification: happy cloud with an unread badge pinned at the top-right (gentle pulse).
    function aNotify(t) {
      cloud(3, false);
      const ey = 7;
      for (const bx of [4, 10]) { P(bx, ey, PAL.W); P(bx + 1, ey, PAL.W); P(bx, ey + 1, PAL.W); P(bx + 1, ey + 1, PAL.W); P(bx, ey + 1, PAL.K); }
      P(6, 10, PAL.K); P(7, 10, PAL.K); P(8, 10, PAL.K); P(9, 10, PAL.K);
      // round pink badge in the corner; swells on a slow pulse, no orbit
      P(12, 2, PAL.P); P(13, 2, PAL.P); P(12, 3, PAL.P); P(13, 3, PAL.P);
      if (Math.sin(t / 320) > -0.1) { P(13, 1, PAL.P); P(12, 1, PAL.S); P(14, 2, PAL.P); P(14, 3, PAL.P); P(13, 4, PAL.P); P(11, 2, PAL.S); P(11, 3, PAL.S); }
    }

    // sleep: the cloud settled to a single dot that gently breathes.
    function aSleep(t) {
      const big = Math.sin(t / 620) > 0;
      if (big) {
        for (let y = 6; y <= 9; y++) for (let x = 6; x <= 9; x++) { if ((x === 6 || x === 9) && (y === 6 || y === 9)) continue; P(x, y, PAL.B); }
        P(7, 6, PAL.S); P(8, 9, PAL.D);
      } else { for (let y = 7; y <= 8; y++) for (let x = 7; x <= 8; x++) P(x, y, PAL.B); }
    }

    const ANIM = { 'wide-eyes': aWideEyes, 'thinking': aThinking, 'thinking-extra': aOrbit, 'alert': aAlert, 'exclamation': aExclaim, 'notification': aNotify, 'sleep': aSleep };

    function startMorph() { morphStart = performance.now(); prevGrid = grid.slice(); }
    function setExpr(e) { if (!e) return; if (mode === 'anim') startMorph(); mode = 'expr'; expr = e; animName = null; }
    function setAnim(name) { if (mode === 'anim' && animName === name) return; startMorph(); mode = 'anim'; animName = name; }

    function render(t) {
      clearG();
      if (mode === 'anim' && ANIM[animName]) ANIM[animName](t); else drawExpr();
      if (prevGrid && t - morphStart < MORPH) {
        const p = (t - morphStart) / MORPH;
        for (let k = 0; k < 256; k++) if (!(DISS[k] <= p)) grid[k] = prevGrid[k];
      } else if (prevGrid) prevGrid = null;
      blit();
    }

    function loop(t) {
      if (destroyed) return;
      // Auto-reap: once the host <img> has been in the DOM and then leaves it (a job
      // card / dock avatar was rebuilt), stop the loop so views don't pile up.
      if (img.isConnected) wasConnected = true; else if (wasConnected) { destroyed = true; return; }
      if (t > blinkAt) { blink = !blink; blinkAt = t + (blink ? 110 : rnd(1800, 4800)); }
      if (Math.floor(t / 430) % 2 !== (frameB ? 1 : 0)) frameB = !frameB;
      bob = Math.floor(t / 900) % 2;
      if (mode === 'expr' && t > idleAt && expr === 'neutral') { idleExpr = Math.random() < 0.5 ? 'wink' : 'curious'; idleUntil = t + 900; idleAt = t + rnd(5000, 11000); }
      if (t - drawAt > 80 || t - morphStart < MORPH) { drawAt = t; render(t); try { img.src = cv.toDataURL(); } catch { /* ok */ } }
      raf = requestAnimationFrame(loop);
    }
    render(performance.now()); try { img.src = cv.toDataURL(); } catch { /* ok */ }
    raf = requestAnimationFrame(loop);

    function route(art) {
      if (art && (art.anim || art.animation)) {
        const name = ANIM_NAMES.includes(art.animation) ? art.animation : animFromLabel(art.label || art.state);
        if (name && ANIM[name]) { setAnim(name); return; }
      }
      setExpr(typeof art === 'string' ? (MAP[art] || art) : exprFromArt(art));
    }

    return {
      apply(art) { route(art); },
      setState(s) { route({ state: s, label: s }); },
      setExpression(n) { if (n) setExpr(MAP[n] || n); },
      setFace(f) { look = f; },
      destroy() { destroyed = true; cancelAnimationFrame(raf); }
    };
  }
  // Map a background-task mood to mascot art (animations/expressions above).
  function moodArt(mood) {
    const m = String(mood || 'working').toLowerCase();
    if (m === 'working' || m === 'running') return { anim: true, animation: 'thinking-extra' };
    if (m === 'thinking' || m === 'planning' || m === 'queued') return { anim: true, animation: 'thinking' };
    if (m === 'waiting' || m === 'approval' || m === 'waiting_approval') return { anim: true, animation: 'exclamation' };
    if (m === 'done' || m === 'success' || m === 'complete') return { expression: 'proud' };
    if (m === 'failed' || m === 'error') return { expression: 'sad' };
    if (m === 'paused' || m === 'stopped' || m === 'interrupted') return { expression: 'sleepy' };
    if (m === 'idle') return { expression: 'neutral' };
    return { anim: true, animation: 'thinking-extra' };
  }
  window.PixelMascot = { mount, fromArt: exprFromArt, moodArt };
})();
