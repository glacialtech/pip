'use strict';
// All configuration comes from the environment (see .env.example). The operator's
// AI provider is chosen here, so end users never supply a key of their own.
const crypto = require('node:crypto');
const path = require('node:path');

const env = process.env;
const bool = (v, d = false) => (v == null ? d : /^(1|true|yes|on)$/i.test(String(v)));
const num = (v, d) => { const n = Number(v); return Number.isFinite(n) ? n : d; };

let jwtSecret = env.JWT_SECRET;
if (!jwtSecret) {
  jwtSecret = crypto.randomBytes(32).toString('hex');
  console.warn('[pipcloud] JWT_SECRET is not set — generated a random one. Sessions reset on restart; set JWT_SECRET in production.');
}

const stripeConfigured = Boolean(env.STRIPE_SECRET_KEY);

const config = {
  port: num(env.PORT, 8787),
  jwtSecret,
  dataDir: env.DATA_DIR || path.join(__dirname, '..', 'data'),

  // The operator's upstream AI provider. Point this at ANY OpenAI-compatible API:
  // OpenAI, DeepSeek, Groq, Gemini (openai path), or OpenRouter (which serves Claude
  // in OpenAI format, so you can resell Claude through a pure passthrough).
  upstream: {
    baseUrl: String(env.UPSTREAM_BASE_URL || 'https://api.openai.com/v1').replace(/\/+$/, ''),
    apiKey: env.UPSTREAM_API_KEY || '',
    model: env.UPSTREAM_MODEL || 'gpt-4o-mini',
    chatPath: env.UPSTREAM_CHAT_PATH || '/chat/completions',
    // By default every request is pinned to UPSTREAM_MODEL so your cost is predictable.
    allowModelChoice: bool(env.ALLOW_MODEL_CHOICE, false)
  },

  // Fair-use: total (input+output) tokens per user per UTC day. Set from your model's
  // price so average usage stays under the $20/mo you charge.
  dailyTokenCap: num(env.DAILY_TOKEN_CAP, 200000),
  allowSignup: bool(env.ALLOW_SIGNUP, true),

  stripe: {
    secret: env.STRIPE_SECRET_KEY || '',
    webhookSecret: env.STRIPE_WEBHOOK_SECRET || '',
    priceId: env.STRIPE_PRICE_ID || '',
    successUrl: env.STRIPE_SUCCESS_URL || 'https://pip.app/welcome',
    cancelUrl: env.STRIPE_CANCEL_URL || 'https://pip.app/pricing',
    portalReturn: env.STRIPE_PORTAL_RETURN || 'https://pip.app/account'
  },

  // With no Stripe keys (local dev) everyone counts as subscribed so you can try it.
  // NEVER run a public deployment with this on.
  bypassBilling: bool(env.DEV_BYPASS_BILLING, false) || !stripeConfigured,
  stripeConfigured
};

function warnings() {
  const w = [];
  if (!config.upstream.apiKey) w.push('UPSTREAM_API_KEY is empty — /v1/chat/completions will fail until you set the operator key.');
  if (config.bypassBilling) w.push('Billing bypass is ON (no Stripe keys) — every account is treated as subscribed. Dev only.');
  if (config.stripeConfigured && !config.stripe.priceId) w.push('STRIPE_PRICE_ID is empty — checkout will fail.');
  if (config.stripeConfigured && !config.stripe.webhookSecret) w.push('STRIPE_WEBHOOK_SECRET is empty — subscription webhooks cannot be verified.');
  return w;
}

module.exports = { config, warnings };
