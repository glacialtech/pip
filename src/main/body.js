'use strict';
const M = require('../renderer/shared/mascot');

class BodyController {
  constructor(emit) {
    this.emit = emit;
    this.phase = 'idle';
    this.timer = null;
    this.value = this.automatic('idle');
  }
  automatic(state) {
    const art = M.forState(state);
    const name = art.src.split('/').pop().split('.')[0];
    const expressions = { listening: 'attentive', thinking: 'curious', working: 'attentive', alert: 'surprised', needs: 'surprised', notify: 'excited', success: 'proud', error: 'confused', sleep: 'sleepy' };
    return { state, expression: art.anim ? (expressions[state] || 'neutral') : name, animation: art.anim ? name : null, source: 'lifecycle', updatedAt: Date.now(), expiresAt: null };
  }
  get() { return { ...this.value }; }
  publish(value) { this.value = value; this.emit(this.get()); return this.get(); }
  lifecycle(state, force = false) {
    this.phase = M.STATE[state] ? state : 'idle';
    const interrupt = force || ['listening', 'thinking', 'working', 'error'].includes(this.phase);
    if (!interrupt && this.value.source === 'model' && this.value.expiresAt > Date.now()) {
      if (this.phase === 'speaking') { clearTimeout(this.timer); this.timer = null; this.held = true; this.value = { ...this.value, expiresAt: Date.now() + 600000 }; }
      else if (this.held) { this.held = false; this.revertIn(2500); }
      return this.publish({ ...this.value, state: this.phase, updatedAt: Date.now() });
    }
    this.held = false;
    clearTimeout(this.timer); this.timer = null;
    return this.publish(this.automatic(this.phase));
  }
  revertIn(ms) {
    clearTimeout(this.timer);
    this.value = { ...this.value, expiresAt: Date.now() + ms };
    this.timer = setTimeout(() => { this.timer = null; this.held = false; this.publish(this.automatic(this.phase)); }, ms);
    this.timer.unref?.();
  }
  act(value) {
    const action = M.validateAction(value);
    if (!action) return false;
    this.held = this.phase === 'speaking';
    this.publish({ state: this.phase, expression: action.expression, animation: action.animation, source: 'model', updatedAt: Date.now(), expiresAt: Date.now() + (this.held ? 600000 : action.duration) });
    if (this.held) { clearTimeout(this.timer); this.timer = null; } else this.revertIn(action.duration);
    return true;
  }
  notice(state, duration = 1800) {
    clearTimeout(this.timer);
    this.phase = 'idle';
    this.publish({ ...this.automatic(state), expiresAt: Date.now() + duration });
    this.timer = setTimeout(() => { this.timer = null; this.publish(this.automatic(this.phase)); }, duration);
    this.timer.unref?.();
  }
  dispose() { clearTimeout(this.timer); this.timer = null; }
}

module.exports = { BodyController };
