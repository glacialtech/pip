---
name: technical-writing
description: Write clear technical explanations and procedures for a defined reader and environment.
---
# Technical writing

1. Identify the reader's goal, prerequisite knowledge and actual environment. Read the implementation or authoritative source before describing behavior.

2. Organize around the task: required inputs, concrete steps, expected results and recovery from likely failures. Explain unfamiliar terms at the point of use.

3. Keep commands copyable and distinguish placeholders from literal values. Do not include secrets or assert that version-sensitive commands work without checking the relevant environment.

4. Test instructions when an appropriate local fixture is available and verify referenced paths. State what was validated and what still depends on the reader's configuration; documentation is not proof an installation succeeded.
