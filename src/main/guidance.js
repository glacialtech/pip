'use strict';
const { EventEmitter } = require('node:events');
const { randomUUID } = require('node:crypto');
const fs = require('node:fs');
const path = require('node:path');
const { streamChat } = require('./llm');
const { visionModelFor } = require('./providers');
function parseStep(text) {
  const clean = String(text).replace(/^```(?:json)?\s*/i, '').replace(/\s*```$/, '').trim();
  const match = clean.match(/\{[\s\S]*\}/); const step = JSON.parse(match ? match[0] : clean);
  if (typeof step.instruction !== 'string' || !step.instruction.trim()) throw new Error('The visual model returned no walkthrough instruction.');
  if (step.target != null) {
    if (![step.target.x, step.target.y].every((v) => typeof v === 'number' && Number.isFinite(v) && v >= 0 && v <= 1)) throw new Error('The visual model returned an invalid target.');
    step.target = { x: step.target.x, y: step.target.y, label: String(step.target.label || '').slice(0, 80) };
  }
  return { instruction: step.instruction.slice(0, 1000), expected: String(step.expected || '').slice(0, 500), target: step.target || null, completedPrevious: step.completedPrevious === true, done: step.done === true, observation: String(step.observation || step.instruction).slice(0, 1500) };
}
class Guidance extends EventEmitter {
  constructor({ userDataDir, config, captureScreen, screenContext, draw, announce, chat = streamChat, vision = null } = {}) {
    super(); this.file = path.join(userDataDir, 'walkthroughs.json'); this.config = config; this.captureScreen = captureScreen; this.vision = vision;
    this.context = screenContext; this.draw = draw || (() => {}); this.announce = announce || (() => {}); this.chat = chat; this.guides = new Map(); this.pending = new Map(); this.debounce = null;
    try { for (const guide of JSON.parse(fs.readFileSync(this.file, 'utf8'))) this.guides.set(guide.id, { ...guide, status: ['complete', 'stopped'].includes(guide.status) ? guide.status : 'paused' }); } catch { /* First use. */ }
  }
  save(guide) { guide.updatedAt = Date.now(); fs.mkdirSync(path.dirname(this.file), { recursive: true }); fs.writeFileSync(this.file, JSON.stringify([...this.guides.values()].slice(-40))); this.emit('changed', structuredClone(guide)); return structuredClone(guide); }
  get(threadId) { return structuredClone([...this.guides.values()].reverse().find((guide) => guide.threadId === threadId && guide.status !== 'stopped') || null); }
  async start(threadId, goal) {
    goal = String(goal || '').trim().slice(0, 1200); if (!threadId || !goal) throw new Error('Choose a conversation and describe what you want to learn.');
    const current = this.get(threadId); if (current && !['complete', 'stopped'].includes(current.status)) this.stop(current.id);
    const guide = { id: randomUUID(), threadId, goal, status: 'observing', step: 0, instruction: 'Looking at the screen…', expected: '', history: [], target: null, createdAt: Date.now() };
    this.guides.set(guide.id, guide); this.save(guide); return this.advance(guide.id);
  }
  continue(id, note = '') { return this.advance(id, note); }
  async advance(id, note = '') {
    const guide = this.guides.get(id); if (!guide) throw new Error('Walkthrough not found.');
    if (this.pending.has(id)) return this.pending.get(id).promise;
    const controller = new AbortController();
    const promise = this.observe(guide, String(note).slice(0, 800), controller.signal).finally(() => this.pending.delete(id));
    this.pending.set(id, { controller, promise }); return promise;
  }
  async observe(guide, note, signal) {
    guide.status = 'observing'; this.save(guide);
    try {
      let cfg = this.config.raw(); const provider = cfg.api?.provider || 'local';
      let model = visionModelFor(provider, cfg.api?.[provider]);
      if (this.vision) {
        const r = this.vision.route(cfg);
        if (!r) model = null;
        else { cfg = r.cfg; model = r.model; if (r.kind === 'local') await this.vision.ensureLocal?.(); }
      }
      if (!model) throw new Error('A screen walkthrough needs a vision-capable model. Choose one in Settings → Model, or turn on local eyes.');
      const shot = await this.captureScreen(); if (!shot) throw new Error('Could not capture the screen.');
      if (signal.aborted) return structuredClone(guide);
      this.context?.capture?.(guide.threadId, shot);
      const system = 'You guide a person through the visible desktop, one step at a time. Only use the supplied current screenshot. ' +
        'Do not click or operate the PC. Return ONLY JSON {instruction,expected,target:{x,y,label}|null,completedPrevious:boolean,done:boolean,observation}. ' +
        'x/y are screen fractions (0..1). Point at the exact visible control the user should click or adjust next. If the app/page is not visible yet, target:null and explain what to open. ' +
        'Verify the previous expected result from the current screenshot before completedPrevious:true. If still waiting, repeat/update that step. ' +
        'Window positions can change: locate everything again. done:true only when the goal is visibly achieved, never just because the user said next.';
      const text = await this.chat({ cfg, model, signal, messages: [{ role: 'system', content: system }, { role: 'user', content: [
        { type: 'text', text: `Goal: ${guide.goal}\nVerified steps: ${JSON.stringify(guide.history.slice(-8))}\nPrevious step: ${guide.instruction}\nExpected: ${guide.expected}\nUser note: ${note || '(none)'}\nCurrent screenshot:` },
        { type: 'image_url', image_url: { url: shot } }
      ] }] });
      if (signal.aborted) return structuredClone(guide);
      const next = parseStep(text);
      if (guide.expected && next.completedPrevious) { guide.history.push({ instruction: guide.instruction, observed: next.observation, at: Date.now() }); guide.step++; }
      Object.assign(guide, { instruction: next.instruction, expected: next.expected, target: next.target, status: next.done ? 'complete' : 'waiting', error: null });
      this.context?.describe?.(guide.threadId, next.observation);
      if (next.target && !next.done) {
        const { x, y, label } = next.target; const fromX = x > .75 ? x - .12 : x + .12;
        this.draw([{ op: 'arrow', from: [fromX, Math.max(.06, y - .1)], to: [x, y] }, { op: 'ring', at: [x, y], r: .028, label: label || 'Click here' }]);
      }
      const saved = this.save(guide);
      try { this.announce({ ...saved, done: next.done }); } catch { /* ignore */ }
      return saved;
    } catch (error) {
      if (signal.aborted) return structuredClone(guide);
      Object.assign(guide, { status: 'paused', error: error.message, instruction: 'Walkthrough paused: ' + error.message }); return this.save(guide);
    }
  }
  interaction() {
    clearTimeout(this.debounce);
    this.debounce = setTimeout(() => { const guide = [...this.guides.values()].reverse().find((g) => g.status === 'waiting'); if (guide) this.advance(guide.id, 'The user clicked. Check whether the expected result is now visible and highlight the next step.').catch(() => {}); }, 900);
    this.debounce.unref?.();
  }
  stop(id) { const guide = this.guides.get(id); if (!guide) return null; this.pending.get(id)?.controller.abort(); guide.status = 'stopped'; return this.save(guide); }
  shutdown() { clearTimeout(this.debounce); for (const value of this.pending.values()) value.controller.abort(); }
}
module.exports = { Guidance, parseStep };
