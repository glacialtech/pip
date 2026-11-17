// Chat with native tool calling. Streams the model's words through onDelta and
// collects its tool calls -> { text, calls: [{ id, name, args }] }. Messages use the
// OpenAI shape (assistant.tool_calls + role:"tool" results); converted for Claude.
// Throws an error with code 'NO_TOOLS' when the provider/model doesn't do tools,
// so the caller can fall back to ```pip-pc``` text blocks.
'use strict';
const { byId, needsKey, normalizeModelId, markProviderError, clearProviderError, recordProviderUsage } = require('./providers');
const { openaiTools, anthropicTools, openaiAgentTools, anthropicAgentTools } = require('./tool-defs');

const joinUrl = (base, p) => base.replace(/\/+$/, '') + '/' + String(p || '').replace(/^\/+/, '');
const noTools = (msg) => Object.assign(new Error(msg), { code: 'NO_TOOLS' });

function httpError(provider, status, detail, model) {
  const name = byId(provider)?.name || provider;
  if (/tool|function/i.test(detail) && /support|not allowed|unknown|invalid/i.test(detail) && status >= 400 && status < 500) return noTools(`${name} ${model} doesn't support tools`);
  let err;
  if ((status === 429 || status === 402 || status === 403) && /quota|credit|billing|balance|suspended|insufficient/i.test(detail)) err = new Error(`Your ${name} account is out of credits. Add credits with the provider, or pick another model in Settings → Model.`);
  else if (status === 401) err = new Error(`${name} rejected your API key. Paste it again in Settings → Model.`);
  else err = new Error(`Your model API returned ${status}. ${detail}`);
  markProviderError?.(provider, err);
  return err;
}

async function* sse(body) {
  const reader = body.getReader(), decoder = new TextDecoder(); let buffer = '';
  for (;;) {
    const { value, done } = await reader.read(); if (done) break;
    buffer += decoder.decode(value, { stream: true });
    const lines = buffer.split('\n'); buffer = lines.pop() || '';
    for (const line of lines) {
      const t = line.trim(); if (!t.startsWith('data:')) continue;
      const payload = t.slice(5).trim(); if (payload === '[DONE]') return;
      try { yield JSON.parse(payload); } catch { /* partial frame */ }
    }
  }
}
const parseArgs = (raw) => { try { return raw ? JSON.parse(raw) : {}; } catch { return { _raw: String(raw).slice(0, 2000) }; } };

async function openaiTurn({ p, provider, messages, onDelta, signal, model, toolSet }) {
  const headers = { 'Content-Type': 'application/json' };
  if (p.apiKey) headers.Authorization = `Bearer ${p.apiKey}`;
  const rawModel = model || p.model || byId(provider)?.model;
  let useModel = normalizeModelId ? normalizeModelId(provider, rawModel) : rawModel;
  const tools = toolSet === 'agent' ? openaiAgentTools() : openaiTools();
  const endpoint = joinUrl(p.baseUrl, p.chatPath || '/chat/completions');
  let res = await fetch(endpoint, {
    method: 'POST', signal, headers,
    body: JSON.stringify({ model: useModel, stream: true, messages, tools, tool_choice: 'auto', parallel_tool_calls: true })
  }).catch((err) => {
    markProviderError?.(provider, err);
    throw provider === 'local' ? new Error("Can't reach your local model. Is Ollama running?") : err;
  });
  if (provider === 'gemini' && !res.ok && (res.status === 429 || res.status === 503 || res.status === 404) && useModel !== 'gemini-3.5-flash-lite') {
    useModel = 'gemini-3.5-flash-lite';
    res = await fetch(endpoint, {
      method: 'POST', signal, headers,
      body: JSON.stringify({ model: useModel, stream: true, messages, tools, tool_choice: 'auto', parallel_tool_calls: true })
    }).catch((err) => { throw err; });
  }
  if (!res.ok || !res.body) throw httpError(provider, res.status, (await res.text().catch(() => '')).slice(0, 400), useModel);
  clearProviderError?.(provider);
  let text = ''; const acc = [];
  for await (const json of sse(res.body)) {
    const d = json.choices?.[0]?.delta || {};
    if (d.content) { text += d.content; onDelta?.(d.content); }
    for (const tc of d.tool_calls || []) {
      const slot = acc[tc.index ?? acc.length] ||= { id: '', name: '', raw: '' };
      if (tc.id) slot.id = tc.id; if (tc.function?.name) slot.name += tc.function.name; if (tc.function?.arguments) slot.raw += tc.function.arguments;
    }
  }
  const calls = acc.filter((c) => c.name).map((c, i) => ({ id: c.id || `call_${Date.now()}_${i}`, name: c.name, args: parseArgs(c.raw) }));
  recordProviderUsage?.(provider, { model: useModel, messages, outputChars: text.length + JSON.stringify(calls).length, ok: true });
  return { text, calls };
}

// OpenAI-shaped history -> Claude messages (tool_use / tool_result blocks, merged turns).
function toClaude(messages, toAnthropicContent) {
  const out = [];
  const push = (role, blocks) => { const last = out[out.length - 1]; if (last && last.role === role) last.content.push(...blocks); else out.push({ role, content: blocks }); };
  const blocks = (content) => { const c = toAnthropicContent(content); return typeof c === 'string' ? (c ? [{ type: 'text', text: c }] : []) : c; };
  for (const m of messages) {
    if (m.role === 'system') continue;
    if (m.role === 'tool') { push('user', [{ type: 'tool_result', tool_use_id: m.tool_call_id, content: String(m.content || '') }]); continue; }
    if (m.role === 'assistant' && m.tool_calls?.length) {
      push('assistant', [...blocks(m.content || ''), ...m.tool_calls.map((tc) => ({ type: 'tool_use', id: tc.id, name: tc.function.name, input: parseArgs(tc.function.arguments) }))]);
      continue;
    }
    const b = blocks(m.content); if (b.length) push(m.role === 'assistant' ? 'assistant' : 'user', b);
  }
  return out;
}

async function claudeTurn({ p, messages, onDelta, signal, model, toAnthropicContent, toolSet }) {
  const system = messages.filter((m) => m.role === 'system').map((m) => m.content).join('\n\n');
  const tools = toolSet === 'agent' ? anthropicAgentTools() : anthropicTools();
  const res = await fetch(joinUrl(p.baseUrl || 'https://api.anthropic.com', '/v1/messages'), {
    method: 'POST', signal,
    headers: { 'Content-Type': 'application/json', 'x-api-key': p.apiKey, 'anthropic-version': p.version || '2023-06-01' },
    body: JSON.stringify({ model: model || p.model || 'claude-sonnet-5-5', max_tokens: Math.max(p.maxTokens || 1024, 2048), stream: true, tools, ...(system ? { system } : {}), messages: toClaude(messages, toAnthropicContent) })
  });
  if (!res.ok || !res.body) throw httpError('anthropic', res.status, (await res.text().catch(() => '')).slice(0, 400), model || p.model);
  clearProviderError?.('anthropic');
  let text = ''; const blocks = {};
  for await (const ev of sse(res.body)) {
    if (ev.type === 'content_block_start' && ev.content_block?.type === 'tool_use') blocks[ev.index] = { id: ev.content_block.id, name: ev.content_block.name, raw: '' };
    else if (ev.type === 'content_block_delta' && ev.delta?.type === 'text_delta') { text += ev.delta.text; onDelta?.(ev.delta.text); }
    else if (ev.type === 'content_block_delta' && ev.delta?.type === 'input_json_delta' && blocks[ev.index]) blocks[ev.index].raw += ev.delta.partial_json;
  }
  const calls = Object.values(blocks).map((b) => ({ id: b.id, name: b.name, args: parseArgs(b.raw) }));
  recordProviderUsage?.('anthropic', { model: model || p.model || 'claude-sonnet-5-5', messages, outputChars: text.length + JSON.stringify(calls).length, ok: true });
  return { text, calls };
}

async function chatTools({ cfg, messages, onDelta, signal, model, provider: providerOverride, toAnthropicContent, toolSet = 'chat' }) {
  const provider = (providerOverride && byId(providerOverride)) ? providerOverride : (cfg.api?.provider && cfg.api.provider !== 'dynamic' ? cfg.api.provider : 'local');
  const p = { ...(cfg.api?.[provider] || {}) };
  if (!p.baseUrl) p.baseUrl = byId(provider)?.baseUrl || '';
  if (!p.baseUrl || (needsKey(provider) && !p.apiKey)) throw noTools('No model is configured for tools');
  const rawModel = model || (providerOverride && providerOverride !== cfg.api?.provider ? (p.model || byId(provider)?.model) : model);
  const useModel = normalizeModelId ? normalizeModelId(provider, rawModel) : rawModel;
  if (byId(provider)?.kind === 'anthropic') return claudeTurn({ p, messages, onDelta, signal, model: useModel, toAnthropicContent, toolSet });
  return openaiTurn({ p, provider, messages, onDelta, signal, model: useModel, toolSet });
}

// Our call -> the executor's {tool, ...args} shape, and back into history messages.
const toExecCall = (c) => ({ tool: c.name, ...(c.args && typeof c.args === 'object' ? c.args : {}) });
const assistantMessage = (text, calls) => ({ role: 'assistant', content: text || '', tool_calls: calls.map((c) => ({ id: c.id, type: 'function', function: { name: c.name, arguments: JSON.stringify(c.args || {}) } })) });
const toolMessage = (id, content) => ({ role: 'tool', tool_call_id: id, content: String(content).slice(0, 16000) });

module.exports = { chatTools, toExecCall, assistantMessage, toolMessage, toClaude };
