---
name: local-model-selection
description: Choose a local model for task capability, hardware limits, latency and download cost.
---
# Local model selection

1. Identify the workload, required vision or tool capability, hardware budget and acceptable latency. Inspect installed models before recommending another download.

2. Compare candidates using available model metadata and current first-party documentation when exact capabilities or sizes matter. Distinguish model weights, runtime memory and the companion UI's own memory.

3. Prefer the smallest candidate that satisfies the actual task and verify it with a representative prompt. A smaller model may need simpler instructions or shorter context.

4. Explain tradeoffs and any uncertain compatibility. Recommendations are not an authorization to download, delete or swap models; preserve the user's current selection until a requested change is actually made.
