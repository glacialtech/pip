---
name: data-cleaning
description: Clean tabular data using explicit type, missing-value and duplicate rules with an audit trail.
---
# Data cleaning

1. Inspect schema, sample rows, row count and the meaning of each field before transforming anything. Treat identifiers as text when leading zeros or formatting matter.

2. Define missing-value, type, date and duplicate rules explicitly. Distinguish repeated observations from accidental duplicates; do not drop outliers simply because they look unusual.

3. Preserve the original input and apply transformations to a separate output. Record rows removed or changed and retain enough information to explain each rule.

4. Validate counts, key uniqueness, ranges and representative records afterward. Report unresolved ambiguity and the actual saved output; a cleaner-looking table is not evidence that its meaning was preserved.
