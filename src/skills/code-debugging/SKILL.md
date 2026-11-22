---
name: code-debugging
description: Trace a reproducible software bug from its symptom to a minimal verified fix.
---
# Code debugging

1. Establish expected behavior, actual behavior and the smallest input that reproduces the failure. Read the stack trace from the first relevant project frame rather than fixing the last visible line blindly.

2. Trace data and state through the failing path. Form a concrete hypothesis and gather evidence that can disprove it before changing several layers at once.

3. Patch the narrow cause while preserving existing contracts. Avoid hiding the failure with broad exception handling, arbitrary retries or unchecked default values.

4. Run the reproducer and an adjacent regression case. Report the root cause, changed behavior and tests actually run; distinguish a plausible patch from a verified repair.
