'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const http = require('node:http');
const fs = require('node:fs');
const path = require('node:path');
const os = require('node:os');
const { transcriptionEndpoint } = require('../src/main/audio-services');
const { ConfigStore } = require('../src/main/store');
const { transcribe } = require('../src/main/llm');

test('managed Whisper repairs legacy routes and accepts API bases or full endpoints', () => {
  for (const suffix of ['', '/', '/v1', '/audio/transcriptions', '/v1/audio/transcriptions']) {
    const result = transcriptionEndpoint({ baseUrl: 'http://127.0.0.1:8123' + suffix, transcribePath: '/audio/transcriptions' });
    assert.equal(result.url, 'http://127.0.0.1:8123/v1/audio/transcriptions');
    assert.equal(result.baseUrl, 'http://127.0.0.1:8123');
  }
});
test('remote and manually managed transcription endpoints retain custom routes', () => {
  assert.equal(transcriptionEndpoint({ baseUrl: 'https://api.example.test/v1', transcribePath: '/v1/audio/transcriptions' }).url, 'https://api.example.test/v1/audio/transcriptions');
  assert.equal(transcriptionEndpoint({ baseUrl: 'https://api.example.test/v1', transcribePath: '/audio/transcriptions' }).url, 'https://api.example.test/v1/audio/transcriptions');
  assert.equal(transcriptionEndpoint({ baseUrl: 'http://127.0.0.1:9000', transcribePath: '/audio/transcriptions' }, false).url, 'http://127.0.0.1:9000/audio/transcriptions');
  assert.equal(transcriptionEndpoint({ baseUrl: 'https://api.example.test/custom', transcribePath: '/recognize' }).url, 'https://api.example.test/custom/recognize');
  assert.equal(transcriptionEndpoint({ baseUrl: 'https://api.example.test/v1/audio/transcriptions?version=1' }).url, 'https://api.example.test/v1/audio/transcriptions?version=1');
});
test('saved legacy settings repair on load and cannot be reintroduced on save', () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'pip-stt-route-'));
  try {
    fs.writeFileSync(path.join(dir, 'config.json'), JSON.stringify({ configVersion: 2, stt: { mode: 'api', baseUrl: 'http://127.0.0.1:8123', transcribePath: '/audio/transcriptions' } }));
    const store = new ConfigStore(dir);
    assert.equal(store.raw().stt.transcribePath, '/v1/audio/transcriptions');
    store.set({ stt: { baseUrl: 'http://127.0.0.1:8123/v1', transcribePath: '/audio/transcriptions' } });
    const saved = JSON.parse(fs.readFileSync(store.file));
    assert.equal(saved.stt.baseUrl, 'http://127.0.0.1:8123');
    assert.equal(saved.stt.transcribePath, '/v1/audio/transcriptions');
  } finally { fs.rmSync(dir, { recursive: true, force: true }); }
});
test('real multipart client posts legacy configuration to the canonical route', async () => {
  let route, body = '';
  const server = http.createServer(async (req, res) => { route = req.url; for await (const data of req) body += data; res.writeHead(route === '/v1/audio/transcriptions' ? 200 : 404, { 'Content-Type': 'application/json' }); res.end(JSON.stringify({ text: 'Whisper route is working.' })); });
  await new Promise((resolve) => server.listen(0, '127.0.0.1', resolve));
  try {
    const text = await transcribe({ cfg: { stt: { mode: 'api', baseUrl: 'http://127.0.0.1:' + server.address().port, transcribePath: '/audio/transcriptions' } }, audioBuffer: Buffer.alloc(128), mime: 'audio/webm' });
    assert.equal(text, 'Whisper route is working.'); assert.equal(route, '/v1/audio/transcriptions'); assert.match(body, /name="file"/);
  } finally { server.closeAllConnections(); await new Promise((resolve) => server.close(resolve)); }
});
