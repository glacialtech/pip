# Pip Cloud — backend

Phase 1 of the Pip Cloud scope: a **subscription AI proxy** so end users pay ~$20/mo
and never need their own AI key. The operator (you) configures **one** provider key;
every user's request is authenticated, subscription- and usage-checked, then forwarded
to that provider and streamed back.

Pip talks to this as an ordinary **OpenAI-compatible** provider — it's just a new
"Pip Cloud" entry in the app whose `baseUrl` is this server's `/v1` and whose API-key
field holds the user's **session token**.

## Endpoints

| Method | Path | Auth | Purpose |
|--------|------|------|---------|
| GET  | `/health` | — | liveness + billing mode |
| POST | `/auth/register` | — | `{email,password}` → `{token}` |
| POST | `/auth/login` | — | `{email,password}` → `{token}` |
| GET  | `/me` | bearer | email, subscription status, today's usage |
| POST | `/billing/checkout` | bearer | → Stripe Checkout URL ($20/mo) |
| POST | `/billing/portal` | bearer | → Stripe Customer Portal URL |
| POST | `/billing/webhook` | Stripe sig | keeps subscription status in sync |
| GET  | `/v1/models` | bearer | advertises `pip-default` |
| POST | `/v1/chat/completions` | bearer | OpenAI-compatible proxy (streaming) |

Proxy gate: valid session → active subscription (402 if not) → under the daily
token cap (429 if not) → forward to the operator's provider, stream back, meter tokens.

## Run it

```bash
cd server
npm install
cp env.example .env     # then edit .env
npm start               # http://127.0.0.1:8787
npm run smoke           # in-process self-test (no network, no keys)
```

With no `STRIPE_SECRET_KEY`, the server runs in **BYPASS** mode (every account counts
as subscribed) so you can try it locally. Set `UPSTREAM_API_KEY` to your provider key
to get real completions.

### Point Pip at it
Add a provider in Pip (`src/main/providers.js`): `baseUrl` = `https://<your-host>/v1`,
and store the user's session token (from `/auth/login`) as that provider's API key.
Because Pip's LLM layer is already OpenAI-compatible, that's the whole client change.

## Configuration
See [`env.example`](env.example). Key choices:
- **`UPSTREAM_BASE_URL` / `UPSTREAM_MODEL`** — any OpenAI-compatible API. Use OpenRouter
  to resell Claude through a pure passthrough (`anthropic/claude-*` in OpenAI format).
- **`DAILY_TOKEN_CAP`** — fair-use cap per user per UTC day; set it below the token
  value of the $20 you charge so your margin holds.
- **`ALLOW_MODEL_CHOICE`** — off by default, so cost is pinned to one model.

## Production checklist (not done by this scaffold)
- Replace [`src/store.js`](src/store.js) (JSON file) with Postgres (Neon/Supabase) —
  same method names, so nothing else changes.
- Encrypt tokens at rest; put the service behind HTTPS/TLS.
- Add rate limiting and a global spend alarm on the provider account.
- Deploy on Fly.io / Render / a container host; register the Stripe webhook URL.

## Not in Phase 1
OAuth connections (GitHub/Google/Microsoft) and the MCP gateway are Phase 2 — the
scope is in the conversation. Pip already has a bearer-token MCP client, so Phase 2
is mostly server-side (OAuth broker + per-service MCP endpoints).
