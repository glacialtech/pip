'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const http = require('node:http');
const { fetchAudioCatalog } = require('../src/main/audio-catalog');
test('speech discovery preserves /v1 once and returns model/voice choices without tokens', async () => {
  const requests = [];
  const server = http.createServer((req, res) => {
    requests.push({ path: req.url, auth: req.headers.authorization });
    res.writeHead(200, { 'Content-Type': 'application/json' });
    res.end(JSON.stringify(req.url.includes('voices') ? { voices: [{ id: 'af_heart', name: 'Heart', language: 'English (US)', gender: 'Female' }, 'am_michael'] } : { data: [{ id: 'small.en', language: 'English' }, { id: 'large-v3', language: 'Multilingual' }] }));
  });
  await new Promise((resolve) => server.listen(0, '127.0.0.1', resolve));
  try {
    const url = 'http://127.0.0.1:' + server.address().port;
    const cfg = { stt: { baseUrl: url, apiKey: 'private-token' }, tts: { baseUrl: url + '/v1' }, manageWhisper: false, manageTts: false };
    const models = await fetchAudioCatalog(cfg, 'stt'); assert.equal(models.length, 2); assert.equal(models[1].id, 'large-v3');
    const voices = await fetchAudioCatalog(cfg, 'tts', {}, true); assert.equal(voices[0].label, 'Heart'); assert.equal(voices[1].id, 'am_michael');
    assert.deepEqual(requests.map((r) => r.path), ['/v1/models', '/v1/audio/voices']); assert.equal(requests[0].auth, 'Bearer private-token');
    assert.ok(!JSON.stringify(models).includes('private-token'));
  } finally { server.closeAllConnections(); await new Promise((resolve) => server.close(resolve)); }
});
test('speech discovery reports unsupported catalogues rather than inventing choices', async () => {
  const server = http.createServer((_req, res) => { res.writeHead(404); res.end(); });
  await new Promise((resolve) => server.listen(0, '127.0.0.1', resolve));
  try { await assert.rejects(fetchAudioCatalog({ stt: { baseUrl: 'http://127.0.0.1:' + server.address().port }, manageWhisper: false }, 'stt'), /does not expose the catalogue/); }
  finally { server.closeAllConnections(); await new Promise((resolve) => server.close(resolve)); }
});
