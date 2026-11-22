---
name: code-refactoring
description: Restructure code while preserving observable behavior and public contracts.
---
# Code refactoring

1. Read the current behavior, callers and tests before choosing an abstraction. State the concrete maintenance problem: duplication, tangled responsibilities or an unstable interface.

2. Keep the observable contract intact, including error behavior, ordering, persistence and timing-sensitive effects. Prefer small extractions over a speculative framework.

3. Change one structural concern at a time and update affected callers together. Avoid mixing unrelated bug fixes or new features into a behavior-preserving refactor.

4. Run relevant existing checks and compare representative before/after results. Describe any intentional behavior change separately; if preservation is unverified, make that limitation explicit.
