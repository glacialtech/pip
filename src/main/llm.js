// LLM + STT clients. Calls ONLY the provider you pick and configure (OpenAI-
// compatible, or Anthropic/Claude). No key set -> a local demo reply, so the app
// is usable out of the box and never silently uses someone else's server.
'use strict';
const { ensureAudioReady, transcriptionEndpoint } = require('./audio-services');
const { byId, needsKey, normalizeModelId, markProviderError, clearProviderError, recordProviderUsage } = require('./providers');

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const joinUrl = (base, path) => !base ? '' : base.replace(/\/+$/, '') + '/' + String(path || '').replace(/^\/+/, '');

// messages come in as [{role:'system'|'user'|'assistant', content}]. Returns the
// full assistant text; onDelta(text) streams token chunks.
async function streamChat({ cfg, messages, onDelta, signal, model, provider: providerOverride }) {
  const api = cfg.api || {};
  const provider = (providerOverride && byId(providerOverride)) ? providerOverride : (api.provider && api.provider !== 'dynamic' ? api.provider : 'local');
  const p = { ...(api[provider] || {}) };
  if (!p.baseUrl) p.baseUrl = byId(provider)?.baseUrl || '';
  const rawModel = model || (providerOverride && providerOverride !== api.provider ? (p.model || byId(provider)?.model) : model);
  const useModel = normalizeModelId ? normalizeModelId(provider, rawModel) : rawModel;
  // Local (Ollama) needs only a base URL — no key. Cloud providers need a key.
  if (p.apiKey && !/^[\x21-\x7e]+$/.test(p.apiKey)) throw new Error(`Your saved ${byId(provider)?.name || provider} API key contains text that isn't part of a key. Open Settings → Model and paste the key again.`);
  if (!p.baseUrl || (needsKey(provider) && !p.apiKey)) return mockStream({ messages, onDelta, signal });
  if (byId(provider)?.kind === 'anthropic') return streamAnthropic({ p, messages, onDelta, signal, model: useModel });
  return streamOpenAI({ p, provider, messages, onDelta, signal, model: useModel });
}

// Pre-open the HTTPS connection to the chosen provider (and the local STT/TTS) so the
// first real request of a turn skips the cold DNS+TCP+TLS handshake. Fire-and-forget,
// rate-limited, errors ignored — this only warms the socket pool while the user talks.
let lastWarm = 0;
function warmConnections(cfg = {}) {
  const now = Date.now(); if (now - lastWarm < 2000) return; lastWarm = now;
  const hit = (url) => { if (!url) return; try { fetch(url, { method: 'GET', keepalive: true, signal: AbortSignal.timeout(2500) }).catch(() => {}); } catch { /* ignore */ } };
  try {
    const api = cfg.api || {}, provider = api.provider || 'local';
    const base = (api[provider] || {}).baseUrl || byId(provider)?.baseUrl || '';
    if (base) { try { hit(new URL(base).origin); } catch { /* bad url */ } }
    const stt = cfg.stt || {}; if (stt.mode === 'api' && stt.baseUrl) { try { hit(new URL('/health', stt.baseUrl).href); } catch { /* ignore */ } }
    const tts = cfg.tts || {}; if (tts.mode === 'api' && tts.baseUrl) { try { hit(new URL('/health', tts.baseUrl).href); } catch { /* ignore */ } }
  } catch { /* best effort */ }
}

async function streamOpenAI({ p, provider, messages, onDelta, signal, model }) {
  const headers = { 'Content-Type': 'application/json' };
  if (p.apiKey) headers.Authorization = `Bearer ${p.apiKey}`;    // local/Ollama needs none
  const rawModel = model || p.model || byId(provider)?.model || 'gpt-4o-mini';
  let useModel = (normalizeModelId ? normalizeModelId(provider, rawModel) : rawModel) || 'gpt-4o-mini';
  const endpoint = joinUrl(p.baseUrl, p.chatPath || '/chat/completions');
  let res;
  try {
    res = await fetch(endpoint, {
      method: 'POST', signal, headers,
      body: JSON.stringify({ model: useModel, stream: true, messages })
    });
    if (provider === 'gemini' && !res.ok && (res.status === 429 || res.status === 503 || res.status === 404) && useModel !== 'gemini-3.5-flash-lite') {
      useModel = 'gemini-3.5-flash-lite';
      res = await fetch(endpoint, {
        method: 'POST', signal, headers,
        body: JSON.stringify({ model: useModel, stream: true, messages })
      });
    }
  } catch (err) {
    if (provider === 'local') throw new Error("Can't reach your local model. Is Ollama running? Install it from ollama.com, then run: ollama pull llama3.2");
    markProviderError?.(provider, err);
    throw err;
  }
  if (!res.ok || !res.body) {
    const detail = (await res.text().catch(() => '')).slice(0, 300);
    if (provider === 'local' && res.status === 404) throw new Error(`Ollama is up but the model "${useModel}" isn't pulled. Run: ollama pull ${useModel}`);
    let err;
    if ((res.status === 429 || res.status === 402 || res.status === 403) && /quota|credit|billing|balance|suspended|insufficient/i.test(detail)) {
      err = new Error(`Your ${byId(provider)?.name || provider} account is out of credits. Add credits with the provider, or pick another model in Settings → Model.`);
    } else if (res.status === 401) {
      err = new Error(`${byId(provider)?.name || provider} rejected your API key. Paste it again in Settings → Model.`);
    } else {
      err = new Error(`Your model API returned ${res.status}. ${detail}`);
    }
    markProviderError?.(provider, err);
    throw err;
  }
  clearProviderError?.(provider);
  const out = await readSSE(res.body, (json) => json.choices?.[0]?.delta?.content ?? '', onDelta);
  recordProviderUsage?.(provider, { model: useModel, messages, outputChars: String(out || '').length, ok: true });
  return out;
}

// Convert our message content (string, or [{type:'text'...},{type:'image_url'...}])
// into Anthropic content blocks.
function toAnthropicContent(content) {
  if (typeof content === 'string') return content;
  if (!Array.isArray(content)) return String(content ?? '');
  return content.map((part) => {
    if (part.type === 'text') return { type: 'text', text: part.text || '' };
    if (part.type === 'image_url') {
      const url = (part.image_url && part.image_url.url) || '';
      const m = /^data:(.+?);base64,(.*)$/s.exec(url);
      if (m) return { type: 'image', source: { type: 'base64', media_type: m[1], data: m[2] } };
      return { type: 'text', text: '[image]' };
    }
    return { type: 'text', text: '' };
  });
}

async function streamAnthropic({ p, messages, onDelta, signal, model }) {
  const system = messages.filter((m) => m.role === 'system').map((m) => m.content).join('\n\n');
  const convo = messages.filter((m) => m.role !== 'system').map((m) => ({ role: m.role, content: toAnthropicContent(m.content) }));
  const res = await fetch(joinUrl(p.baseUrl || 'https://api.anthropic.com', '/v1/messages'), {
    method: 'POST', signal,
    headers: {
      'Content-Type': 'application/json',
      'x-api-key': p.apiKey,
      'anthropic-version': p.version || '2023-06-01'
    },
    body: JSON.stringify({
      model: model || p.model || 'claude-sonnet-5-5',
      max_tokens: p.maxTokens || 1024,
      stream: true,
      ...(system ? { system } : {}),
      messages: convo
    })
  });
  if (!res.ok || !res.body) {
    const detail = (await res.text().catch(() => '')).slice(0, 300);
    let err;
    if (/credit balance|billing|quota|insufficient|suspended/i.test(detail)) err = new Error('Your Claude account is out of credits. Add credits at console.anthropic.com, or pick another model in Settings → Model.');
    else if (res.status === 401) err = new Error('Claude rejected your API key. Paste it again in Settings → Model.');
    else err = new Error(`Claude API returned ${res.status}. ${detail}`);
    markProviderError?.('anthropic', err);
    throw err;
  }
  clearProviderError?.('anthropic');
  const useModel = model || p.model || 'claude-sonnet-5-5';
  const out = await readSSE(res.body, (json) => (json.type === 'content_block_delta' && json.delta?.type === 'text_delta') ? json.delta.text : '', onDelta);
  recordProviderUsage?.('anthropic', { model: useModel, messages, outputChars: String(out || '').length, ok: true });
  return out;
}

// Shared SSE reader. `pick(json)` returns the text chunk for one data frame.
async function readSSE(body, pick, onDelta) {
  const reader = body.getReader();
  const decoder = new TextDecoder();
  let buffer = '', full = '';
  for (;;) {
    const { value, done } = await reader.read();
    if (done) break;
    buffer += decoder.decode(value, { stream: true });
    const lines = buffer.split('\n');
    buffer = lines.pop() || '';
    for (const line of lines) {
      const t = line.trim();
      if (!t.startsWith('data:')) continue;
      const payload = t.slice(5).trim();
      if (payload === '[DONE]') return full;
      try {
        const piece = pick(JSON.parse(payload)) || '';
        if (piece) { full += piece; onDelta?.(piece); }
      } catch { /* partial frame */ }
    }
  }
  return full;
}

function textOf(content) {
  if (typeof content === 'string') return content;
  if (Array.isArray(content)) return content.filter((p) => p.type === 'text').map((p) => p.text).join(' ');
  return String(content ?? '');
}
async function mockStream({ messages, onDelta, signal }) {
  const lastUser = [...(messages || [])].reverse().find((m) => m.role === 'user');
  const q = textOf(lastUser?.content).trim();
  const reply = `Hey. I'm running in demo mode right now, so this reply is canned. ` +
    `Open Settings → Model and add a key for your provider (or pick Ollama) and I'll actually think. ` +
    (q ? `You said: "${q.slice(0, 160)}".` : `Try saying or typing something.`);
  let full = '';
  for (const word of reply.split(' ')) {
    if (signal?.aborted) break;
    const chunk = (full ? ' ' : '') + word; full += chunk; onDelta?.(chunk); await sleep(26);
  }
  return full;
}

// Transcribe audio through YOUR configured STT endpoint (OpenAI-compatible
// multipart; a local Whisper server works too). Web-speech is handled in renderer.
async function transcribe({ cfg, audioBuffer, mime, prompt }) {
  const stt = cfg.stt || {};
  if (stt.mode !== 'api') throw new Error('STT "api" mode is not configured.');
  if (!stt.baseUrl) stt.baseUrl = 'http://127.0.0.1:8123'; // blank = the local Whisper Pip runs
  const endpoint = transcriptionEndpoint(stt, cfg.manageWhisper !== false);
  await ensureAudioReady('stt', { ...cfg, stt: { ...stt, baseUrl: endpoint.baseUrl, transcribePath: endpoint.transcribePath } });
  if (!audioBuffer || audioBuffer.byteLength < 100) throw new Error('No microphone audio was recorded. Hold the microphone button while speaking, then stop.');
  const form = new FormData();
  const ext = (mime && mime.includes('wav')) ? 'wav' : 'webm';
  form.append('file', new Blob([audioBuffer], { type: mime || 'audio/webm' }), `audio.${ext}`);
  form.append('model', stt.model || 'whisper-1');
  if (stt.language) form.append('language', String(stt.language).slice(0, 5));
  if (prompt) form.append('prompt', String(prompt).slice(0, 800)); // vocabulary hint (app names)
  const headers = {};
  if (stt.apiKey) headers.Authorization = `Bearer ${stt.apiKey}`;
  let res;
  try {
    res = await fetch(endpoint.url, { method: 'POST', headers, body: form, signal: AbortSignal.timeout(120000) });
  } catch (err) {
    throw new Error(err.name === 'TimeoutError' ? 'Transcription took too long. Try a shorter recording.' : 'Cannot reach the transcriber. Check the voice status and STT URL in Settings.');
  }
  if (!res.ok) {
    const detail = await res.json().catch(() => ({}));
    const message = typeof detail.error === 'string' ? detail.error : detail.error?.message || detail.message || '';
    if (res.status === 404) throw new Error(`Transcription route not found at ${new URL(endpoint.url).origin}${new URL(endpoint.url).pathname}. Local Whisper uses /v1/audio/transcriptions. Check Settings → Transcription.`);
    throw new Error(`Transcription failed (${res.status}). ${message}`.trim());
  }
  const json = await res.json().catch(() => ({}));
  return json.text || '';
}

// Neural TTS through an OpenAI-compatible /v1/audio/speech endpoint (OpenAI's tts-1,
// or a local Piper server). Returns audio bytes the renderer plays. A real human
// voice instead of the robotic built-in system speech.
async function speak({ cfg, text }) {
  const tts = cfg.tts || {};
  if (tts.mode !== 'api') throw new Error('TTS "api" mode is not configured.');
  if (!tts.baseUrl) tts.baseUrl = 'http://127.0.0.1:8124'; // blank = the local Kokoro voice Pip runs
  await ensureAudioReady('tts', cfg);
  const headers = { 'Content-Type': 'application/json' };
  if (tts.apiKey) headers.Authorization = `Bearer ${tts.apiKey}`;
  let res;
  try { res = await fetch(joinUrl(tts.baseUrl, tts.speechPath || '/v1/audio/speech'), {
    method: 'POST', headers,
    body: JSON.stringify({
      model: tts.model || 'tts-1',
      input: String(text || '').slice(0, 4000),
      voice: tts.voice || 'af_heart',
      response_format: 'wav', // wav plays everywhere and the local Kokoro voice only does wav/pcm
      speed: Math.max(0.5, Math.min(2, Number(cfg.voice?.rate) || 1))
    }), signal: AbortSignal.timeout(120000)
  }); } catch (err) {
    throw new Error(err.name === 'TimeoutError' ? 'The natural voice took too long to speak. Try a shorter reply.' : 'Cannot reach the natural voice. Check the voice status and TTS URL in Settings.');
  }
  if (!res.ok) throw new Error(`TTS endpoint returned ${res.status}. ${(await res.text().catch(() => '')).slice(0, 200)}`);
  const buf = Buffer.from(await res.arrayBuffer());
  if (!buf.byteLength) throw new Error('The voice service returned no audio.');
  const contentType = (res.headers.get('content-type') || '').split(';')[0].trim();
  return { data: buf.buffer.slice(buf.byteOffset, buf.byteOffset + buf.byteLength), mime: contentType.startsWith('audio/') ? contentType : 'audio/wav' };
}

module.exports = { streamChat, transcribe, speak, toAnthropicContent, warmConnections };
