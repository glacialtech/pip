---
name: code-review
description: Review a change for actionable defects, regressions and missing behavioral checks.
---
# Code review

1. Read the diff and enough surrounding code to understand its callers, data contracts and failure paths. Prioritize correctness and regressions over personal formatting preferences.

2. For each potential defect, construct a concrete trigger and trace its user-visible consequence. Check whether another layer already enforces the invariant before reporting it.

3. Present actionable findings with file, line, impact and a focused fix. Separate confirmed defects from questions or unverified risks; do not manufacture issues to fill a quota.

4. Summarize coverage and important untested behavior. If no actionable defect is found, say so without treating the review as proof that the entire system is correct.
