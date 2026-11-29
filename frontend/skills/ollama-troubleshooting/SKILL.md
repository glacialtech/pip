---
name: ollama-troubleshooting
description: Diagnose local model connectivity, missing models and incompatible chat or vision requests.
---
# Ollama troubleshooting

1. Check the configured Ollama address, selected model ID and exact failure. Separate service reachability, missing model, unsupported capability and resource exhaustion.

2. Use a small status or model-list request if available. Compare the exact installed tag with the requested ID; a similarly named model may be a different artifact.

3. For image requests, verify a vision-capable model is selected. For tools, inspect whether that model and endpoint accept the tool schema instead of assuming every chat model does.

4. Apply the smallest configuration fix and test one relevant request. Do not install Ollama, pull a large model, restart services or switch the user's model merely to conceal a different failure.
