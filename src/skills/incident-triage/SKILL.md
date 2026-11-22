---
name: incident-triage
description: Assess an operational failure, preserve evidence and choose the next reversible recovery step.
---
# Incident triage

1. Establish the affected service, user impact, first observed time and current scope. Compare recent changes and health signals without treating temporal coincidence as proof of cause.

2. Preserve relevant errors, timestamps and request identifiers. Separate confirmed facts, hypotheses and gaps; avoid noisy command sequences that obscure the original evidence.

3. Choose a recovery step with a clear expected effect and rollback path. Do not restart, roll back or modify production merely because those actions are common incident rituals.

4. Verify recovery from the user's perspective and continue checking the failing path, not just process liveness. Record the timeline, residual risk and follow-up investigation without declaring a root cause prematurely.
