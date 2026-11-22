---
name: automation-design
description: Design a bounded repeatable workflow with inputs, verification, retries and a clear stopping condition.
---
# Automation design

1. Identify the trigger, inputs, desired output and permitted side effects. Inspect whether an actual scheduler, app connector or scripting environment is available before choosing an implementation.

2. Prefer named APIs or stable structured controls over long coordinate sequences. Define how each step verifies success and how duplicate execution is prevented.

3. Use bounded retries only for failures that can safely be retried. Preserve a checkpoint or receipt for irreversible steps and stop when evidence is insufficient.

4. Test against a harmless fixture or dry run before enabling ongoing execution. A workflow design or script is not a running automation; report exactly what was created, tested and activated.
