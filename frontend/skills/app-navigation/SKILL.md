---
name: app-navigation
description: Find a destination inside a desktop app using named controls and verified focus.
---
# App navigation

1. Identify the app and destination before input. Open the app with open or focus its existing window; do not use Start-menu search as a launcher.

2. Prefer navigate for a named destination, then ui_list or screen_text for visible controls. Use a fresh screenshot for unlabeled targets and normalized coordinates only when named controls cannot reach them.

3. Take one navigation action and inspect the new state. A menu opening is not proof the destination loaded; confirm its heading, selection or contents.

4. Preserve unrelated tabs and unfinished edits. If the destination is absent, report what was inspected and the closest supported route rather than cycling through guessed clicks.
