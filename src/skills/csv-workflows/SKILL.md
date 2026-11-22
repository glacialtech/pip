---
name: csv-workflows
description: Read, transform and export CSV without corrupting quoting, encodings, identifiers or delimiters.
---
# CSV workflows

1. Inspect delimiter, encoding, header structure and quoted multiline fields. Use a CSV parser rather than splitting rows on commas or line breaks.

2. Preserve identifiers, leading zeros, explicit blanks and embedded delimiters. Clarify ambiguous locale-dependent numbers and dates before converting their types.

3. When exporting, quote and escape fields correctly and choose a compatible encoding. If an output will be opened in a spreadsheet, account for untrusted formula-like cells without silently changing the original dataset.

4. Round-trip a representative export through a parser and compare column counts and key values. State whether the result is actual CSV or merely a Markdown preview.
