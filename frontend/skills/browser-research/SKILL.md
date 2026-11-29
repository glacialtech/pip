---
name: browser-research
description: Drive the paired Chromium browser cleanly in isolated task tab groups, or research public pages directly with HTTP fallback, and save verified summaries.
---

# Browser Research & Web Actions

1. **Tab Isolation**: Use `{"tool":"browser","action":"open","url":"https://..."}` to open pages in this task's dedicated blue tab group without stealing the user's active tab (if the extension is unpaired, public HTTP/HTTPS pages automatically return a direct snapshot with `tabId`, `title`, `elements`, and `textPreview`).
2. **Observe / Extract**: Inspect the `textPreview` or call `{"tool":"browser","action":"extract","tabId":123}` to read page text, and `observe` to get current `ref` IDs (`g1-1` or `h-1`). Never guess `ref` IDs.
3. **Batching**: For multi-step form fills on one page (with paired extension), use `{"tool":"browser","action":"batch","tabId":123,"steps":[...]}` to save round-trips.
4. **Obscured Controls**: Pass `"dismiss": true` on `click` if a cookie or consent banner blocks a button.
5. **Sensitive Fields**: Never enter passwords, 2FA/OTP codes, or payment details. Keep the tab (`{"tool":"browser","action":"keep","tabId":123,"why":"waiting"}`) and ask the user.
6. **Keep Result Tabs & Save Deliverables**: Mark ONLY the tab(s) the user asked to keep with `{"tool":"browser","action":"keep","tabId":123,"why":"result"}` (non-kept tabs close automatically on completion). When asked to save a summary/report (e.g. `stories.md`), write it via `{"tool":"write","name":"stories.md","content":"..."}`.
