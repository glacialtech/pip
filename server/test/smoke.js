'use strict';
// In-process smoke test: exercises health, register/login, /me, the streaming
// proxy with a mocked upstream, token metering, and the daily cap — no sockets,
// no real provider. Run: npm run smoke
const assert = require('node:assert');
const os = require('node:os');
const fs = require('node:fs');
const path = require('node:path');
const { createApp } = require('../src/app');

(async () => {
  const dataDir = fs.mkdtempSync(path.join(os.tmpdir(), 'pipcloud-'));
  const config = {
    port: 0,
    jwtSecret: 'test-secret-0123456789abcdef0123456789abcdef',
    dataDir,
    upstream: { baseUrl: 'https://mock.local/v1', apiKey: 'sk-mock', model: 'mock-model', chatPath: '/chat/completions', allowModelChoice: false },
    dailyTokenCap: 50,
    allowSignup: true,
    stripe: {},
    bypassBilling: true,
    stripeConfigured: false
  };
  const { app, store } = createApp(config);
  const call = (p, opt = {}) => app.fetch(new Request('http://local' + p, opt));
  const post = (p, body, headers = {}) => call(p, { method: 'POST', headers: { 'Content-Type': 'application/json', ...headers }, body: JSON.stringify(body) });

  // health
  let r = await call('/health'); assert.equal(r.status, 200); assert.equal((await r.json()).ok, true);

  // unauthenticated proxy is rejected
  r = await post('/v1/chat/completions', { messages: [] }); assert.equal(r.status, 401, 'needs auth');

  // register + login
  r = await post('/auth/register', { email: 'a@b.com', password: 'password123' });
  assert.equal(r.status, 200, 'register'); const token = (await r.json()).token; assert.ok(token);
  r = await post('/auth/login', { email: 'a@b.com', password: 'password123' }); assert.equal(r.status, 200, 'login');
  r = await post('/auth/login', { email: 'a@b.com', password: 'wrong' }); assert.equal(r.status, 401, 'bad login rejected');
  const authH = { Authorization: 'Bearer ' + token };

  // me
  r = await call('/me', { headers: authH }); const me = await r.json();
  assert.equal(me.subscribed, true, 'bypass => subscribed'); assert.equal(me.usage.cap, 50);

  // mock upstream: an SSE stream ending with a usage chunk
  const realFetch = globalThis.fetch;
  globalThis.fetch = async () => new Response(
    'data: {"choices":[{"delta":{"content":"Hi"}}]}\n\n' +
    'data: {"choices":[{"delta":{"content":" there"}}]}\n\n' +
    'data: {"usage":{"prompt_tokens":20,"completion_tokens":30}}\n\n' +
    'data: [DONE]\n\n',
    { status: 200, headers: { 'Content-Type': 'text/event-stream' } }
  );

  // chat streams through and meters 20+30 tokens
  r = await post('/v1/chat/completions', { model: 'pip-default', stream: true, messages: [{ role: 'user', content: 'hi' }] }, authH);
  assert.equal(r.status, 200, 'chat ok'); const streamed = await r.text();
  assert.ok(streamed.includes('Hi') && streamed.includes('[DONE]'), 'stream passed through');

  const user = store.getUserByEmail('a@b.com');
  const day = new Date().toISOString().slice(0, 10);
  const used = store.getUsage(user.id, day);
  assert.equal(used.input, 20, 'input metered'); assert.equal(used.output, 30, 'output metered');

  // now at the 50-token cap -> next call is blocked
  r = await post('/v1/chat/completions', { stream: true, messages: [{ role: 'user', content: 'again' }] }, authH);
  assert.equal(r.status, 429, 'daily cap enforced');

  globalThis.fetch = realFetch;
  try { fs.rmSync(dataDir, { recursive: true, force: true }); } catch {}
  console.log('SMOKE OK — health, auth, /me, streaming proxy, metering, and daily cap all pass.');
})().catch((e) => { console.error('SMOKE FAILED:', e.message); process.exit(1); });
