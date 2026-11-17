'use strict';
const { Hono } = require('hono');
const { cors } = require('hono/cors');
const { Store } = require('./store');
const { makeAuth } = require('./auth');
const { makeUsage } = require('./usage');
const { makeBilling } = require('./billing');
const { makeProxy } = require('./proxy');

function createApp(config) {
  const store = new Store(config.dataDir);
  const auth = makeAuth(config, store);
  const usage = makeUsage(config, store);
  const billing = makeBilling(config, store);
  const proxy = makeProxy(config, store, usage);

  const app = new Hono();
  app.use('*', cors());

  app.get('/health', (c) => c.json({ ok: true, service: 'pip-cloud', billing: billing.enabled ? 'stripe' : 'bypass' }));

  // ---- Accounts ----
  app.post('/auth/register', async (c) => {
    const { email, password } = await c.req.json().catch(() => ({}));
    try { const { user, token } = await auth.register(email, password); return c.json({ token, email: user.email }); }
    catch (e) { return c.json({ error: { message: e.message } }, 400); }
  });
  app.post('/auth/login', async (c) => {
    const { email, password } = await c.req.json().catch(() => ({}));
    try { const { user, token } = await auth.login(email, password); return c.json({ token, email: user.email }); }
    catch (e) { return c.json({ error: { message: e.message } }, 401); }
  });
  app.get('/me', auth.requireAuth, (c) => {
    const user = c.get('user');
    const sub = store.getSub(user.id);
    return c.json({
      email: user.email,
      subscribed: billing.isActive(user),
      status: sub?.status || (config.bypassBilling ? 'bypass' : 'none'),
      usage: usage.snapshot(user.id)
    });
  });

  // ---- Billing ----
  app.post('/billing/checkout', auth.requireAuth, async (c) => {
    try { return c.json({ url: await billing.checkout(c.get('user')) }); }
    catch (e) { return c.json({ error: { message: e.message } }, 400); }
  });
  app.post('/billing/portal', auth.requireAuth, async (c) => {
    try { return c.json({ url: await billing.portal(c.get('user')) }); }
    catch (e) { return c.json({ error: { message: e.message } }, 400); }
  });
  app.post('/billing/webhook', async (c) => {
    const signature = c.req.header('stripe-signature');
    const raw = await c.req.text(); // exact bytes for signature verification
    try { return c.json({ received: true, type: billing.handleWebhook(raw, signature) }); }
    catch (e) { return c.json({ error: { message: e.message } }, 400); }
  });

  // ---- AI proxy (OpenAI-compatible; Pip points its "Pip Cloud" provider here) ----
  app.get('/v1/models', auth.requireAuth, (c) => c.json(proxy.models()));
  app.post('/v1/chat/completions', auth.requireAuth, async (c) => {
    const user = c.get('user');
    if (!billing.isActive(user)) return c.json({ error: { message: 'No active Pip Cloud subscription. Subscribe to keep using Pip.' } }, 402);
    if (usage.overCap(user.id)) return c.json({ error: { message: 'Daily usage limit reached — it resets at 00:00 UTC.' } }, 429);
    return proxy.chat(c);
  });

  app.notFound((c) => c.json({ error: { message: 'Not found.' } }, 404));
  app.onError((err, c) => { console.error('[pipcloud] error:', err); return c.json({ error: { message: 'Server error.' } }, 500); });

  return { app, store, auth, usage, billing };
}

module.exports = { createApp };
