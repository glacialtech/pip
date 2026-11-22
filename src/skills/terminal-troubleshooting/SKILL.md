---
name: terminal-troubleshooting
description: Fix shell command failures by separating quoting, paths, environment and process errors.
---
# Terminal troubleshooting

1. Identify the shell, working directory, exact command and complete output. PowerShell, cmd and Bash have different quoting and expansion rules; do not translate syntax by intuition.

2. Check executable discovery, argument boundaries, resolved paths and exit code before altering the program. Avoid printing environment values that may contain secrets.

3. Reproduce with a minimal harmless command, then correct the specific quoting, path or environment issue. Pass structured arguments when the available tool supports them.

4. Verify the intended result as well as process completion. Do not replace an ordinary shell failure with elevated execution or broad system changes unless evidence and the user's task require it.
