'use strict';
// The subscription AI proxy. Pip talks to this exactly like an OpenAI-compatible
// endpoint (POST /v1/chat/completions, bearer = the user's session token). We
// forward to the operator's upstream provider with the operator's key, stream the
// reply straight back, and meter tokens for the fair-use cap. End users never hold
// a provider key.

function makeProxy(config, store, usage) {
  const upstreamUrl = config.upstream.baseUrl + config.upstream.chatPath;

  function models() {
    // Pip asks for "pip-default"; expose just that so model choice can't drive cost.
    const ids = config.upstream.allowModelChoice ? ['pip-default', config.upstream.model] : ['pip-default'];
    return { object: 'list', data: ids.map((id) => ({ id, object: 'model', owned_by: 'pip-cloud' })) };
  }

  async function chat(c) {
    const user = c.get('user');
    const body = await c.req.json().catch(() => null);
    if (!body || !Array.isArray(body.messages)) {
      return c.json({ error: { message: 'A messages[] array is required.' } }, 400);
    }

    // Pin the model to the operator's unless model choice is explicitly allowed.
    const model = (config.upstream.allowModelChoice && body.model && body.model !== 'pip-default')
      ? body.model : config.upstream.model;
    const stream = body.stream !== false;
    const forward = { ...body, model, stream };
    if (stream) forward.stream_options = { ...(body.stream_options || {}), include_usage: true };

    let upstream;
    try {
      upstream = await fetch(upstreamUrl, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json', Authorization: `Bearer ${config.upstream.apiKey}` },
        body: JSON.stringify(forward)
      });
    } catch (err) {
      return c.json({ error: { message: 'Could not reach the AI provider.', detail: String(err.message || err).slice(0, 300) } }, 502);
    }

    if (!upstream.ok) {
      const detail = (await upstream.text().catch(() => '')).slice(0, 500);
      return c.json({ error: { message: 'The AI provider returned an error.', detail } }, upstream.status);
    }

    if (!stream) {
      const json = await upstream.json();
      const u = json.usage || {};
      usage.record(user.id, u.prompt_tokens || 0, u.completion_tokens || 0);
      return c.json(json);
    }

    // Stream passthrough. We tee the SSE to read the usage chunk OpenAI emits at the
    // end (stream_options.include_usage), then meter it once the stream closes.
    const decoder = new TextDecoder();
    let buffered = '';
    let inTok = 0, outTok = 0;
    const readable = new ReadableStream({
      async start(controller) {
        const reader = upstream.body.getReader();
        try {
          for (;;) {
            const { done, value } = await reader.read();
            if (done) break;
            buffered += decoder.decode(value, { stream: true });
            let nl;
            while ((nl = buffered.indexOf('\n')) >= 0) {
              const line = buffered.slice(0, nl).trim();
              buffered = buffered.slice(nl + 1);
              if (line.startsWith('data:')) {
                const payload = line.slice(5).trim();
                if (payload && payload !== '[DONE]') {
                  try {
                    const j = JSON.parse(payload);
                    if (j.usage) { inTok = j.usage.prompt_tokens || inTok; outTok = j.usage.completion_tokens || outTok; }
                  } catch { /* partial or non-JSON keepalive */ }
                }
              }
            }
            controller.enqueue(value);
          }
        } catch (err) {
          controller.error(err);
          return;
        } finally {
          usage.record(user.id, inTok, outTok);
        }
        controller.close();
      }
    });

    return new Response(readable, {
      headers: { 'Content-Type': 'text/event-stream; charset=utf-8', 'Cache-Control': 'no-store', Connection: 'keep-alive' }
    });
  }

  return { models, chat };
}

module.exports = { makeProxy };
