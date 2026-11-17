---
name: deliverables
description: Organize background agent files inside the workspace output/ and tmp/ folders and verify every deliverable before completion.
---

# Deliverables & Workspace Hygiene

1. **Workspace Layout**:
   - Write final user-facing files (`md`, `csv`, `json`, `html`, scripts, reports) using `{"tool":"write","name":"report.md","content":"..."}` so they land in this agent's `output/` folder and appear as draggable chips in the notch.
   - Put scratch downloads or intermediate files inside `tmp/` so they are not cluttering user outputs.
2. **Verification**: Always read back or `stat` generated deliverables (and run syntax/test checks for code) before declaring the step complete.
3. **Outgoing Content**: Treat emails, messages, posts, or destructive changes as drafts unless the user explicitly asked to send/delete and approved the action.
