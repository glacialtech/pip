'use strict';
const { streamChat } = require('./llm');
const { visionModelFor } = require('./providers');

const LOCAL_BASE = 'http://localhost:11434/v1';
const localModel = (cfg) => cfg.vision?.localModel || 'qwen2.5vl:7b';

function localCfg(cfg) {
  const slot = cfg.api?.local || {};
  return { ...cfg, api: { ...cfg.api, provider: 'local', local: { ...slot, baseUrl: slot.baseUrl || LOCAL_BASE } } };
}

function route(cfg, blind = new Set()) {
  const mode = cfg.vision?.mode || 'auto';
  const provider = cfg.api?.provider || 'local';
  const own = visionModelFor(provider, cfg.api?.[provider]);
  const ownUsable = Boolean(own) && !blind.has(provider + ':' + own);
  if (provider === 'local') return { kind: 'direct', cfg, model: own || localModel(cfg) };
  if (mode === 'model') return ownUsable ? { kind: 'direct', cfg, model: own } : null;
  if (mode === 'local' || !ownUsable) return { kind: 'local', cfg: localCfg(cfg), model: localModel(cfg) };
  return { kind: 'direct', cfg, model: own };
}

function describeRoute(cfg) {
  const r = route(cfg);
  if (!r) return 'This model can’t see images, and local eyes are off.';
  if (r.kind === 'local') return `Screenshots are described by your local ${r.model}, then ${cfg.api?.[cfg.api?.provider]?.model || 'your model'} answers.`;
  return `${r.model} looks at screenshots directly.`;
}

async function describe({ cfg, image, question, signal, ensureLocal }) {
  if (ensureLocal) await ensureLocal();
  const text = await streamChat({
    cfg: localCfg(cfg), model: localModel(cfg), signal,
    messages: [
      { role: 'system', content: 'You are the eyes for another assistant that cannot see. Describe this screenshot factually and concisely: '
        + 'the app or window in front, window titles, the important visible text, buttons and controls with their approximate position as screen fractions like (0.82, 0.05), '
        + 'open dialogs, errors and selections. Quote short on-screen text exactly. Do not speculate or give advice. Under 220 words.'
        + (/game|\bhud\b|playing/i.test(String(question || '')) ? ' For game scenes, prioritize game identity/confidence, play/menu state, readable HUD values, objective text, player/camera, terrain, visible actors/hazards and displayed controls. Say unknown for unreadable or hidden state; one frame cannot prove motion.' : '') },
      { role: 'user', content: [
        { type: 'text', text: `The user asked: ${String(question || 'What is on my screen?').slice(0, 600)}` },
        { type: 'image_url', image_url: { url: image } }
      ] }
    ]
  });
  return String(text || '').trim();
}

module.exports = { route, describe, describeRoute, localCfg };
