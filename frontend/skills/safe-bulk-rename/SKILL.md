---
name: safe-bulk-rename
description: Plan collision-free batch file renames and verify the old-to-new mapping.
---
# Bulk renaming

1. Inventory the exact files and define the naming rule, ordering, extension policy and number padding. Display representative old-to-new examples, including unusual names.

2. Build the complete mapping before renaming. Reject duplicate destinations, reserved names, case-only conflicts and paths escaping the selected folder.

3. For cycles such as A to B and B to A, use unique temporary names inside the same folder before applying final names. Never resolve a collision by overwriting content.

4. Verify that every planned source maps to one final file and that file sizes or hashes still match where appropriate. Save the mapping as a recovery aid when the operation is substantial.
