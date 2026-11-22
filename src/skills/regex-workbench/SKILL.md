---
name: regex-workbench
description: Build and explain regular expressions against positive, negative and boundary examples.
---
# Regex workbench

1. Identify the regex engine and whether matching, validation, extraction or replacement is needed. Gather positive and negative examples, including an edge case likely to be confused.

2. Choose explicit boundaries, grouping and escaping for that engine. Separate the regex pattern from host-language string escaping.

3. Test the expression against the examples and a long near-match. Avoid nested ambiguous repetition when a simpler bounded structure works.

4. Show the pattern, relevant flags and captured groups or replacement result. State unsupported cases; do not present a convenient text pattern as a complete parser for a structured language.
