'use strict';
const { ensureAudioReady, transcriptionEndpoint } = require('./audio-services');
async function fetchAudioCatalog(cfg, kind, slot = {}, voices = false) {
  if (!['stt', 'tts'].includes(kind)) throw new Error('Unknown speech service.');
  const selected = { ...(cfg[kind] || {}), ...slot, mode: 'api' };
  if (!selected.apiKey) selected.apiKey = cfg[kind]?.apiKey || '';
  if (!selected.baseUrl) selected.baseUrl = kind === 'stt' ? 'http://127.0.0.1:8123' : 'http://127.0.0.1:8124';
  let base = new URL(selected.baseUrl.trim());
  if (!['http:', 'https:'].includes(base.protocol)) throw new Error('Speech endpoint must use HTTP or HTTPS.');
  if (kind === 'stt') { const resolved = transcriptionEndpoint(selected, cfg.manageWhisper !== false); selected.baseUrl = resolved.baseUrl; base = new URL(resolved.baseUrl); }
  await ensureAudioReady(kind, { ...cfg, [kind]: selected });
  const prefix = base.pathname.replace(/\/(?:v1\/)?audio\/(?:transcriptions|speech)\/?$/, '').replace(/\/+$/, '');
  base.pathname = prefix + (prefix.endsWith('/v1') ? '' : '/v1') + (voices ? '/audio/voices' : '/models');
  const headers = { Accept: 'application/json' };
  if (selected.apiKey) headers.Authorization = 'Bearer ' + selected.apiKey;
  let response;
  try { response = await fetch(base, { headers, signal: AbortSignal.timeout(20000), redirect: 'error' }); }
  catch { throw new Error('Cannot fetch the speech catalogue. Check the endpoint and service status.'); }
  if (!response.ok) {
    if (response.status === 404) throw new Error('This speech server does not expose the catalogue yet. Restart Pip after updating its voice helpers; custom APIs may not support discovery.');
    throw new Error('Speech catalogue returned HTTP ' + response.status + '. Check the endpoint and API key.');
  }
  const json = await response.json(); const rows = voices ? (json.voices || json.data) : (json.data || json.models);
  if (!Array.isArray(rows)) throw new Error('The speech server returned an invalid catalogue.');
  return rows.slice(0, 500).map((item) => {
    if (typeof item === 'string') return { id: item, label: item };
    const id = String(item.id || item.voice_id || item.name || '').slice(0, 150);
    return { id, label: String(item.name || id), language: String(item.language || ''), gender: String(item.gender || ''), active: item.active === true };
  }).filter((item) => item.id);
}
module.exports = { fetchAudioCatalog };
