---
name: api-debugging
description: Diagnose HTTP request failures by inspecting endpoint, method, authentication and response evidence.
---
# API debugging

1. Capture the method, resolved URL, relevant headers, body shape, status and response body. Redact credentials; distinguish an HTTP error response from DNS, TLS or connection failure.

2. Check route and method before changing payloads. A 404 can mean the wrong base path or unavailable deployment; a successful connection does not prove the requested endpoint exists.

3. Reproduce with a minimal read-only request where possible. For mutations, avoid replaying a request that may already have succeeded; use its receipt or an idempotency mechanism if supported.

4. Change the layer supported by evidence, then verify the intended response and failure handling. Report remaining server-side uncertainty instead of attributing every status to the client.
