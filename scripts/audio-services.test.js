'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const http = require('node:http');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const { AudioServices, localEndpoint } = require('../src/main/audio-services');

async function fixture(t, response) {
  const server = http.createServer((_req, res) => {
    const body = response();
    res.writeHead(body.ok ? 200 : 503, { 'Content-Type': 'application/json' });
    res.end(JSON.stringify(body));
  });
  await new Promise((resolve) => server.listen(0, '127.0.0.1', resolve));
  t.after(() => new Promise((resolve) => server.close(resolve)));
  return 'http://127.0.0.1:' + server.address().port;
}

test('automatic management accepts only root HTTP loopback endpoints', () => {
  assert.equal(localEndpoint('http://localhost:8124').host, '127.0.0.1');
  assert.equal(localEndpoint('http://127.0.0.1:8123/').port, '8123');
  assert.equal(localEndpoint('https://voice.example.com'), null);
  assert.equal(localEndpoint('http://192.168.0.8:8124'), null);
  assert.equal(localEndpoint('http://localhost:8124/custom'), null);
});

test('off, system voice and remote endpoints do not spawn local helpers', async () => {
  const manager = new AudioServices();
  manager.launch = () => { throw new Error('Must not spawn'); };
  await manager.ensure('stt', { stt: { mode: 'off' } });
  assert.equal(manager.status().stt.state, 'disabled');
  await manager.ensure('tts', { tts: { mode: 'webspeech' } });
  assert.equal(manager.status().tts.state, 'disabled');
  await manager.ensure('tts', { tts: { mode: 'api', baseUrl: 'https://voice.example.com' } });
  assert.equal(manager.status().tts.state, 'external');
  manager.stop();
});

test('concurrent speech requests await one readiness operation and preserve borrowed service', async (t) => {
  let ready = false;
  const baseUrl = await fixture(t, () => ({ ok: ready, state: ready ? 'ready' : 'loading', service: 'pip-kokoro', message: ready ? 'Ready' : 'Loading' }));
  const manager = new AudioServices();
  t.after(() => manager.stop());
  manager.launch = () => { throw new Error('Must reuse the existing service'); };
  const cfg = { tts: { mode: 'api', baseUrl }, audioStartupTimeoutMs: 2000 };
  const first = manager.ensure('tts', cfg);
  assert.equal(manager.ensure('tts', cfg), first);
  setTimeout(() => { ready = true; }, 50);
  await first;
  assert.equal(manager.status().tts.state, 'ready');
  assert.equal(manager.status().tts.owned, false);
  manager.stop();
  assert.equal((await manager.health('tts', { base: baseUrl })).ready, true);
});

test('an occupied port surfaces a specific error without starting another server', async (t) => {
  const baseUrl = await fixture(t, () => ({ ok: true, service: 'some-other-app' }));
  const manager = new AudioServices();
  t.after(() => manager.stop());
  manager.launch = () => { throw new Error('Must not spawn on an occupied port'); };
  await assert.rejects(manager.ensure('tts', { tts: { mode: 'api', baseUrl } }), /Another service is using/);
  assert.equal(manager.status().tts.state, 'error');
});

test('failed dependency setup reaches status and the waiting request', async () => {
  const manager = new AudioServices();
  manager.health = async () => ({ reachable: false });
  manager.prepare = async () => { throw new Error('Dependency installation failed: network unavailable'); };
  await assert.rejects(manager.ensure('stt', { stt: { mode: 'api', baseUrl: 'http://127.0.0.1:18123' } }), /network unavailable/);
  assert.equal(manager.status().stt.state, 'error');
  assert.match(manager.status().stt.message, /network unavailable/);
  manager.stop();
});

test('missing Python executable fails cleanly instead of crashing Electron', async (t) => {
  const temporary = fs.mkdtempSync(path.join(os.tmpdir(), 'pip-audio-test-'));
  const manager = new AudioServices({ logDir: temporary });
  t.after(() => { manager.stop(); fs.rmSync(temporary, { recursive: true, force: true }); });
  manager.health = async () => ({ reachable: false });
  manager.prepare = async () => {};
  manager.python = () => path.join(temporary, 'missing-python-executable');
  await assert.rejects(manager.ensure('stt', { stt: { mode: 'api', baseUrl: 'http://127.0.0.1:18123' }, audioStartupTimeoutMs: 2000 }), /Could not start local speech/);
  assert.equal(manager.status().stt.state, 'error');
});
