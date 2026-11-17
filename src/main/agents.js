'use strict';
const { EventEmitter } = require('events');

class AgentManager extends EventEmitter {
  constructor() { super(); this.agents = new Map(); this._seq = 0; }

  start(name, meta = {}) {
    const id = 'a' + (++this._seq);
    this.agents.set(id, { id, name: name || 'Pip', state: 'working', say: '', startedAt: Date.now(), ...meta });
    this._emit();
    return id;
  }
  update(id, patch) { const a = this.agents.get(id); if (a) { Object.assign(a, patch); this._emit(); } }
  finish(id, state = 'done', lingerMs = 1400) {
    const a = this.agents.get(id); if (!a) return;
    a.state = state; this._emit();
    setTimeout(() => { this.agents.delete(id); this._emit(); }, lingerMs);
  }
  list() { return [...this.agents.values()]; }
  active() { return this.list().filter((a) => a.state !== 'done'); }
  _emit() { this.emit('changed', this.list()); }
}

module.exports = { AgentManager };
