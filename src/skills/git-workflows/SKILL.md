---
name: git-workflows
description: Inspect branches and changes, isolate work and resolve Git operations without losing local edits.
---
# Git workflows

1. Inspect status, the current branch, upstream and local edits before any mutation. Separate the user's existing work from changes made for the current task.

2. Choose the smallest Git operation that achieves the requested result. Read both sides of a conflict and preserve the intended behavior rather than accepting one side wholesale.

3. After resolution, inspect the complete diff and run checks relevant to the merged behavior. A conflict marker disappearing does not prove that imports, contracts or tests still agree.

4. Avoid destructive reset, clean, history rewriting or force pushes without authorization for that operation. Report the final branch and remaining local changes; do not claim a commit or push that did not occur.
