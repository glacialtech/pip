---
name: sql-analysis
description: Understand SQL queries, joins and execution plans while avoiding unintended data changes.
---
# SQL analysis

1. Identify the database dialect, tables, keys and intended result grain. Trace filters and joins while checking for fan-out, missing rows and null-sensitive conditions.

2. Use representative data or read-only queries to validate assumptions. Compare row counts and aggregates at each stage before proposing an optimization.

3. Inspect the execution plan when available; distinguish measured bottlenecks from plausible index suggestions. An index can improve reads while adding write and storage costs.

4. Keep analysis separate from schema or data mutations. Verify equivalent results after a query rewrite and state whether it was executed against fixtures, a replica or no database at all.
