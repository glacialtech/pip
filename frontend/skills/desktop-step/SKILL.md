---
name: desktop-step
description: Safely open and interact with Windows desktop apps by requesting user approval, launching via open, verifying focus before typing, and inspecting the screen.
---

# Safe Desktop App Control

1. **Request Approval Once**: Call `desktop_step` (`{"tool":"desktop_step","step":"Open Notepad and type greeting","label":"Open Notepad & type text","why":"Launch Notepad and enter your requested note"}`) or directly call `open` — Pip asks the user once via a Notch card for this task.
2. **Always Launch via `open`**: Call `{"tool":"open","target":"Notepad"}` (or `"Settings"`, `"Display Settings"`, `"Calculator"`). **NEVER** press the `Win` key or click text in the Start menu search to launch an app.
3. **Pass `app` When Typing**: Always include `"app"` on `type` and `key` (e.g. `{"tool":"type","app":"Notepad","text":"Hello from a background agent"}`) so Pip verifies and restores window focus before sending keystrokes.
4. **Verify Visually & Do Not Invent Steps**: Call `screen` or `screen_text` to verify the expected text/state is visible. Never save, overwrite, or close files/windows unless the user explicitly asked for that step.
