(function (root) {
  'use strict';
  let ctx = null, suspendTimer = null, allowFn = () => true;

  function ensureCtx() {
    const AC = root.AudioContext || root.webkitAudioContext;
    if (!AC) return null;
    if (!ctx) { try { ctx = new AC(); } catch { return null; } }
    if (ctx.state === 'suspended') { try { ctx.resume(); } catch {} }
    clearTimeout(suspendTimer);
    suspendTimer = setTimeout(() => { try { if (ctx && ctx.state === 'running') ctx.suspend(); } catch {} }, 700);
    return ctx;
  }

  function tone(ac, { freq = 520, toFreq = null, start = 0, dur = 0.09, gain = 0.045, type = 'sine' }) {
    const t0 = ac.currentTime + start;
    const osc = ac.createOscillator(), g = ac.createGain();
    osc.type = type;
    osc.frequency.setValueAtTime(freq, t0);
    if (toFreq) osc.frequency.exponentialRampToValueAtTime(Math.max(40, toFreq), t0 + dur);
    g.gain.setValueAtTime(0.0001, t0);
    g.gain.exponentialRampToValueAtTime(gain, t0 + Math.min(0.015, dur * 0.25));
    g.gain.exponentialRampToValueAtTime(0.0001, t0 + dur);
    osc.connect(g); g.connect(ac.destination);
    osc.start(t0); osc.stop(t0 + dur + 0.01);
  }

  function play(kind) {
    if (!allowFn()) return false;
    const ac = ensureCtx();
    if (!ac) return false;
    try {
      if (kind === 'listen') {
        tone(ac, { freq: 523.25, start: 0, dur: 0.07, gain: 0.038 });
        tone(ac, { freq: 659.25, start: 0.055, dur: 0.09, gain: 0.042 });
      } else if (kind === 'agentStart') {
        tone(ac, { freq: 440, toFreq: 587.33, start: 0, dur: 0.11, gain: 0.036, type: 'triangle' });
      } else if (kind === 'agentDone') {
        tone(ac, { freq: 587.33, start: 0, dur: 0.08, gain: 0.038 });
        tone(ac, { freq: 783.99, start: 0.07, dur: 0.14, gain: 0.042 });
      } else if (kind === 'needsYou') {
        tone(ac, { freq: 659.25, start: 0, dur: 0.085, gain: 0.048, type: 'triangle' });
        tone(ac, { freq: 523.25, start: 0.095, dur: 0.085, gain: 0.044, type: 'triangle' });
        tone(ac, { freq: 659.25, start: 0.19, dur: 0.12, gain: 0.048, type: 'triangle' });
      } else if (kind === 'sketch') {
        tone(ac, { freq: 310, toFreq: 430, start: 0, dur: 0.055, gain: 0.02, type: 'sine' });
      } else if (kind === 'undock') {
        tone(ac, { freq: 392, toFreq: 523.25, start: 0, dur: 0.065, gain: 0.028 });
      } else if (kind === 'tap') {
        // Soft, rounded click — a gentle "tip" on press.
        tone(ac, { freq: 430, toFreq: 320, start: 0, dur: 0.05, gain: 0.026, type: 'sine' });
      } else if (kind === 'drop') {
        // Comfy water-drop "bloop" for notable actions.
        tone(ac, { freq: 760, toFreq: 360, start: 0, dur: 0.12, gain: 0.03, type: 'sine' });
        tone(ac, { freq: 300, start: 0.02, dur: 0.09, gain: 0.018, type: 'sine' });
      }
      return true;
    } catch { return false; }
  }

  // Subtle click feedback on specific interactive controls. Opt-out per element with
  // data-sfx="off"; choose another earcon with data-sfx="drop". Honors the enabled toggle.
  function bindClicks(target, { selector = 'button, [role="button"], .pill, .chip, .tab, a[href], [data-sfx]', kind = 'tap' } = {}) {
    const doc = target || root.document;
    if (!doc || doc.__pipClickSfx) return;
    doc.__pipClickSfx = true;
    doc.addEventListener('pointerdown', (e) => {
      if (e.button !== undefined && e.button !== 0) return;
      const t = e.target?.closest?.(selector);
      if (!t || t.disabled || t.getAttribute?.('aria-disabled') === 'true') return;
      const want = t.dataset?.sfx;
      if (want === 'off') return;
      play(want && want !== 'on' ? want : kind);
    }, true);
  }

  const api = { play, bindClicks, configure: ({ enabled } = {}) => { if (typeof enabled === 'function') allowFn = enabled; } };
  if (typeof module !== 'undefined' && module.exports) module.exports = api;
  root.PipEarcons = api;
})(typeof globalThis !== 'undefined' ? globalThis : window);
