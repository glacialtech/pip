'use strict';

const PROVIDERS = [
  { id: 'pipcloud',   name: 'Pip Cloud',   tag: 'Subscription · no key needed', hue: '#4c8dff', keyless: true, account: true,
    baseUrl: '', model: 'pip-default', models: ['pip-default'] },
  { id: 'local',      name: 'Ollama',      tag: 'On your PC · no key', hue: '#35c759', keyless: true,
    baseUrl: 'http://localhost:11434/v1', model: 'qwen2.5vl:7b', visionModel: 'qwen2.5vl:7b',
    models: ['qwen2.5vl:7b', 'llama3.2', 'qwen2.5:14b', 'gemma3:12b', 'deepseek-r1:8b'] },
  { id: 'anthropic',  name: 'Claude',      tag: 'Anthropic', hue: '#d97757', kind: 'anthropic',
    baseUrl: 'https://api.anthropic.com', model: 'claude-sonnet-5-5', keyHint: 'sk-ant-…',
    models: ['claude-sonnet-5-5', 'claude-opus-5-5', 'claude-haiku-5-5'] },
  { id: 'openai',     name: 'OpenAI',      tag: 'GPT models', hue: '#e8eaed',
    baseUrl: 'https://api.openai.com/v1', model: 'gpt-4o-mini', controlModel: 'gpt-4.1', keyHint: 'sk-…',
    models: ['gpt-4o-mini', 'gpt-4o', 'gpt-4.1', 'o4-mini'] },
  { id: 'deepseek',   name: 'DeepSeek',    tag: 'Chat & reasoner', hue: '#4c8dff', noVision: true,
    baseUrl: 'https://api.deepseek.com/v1', model: 'deepseek-chat', keyHint: 'sk-…',
    models: ['deepseek-chat', 'deepseek-reasoner'] },
  { id: 'kimi',       name: 'Kimi',        tag: 'Moonshot AI', hue: '#a78bfa',
    baseUrl: 'https://api.moonshot.ai/v1', model: 'kimi-k2-0905-preview', visionModel: 'moonshot-v1-8k-vision-preview', keyHint: 'sk-…',
    models: ['kimi-k2-0905-preview', 'kimi-k2-turbo-preview', 'kimi-latest'] },
  { id: 'gemini',     name: 'Gemini',      tag: 'Google', hue: '#f9cc21',
    baseUrl: 'https://generativelanguage.googleapis.com/v1beta/openai', model: 'gemini-3.5-flash', keyHint: 'AIza…',
    models: ['gemini-3.5-flash', 'gemini-3.5-flash-lite', 'gemini-3.1-flash-lite', 'gemini-flash-lite-latest'] },
  { id: 'xai',        name: 'Grok',        tag: 'xAI', hue: '#c9ced6',
    baseUrl: 'https://api.x.ai/v1', model: 'grok-4', keyHint: 'xai-…',
    models: ['grok-4', 'grok-3-mini'] },
  { id: 'qwen',       name: 'Qwen',        tag: 'Alibaba Cloud', hue: '#7c6cff',
    baseUrl: 'https://dashscope-intl.aliyuncs.com/compatible-mode/v1', model: 'qwen-plus', visionModel: 'qwen-vl-max', keyHint: 'sk-…',
    models: ['qwen-plus', 'qwen-max', 'qwen-turbo', 'qwen-vl-max'] },
  { id: 'mistral',    name: 'Mistral',     tag: 'Le Chat models', hue: '#ff8a3d',
    baseUrl: 'https://api.mistral.ai/v1', model: 'mistral-large-latest', visionModel: 'pixtral-large-latest', keyHint: '…',
    models: ['mistral-large-latest', 'mistral-medium-latest', 'pixtral-large-latest'] },
  { id: 'groq',       name: 'Groq',        tag: 'Very fast inference', hue: '#f55036', noVision: true,
    baseUrl: 'https://api.groq.com/openai/v1', model: 'openai/gpt-oss-120b', keyHint: 'gsk_…',
    models: ['openai/gpt-oss-120b', 'openai/gpt-oss-20b', 'qwen/qwen3.8-27b'] },
  { id: 'openrouter', name: 'OpenRouter',  tag: 'Hundreds of models', hue: '#38ab36',
    baseUrl: 'https://openrouter.ai/api/v1', model: 'openrouter/auto', keyHint: 'sk-or-…',
    models: ['openrouter/auto', 'deepseek/deepseek-chat', 'moonshotai/kimi-k2'] },
  { id: 'custom',     name: 'Custom',      tag: 'Any OpenAI-compatible API', hue: '#8a93a6', keyOptional: true,
    baseUrl: '', model: '', keyHint: '(optional)', models: [] }
];

const byId = (id) => PROVIDERS.find((p) => p.id === id);

function providerDefaults() {
  const out = {};
  for (const p of PROVIDERS) {
    out[p.id] = { baseUrl: p.baseUrl, apiKey: '', model: p.model, visionModel: p.visionModel || '', controlModel: '' };
    if (p.kind === 'anthropic') Object.assign(out[p.id], { version: '2023-06-01', maxTokens: 1024 });
    else out[p.id].chatPath = '/chat/completions';
  }
  return out;
}

function publicCatalog() {
  return PROVIDERS.map(({ id, name, tag, hue, keyless, keyOptional, keyHint, baseUrl, model, visionModel, controlModel, noVision, models, kind, account }) =>
    ({ id, name, tag, hue, keyless: !!keyless, keyOptional: !!keyOptional, keyHint: keyHint || '', baseUrl, model, visionModel: visionModel || '', controlModel: controlModel || '', noVision: !!noVision, models, kind: kind || 'openai', account: !!account }));
}

function visionModelFor(id, slot) {
  const p = byId(id);
  if (slot?.visionModel) return normalizeModelId(id, slot.visionModel);
  if (p?.noVision) return null;
  const raw = p?.visionModel || slot?.model || p?.model || null;
  return raw ? normalizeModelId(id, raw) : null;
}

function needsKey(id) { const p = byId(id); return !!p && !p.keyless && !p.keyOptional; }

function normalizeModelId(providerId, model) {
  const m = String(model || '').trim();
  if (!m) return '';
  if (providerId === 'gemini') return m.replace(/^models\//i, '');
  return m;
}

const providerCooldowns = new Map();

function markProviderError(id, err) {
  if (!id) return;
  const msg = String(err?.message || err || '');
  const isQuotaOrAuth = /out of credits|insufficient balance|exceeded.*quota|rejected your API key|suspended|402|401/i.test(msg);
  const ttl = isQuotaOrAuth ? 15 * 60 * 1000 : 60 * 1000;
  providerCooldowns.set(id, { until: Date.now() + ttl, reason: msg.slice(0, 160), hard: isQuotaOrAuth });
  try { recordProviderUsage(id, { ok: false }); } catch {}
}

function clearProviderError(id) {
  if (id) providerCooldowns.delete(id);
}

function isProviderCoolingDown(id) {
  const entry = providerCooldowns.get(id);
  if (!entry) return false;
  if (Date.now() > entry.until) {
    providerCooldowns.delete(id);
    return false;
  }
  return true;
}

function configuredProviders(cfg = {}) {
  const api = cfg?.api || {};
  const ollamaOk = cfg?.ollamaIncluded !== false && cfg?.ollamaInstalled !== false;
  const primaryId = (api.provider && api.provider !== 'dynamic') ? api.provider : (ollamaOk ? 'local' : 'pipcloud');
  const result = [];
  const seen = new Set();

  const addIfReady = (id, forcePrimary = false) => {
    if (!id || id === 'dynamic' || seen.has(id)) return;
    if (id === 'local' && !ollamaOk) return;
    const p = byId(id);
    if (!p) return;
    const slot = api[id] || {};
    const hasKey = Boolean(String(slot.apiKey || '').trim());
    const hasCustomBase = Boolean(p.keyOptional && String(slot.baseUrl || '').trim());
    const isLocalReady = p.keyless && (forcePrimary || Boolean(slot.explicitlyEnabled));
    if (forcePrimary || hasKey || hasCustomBase || isLocalReady) {
      seen.add(id);
      result.push({
        id: p.id,
        name: p.name,
        model: normalizeModelId(p.id, slot.model || p.model || ''),
        controlModel: normalizeModelId(p.id, slot.controlModel || p.controlModel || ''),
        visionModel: normalizeModelId(p.id, slot.visionModel || p.visionModel || ''),
        hue: p.hue || '#4c8dff',
        isPrimary: id === primaryId,
        coolingDown: isProviderCoolingDown(p.id)
      });
    }
  };

  if (api.provider && api.provider !== 'dynamic') addIfReady(primaryId, true);
  for (const p of PROVIDERS) {
    if (p.id !== primaryId || api.provider === 'dynamic') addIfReady(p.id, false);
  }
  if (!result.length) addIfReady(ollamaOk ? 'local' : 'pipcloud', true);
  return result;
}

function evaluateTaskComplexity(text, opts = {}) {
  const raw = String(text || '').trim();
  const stepText = String(opts.stepTitle || '').trim();
  const combined = `${raw} ${stepText}`.trim().toLowerCase();

  let score = 35;
  const reasons = [];

  const HARD_PATTERNS = [
    { re: /\b(video\s*game|game\s*engine|platformer|rpg|arcade|shooter|tetris|snake\s*game|chess|playable\s*game|3d\s*game|canvas\s*game|phaser|three\.?js|webgl)\b/i, weight: 48, label: 'video game / interactive engine' },
    { re: /\b(website|web\s*app|webapp|landing\s*page|full[- ]?stack|frontend|backend|react|next\.?js|vue|svelte|tailwind|dashboard\s*app|portfolio\s*site|e-?commerce)\b/i, weight: 44, label: 'website / web application' },
    { re: /\b(build|create|develop|code|implement|architect|rewrite)\b[\s\S]{0,40}\b(app|application|system|compiler|interpreter|engine|clone|platform|server|database|gui|ui)\b/i, weight: 40, label: 'complex application build' },
    { re: /\b(extensive|comprehensive|architectural\s*audit|security\s*audit|deep\s*benchmark|multi[- ]?module|refactor\s*entire|full\s*rewrite|algorithm|neural\s*network|machine\s*learning)\b/i, weight: 34, label: 'deep engineering / architecture' }
  ];

  const EASY_PATTERNS = [
    { re: /\b([a-z0-9_-]+\.(?:txt|md)|txt\s*file|md\s*file|markdown\s*file|text\s*file|note\s*file)\b/i, weight: -26, label: 'simple .txt / .md text file' },
    { re: /\b(predictions?|man\s*utd|manchester\s*united|premier\s*league|match\s*score|lineup|standings|trivia|quiz|facts?|jokes?|poem|haiku|quote|checklist|to-?do\s*list|grocery|recipe)\b/i, weight: -24, label: 'predictions / trivia / list' },
    { re: /\b(statistics|stats|summary|recap|short\s*note|brief\s*overview|bullet\s*points|tldr|tl;dr|define|translate|spell|grammar|what\s+is|who\s+is|when\s+is)\b/i, weight: -18, label: 'statistics summary / quick lookup' },
    { re: /^(?:hi|hey|hello|yo|good\s*(?:morning|afternoon|evening)|thanks|thank\s*you|how\s*are\s*you|what\s*can\s*you\s*do)\b/i, weight: -30, label: 'casual greeting' }
  ];

  const MEDIUM_PATTERNS = [
    { re: /\b(compare|research|analyze|script|python|powershell|bash|csv|json|regex|debug|fix\s*bug|open\s+notepad|open\s+calculator|click|type)\b/i, weight: 14, label: 'analysis / automation' }
  ];

  let matchedHard = false;
  for (const p of HARD_PATTERNS) {
    if (p.re.test(combined)) {
      score += p.weight;
      reasons.push(p.label);
      matchedHard = true;
    }
  }
  for (const p of EASY_PATTERNS) {
    if (p.re.test(combined)) {
      score += matchedHard ? Math.round(p.weight * 0.25) : p.weight;
      if (!matchedHard) reasons.push(p.label);
    }
  }
  for (const p of MEDIUM_PATTERNS) {
    if (p.re.test(combined) && !matchedHard) {
      score += p.weight;
      reasons.push(p.label);
    }
  }

  if (raw.length > 500) score += 15;
  else if (raw.length < 75 && !matchedHard) score -= 10;

  if (Array.isArray(opts.plan) && opts.plan.length >= 4 && ! EASY_PATTERNS[0].re.test(combined)) {
    score += 12;
  }

  score = Math.max(0, Math.min(100, score));
  const tier = score >= 62 ? 'hard' : score <= 32 ? 'easy' : 'medium';
  const reason = reasons[0] || (tier === 'hard' ? 'complex build / reasoning' : tier === 'easy' ? 'lightweight text / quick task' : 'standard task');
  return { tier, score, reason };
}

const PROVIDER_COST_PROFILE = {
  openrouter: { cost: 8,  capability: 58, easyRank: 1, mediumRank: 5, hardRank: 7, tierLabel: ' Economy' },
  groq:       { cost: 12, capability: 72, easyRank: 2, mediumRank: 3, hardRank: 6, tierLabel: 'Fast & Cheap' },
  local:      { cost: 0,  capability: 52, easyRank: 3, mediumRank: 8, hardRank: 8, tierLabel: 'Local Free' },
  gemini:     { cost: 18, capability: 78, easyRank: 3, mediumRank: 2, hardRank: 5, tierLabel: 'Flash Value' },
  deepseek:   { cost: 28, capability: 88, easyRank: 4, mediumRank: 1, hardRank: 3, tierLabel: 'Deep Reasoner' },
  qwen:       { cost: 24, capability: 76, easyRank: 4, mediumRank: 4, hardRank: 6, tierLabel: 'Balanced' },
  kimi:       { cost: 32, capability: 80, easyRank: 5, mediumRank: 4, hardRank: 5, tierLabel: 'Long Context' },
  mistral:    { cost: 35, capability: 78, easyRank: 5, mediumRank: 4, hardRank: 5, tierLabel: 'Balanced' },
  openai:     { cost: 78, capability: 94, easyRank: 7, mediumRank: 2, hardRank: 2, tierLabel: 'Frontier' },
  xai:        { cost: 82, capability: 92, easyRank: 8, mediumRank: 3, hardRank: 3, tierLabel: 'Frontier' },
  anthropic:  { cost: 92, capability: 98, easyRank: 9, mediumRank: 4, hardRank: 1, tierLabel: 'Frontier Pro' },
  custom:     { cost: 40, capability: 75, easyRank: 6, mediumRank: 5, hardRank: 5, tierLabel: 'Custom' }
};

function scoreProviderForTier(prov, tier) {
  const base = PROVIDER_COST_PROFILE[prov.id] || PROVIDER_COST_PROFILE.custom;
  const m = String(prov.model || '').toLowerCase();
  let rank = tier === 'easy' ? base.easyRank : tier === 'hard' ? base.hardRank : base.mediumRank;

  const isLiteModel = /\b(free|lite|mini|flash|haiku|turbo|20b|8b|7b|small)\b/.test(m);
  const isFrontierModel = /\b(opus|sonnet-5|gpt-4\.1|gpt-5|grok-4|deepseek-v4|pro|reasoner|o1|o3|o4|large)\b/.test(m);

  if (tier === 'easy') {
    if (isLiteModel) rank -= 1.5;
    if (isFrontierModel && prov.id !== 'groq') rank += 1.5;
  } else if (tier === 'hard') {
    if (isFrontierModel) rank -= 1.5;
    if (isLiteModel) rank += 2.0;
  } else {
    if (isLiteModel && /\bfree\b/.test(m)) rank += 1.0;
  }

  if (prov.coolingDown || isProviderCoolingDown(prov.id)) rank += 50;

  return rank;
}

function rankProvidersForTier(cfg = {}, tier = 'medium', { excludeIds = [], onlyCloudOrExplicit = true } = {}) {
  const excluded = new Set(excludeIds);
  let candidates = configuredProviders(cfg).filter((p) => !excluded.has(p.id));
  if (onlyCloudOrExplicit && candidates.length > 1) {
    const nonImplicitLocal = candidates.filter((p) => p.id !== 'local' || cfg?.api?.local?.explicitlyEnabled || cfg?.api?.provider === 'local');
    if (nonImplicitLocal.length) candidates = nonImplicitLocal;
  }
  return [...candidates].sort((a, b) => scoreProviderForTier(a, tier) - scoreProviderForTier(b, tier));
}

function isDynamicMode(cfg = {}) {
  const api = cfg?.api || {};
  return api.routingMode === 'dynamic' || api.provider === 'dynamic';
}

function selectProviderForTask(cfg = {}, text = '', opts = {}) {
  const complexity = evaluateTaskComplexity(text, opts);
  const dynamic = Boolean(opts.forceDynamic || isDynamicMode(cfg));
  const ranked = rankProvidersForTier(cfg, complexity.tier, { excludeIds: opts.excludeIds || [] });

  if (!dynamic) {
    const chosenId = cfg?.api?.provider && cfg.api.provider !== 'dynamic' ? cfg.api.provider : (ranked[0]?.id || 'local');
    const chosen = configuredProviders(cfg).find((p) => p.id === chosenId) || ranked[0] || {
      id: chosenId,
      name: byId(chosenId)?.name || chosenId,
      model: normalizeModelId(chosenId, cfg?.api?.[chosenId]?.model || byId(chosenId)?.model || '')
    };
    return {
      ...chosen,
      dynamic: false,
      tier: complexity.tier,
      score: complexity.score,
      reason: complexity.reason,
      fallbacks: ranked.filter((p) => p.id !== chosen.id)
    };
  }

  const best = ranked[0] || configuredProviders(cfg)[0] || { id: 'local', name: 'Ollama', model: 'qwen2.5vl:7b' };
  let model = best.model;
  if (best.id === 'gemini' && (!model || /^gemini-3\.[58]-flash$/i.test(model)) && complexity.tier === 'easy') {
    model = 'gemini-3.5-flash-lite';
  }
  return {
    ...best,
    model,
    dynamic: true,
    tier: complexity.tier,
    score: complexity.score,
    reason: complexity.reason,
    fallbacks: ranked.filter((p) => p.id !== best.id)
  };
}

async function listModels(id, slot) {
  const p = byId(id); if (!p) throw new Error('Unknown provider.');
  const base = String(slot?.baseUrl || p.baseUrl || '').replace(/\/+$/, '');
  if (!base) throw new Error('Set a base URL first.');
  if (needsKey(id) && !slot?.apiKey) throw new Error('Add your API key first, then fetch models.');
  const headers = {};
  let url = base + '/models';
  if (p.kind === 'anthropic') { url = base + '/v1/models'; headers['x-api-key'] = slot.apiKey; headers['anthropic-version'] = slot.version || '2023-06-01'; }
  else if (slot?.apiKey) headers.Authorization = `Bearer ${slot.apiKey}`;
  let res;
  try { res = await fetch(url, { headers, signal: AbortSignal.timeout(8000) }); }
  catch { throw new Error(id === 'local' ? "Can't reach Ollama. Is it running?" : `Can't reach ${p.name}.`); }
  if (!res.ok) throw new Error(`${p.name} returned ${res.status}.`);
  const json = await res.json().catch(() => ({}));
  const ids = (json.data || json.models || []).map((m) => normalizeModelId(id, m.id || m.name)).filter(Boolean);
  return [...new Set(ids)].sort();
}

let usageFile = null;
let usageData = {};
let usageListeners = [];
let usageSaveTimer = null;

function initUsageStore(userDataDir) {
  if (!userDataDir) return;
  try {
    const fs = require('node:fs');
    const path = require('node:path');
    usageFile = path.join(userDataDir, 'ai-usage.json');
    if (fs.existsSync(usageFile)) {
      const parsed = JSON.parse(fs.readFileSync(usageFile, 'utf8'));
      if (parsed && typeof parsed === 'object') usageData = parsed;
    }
  } catch {}
}

function saveUsageSoon() {
  if (!usageFile) return;
  clearTimeout(usageSaveTimer);
  usageSaveTimer = setTimeout(() => {
    try {
      const fs = require('node:fs');
      const path = require('node:path');
      fs.mkdirSync(path.dirname(usageFile), { recursive: true });
      fs.writeFileSync(usageFile, JSON.stringify(usageData, null, 2), 'utf8');
    } catch {}
  }, 300);
  usageSaveTimer.unref?.();
}

function estimateMessageChars(messages = []) {
  let chars = 0;
  for (const m of Array.isArray(messages) ? messages : []) {
    if (typeof m?.content === 'string') chars += m.content.length;
    else if (Array.isArray(m?.content)) {
      for (const part of m.content) {
        if (typeof part?.text === 'string') chars += part.text.length;
        else if (part?.type === 'image_url' || part?.type === 'image') chars += 1200;
      }
    }
  }
  return chars;
}

function recordProviderUsage(providerId, { model = '', messages = null, inputChars = 0, outputChars = 0, inputTokens, outputTokens, ok = true } = {}) {
  const id = String(providerId || 'local');
  const prev = usageData[id] || { requests: 0, inputTokens: 0, outputTokens: 0, totalTokens: 0, errors: 0, lastModel: '', lastUsedAt: 0 };
  const inChars = inputChars || (messages ? estimateMessageChars(messages) : 0);
  const inTok = typeof inputTokens === 'number' ? inputTokens : Math.max(1, Math.round(inChars / 4));
  const outTok = typeof outputTokens === 'number' ? outputTokens : Math.max(0, Math.round(outputChars / 4));
  const next = {
    requests: (prev.requests || 0) + (ok ? 1 : 0),
    inputTokens: (prev.inputTokens || 0) + (ok ? inTok : 0),
    outputTokens: (prev.outputTokens || 0) + (ok ? outTok : 0),
    totalTokens: (prev.totalTokens || 0) + (ok ? (inTok + outTok) : 0),
    errors: (prev.errors || 0) + (ok ? 0 : 1),
    lastModel: model || prev.lastModel || byId(id)?.model || '',
    lastUsedAt: Date.now()
  };
  usageData[id] = next;
  saveUsageSoon();
  const snapshot = getProviderUsage();
  for (const fn of usageListeners) {
    try { fn(snapshot); } catch {}
  }
  return next;
}

function getProviderUsage() {
  const providers = {};
  let totalRequests = 0;
  let totalTokens = 0;
  for (const p of PROVIDERS) {
    const row = usageData[p.id] || { requests: 0, inputTokens: 0, outputTokens: 0, totalTokens: 0, errors: 0, lastModel: p.model || '', lastUsedAt: 0 };
    providers[p.id] = {
      id: p.id,
      name: p.name,
      hue: p.hue,
      requests: row.requests || 0,
      inputTokens: row.inputTokens || 0,
      outputTokens: row.outputTokens || 0,
      totalTokens: row.totalTokens || 0,
      errors: row.errors || 0,
      lastModel: row.lastModel || p.model || '',
      lastUsedAt: row.lastUsedAt || 0
    };
    totalRequests += providers[p.id].requests;
    totalTokens += providers[p.id].totalTokens;
  }
  return { providers, totals: { requests: totalRequests, totalTokens } };
}

function resetProviderUsage() {
  usageData = {};
  saveUsageSoon();
  const snapshot = getProviderUsage();
  for (const fn of usageListeners) {
    try { fn(snapshot); } catch {}
  }
  return snapshot;
}

function onUsageUpdated(fn) {
  if (typeof fn === 'function') usageListeners.push(fn);
}

module.exports = {
  PROVIDERS, byId, providerDefaults, publicCatalog, needsKey, normalizeModelId,
  configuredProviders, evaluateTaskComplexity, rankProvidersForTier, selectProviderForTask,
  isDynamicMode, markProviderError, clearProviderError, isProviderCoolingDown,
  listModels, visionModelFor,
  initUsageStore, recordProviderUsage, getProviderUsage, resetProviderUsage, onUsageUpdated
};
