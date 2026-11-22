---
name: clipboard-formatting
description: Transform pasted text into clean code, lists, tables or prose without changing its meaning.
---
# Clipboard formatting

1. Use the text the user supplied or an explicitly available clipboard capability. Do not claim clipboard access when no such tool exists.

2. Identify the requested output shape and preserve identifiers, quoted passages, numbers and ordering. Normalize whitespace and line breaks without silently rewriting meaning.

3. For tables, escape delimiter characters and keep units with their values. For code, preserve indentation-sensitive structure and distinguish formatting from fixing logic.

4. Return a copyable result and mention any ambiguous repair. Writing back to the system clipboard requires an actual supported action and verification; displaying text is not the same as copying it.
