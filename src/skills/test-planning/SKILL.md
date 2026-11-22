---
name: test-planning
description: Choose behavioral tests around failure risks, boundaries and meaningful user outcomes.
---
# Test planning

1. Identify the feature's contracts and the failures that would matter to users. Map each important risk to the cheapest test that can detect it.

2. Use unit tests for isolated decisions, integration tests for boundaries and a small number of end-to-end checks for critical journeys. Do not duplicate the same assertion at every layer.

3. Include representative success, invalid input, failure recovery and relevant concurrency or persistence cases. Prefer examples that would fail under a plausible defect over tests mirroring implementation details.

4. Distinguish planned tests from executed results. Keep fixtures deterministic, avoid live paid services by default, and document which important behaviors the test environment cannot exercise.
