---
name: code-explanation
description: Explain unfamiliar code through its inputs, state changes, control flow and outputs.
---
# Code explanation

1. Identify the code's purpose from its implementation and callers, not just its name. Describe the inputs, output and externally visible effects first.

2. Walk through one representative input and follow the branches that change the result. Explain state mutation, asynchronous boundaries and error handling where they affect understanding.

3. Separate what the code demonstrably does from what comments or names suggest it intended. Point to the relevant function or line when explaining a surprising behavior.

4. Use a small diagram or example only when it clarifies the flow. Keep explanation distinct from editing; offer or perform changes only within the user's requested scope.
