---
name: game-memory-analysis
description: Investigate game memory values, pointers and version-specific trainer behavior with real process evidence and reversible tests.
---
# Game memory analysis

Use for runtime-value investigation, Cheat Engine table analysis, trainer debugging and understanding a selected game's memory behavior. Begin with the exact process/build, architecture, desired value and a controlled test scene. Preserve the original artifact and record its identity. Use the REA playbook for binary evidence and for discovering available debugger/runtime providers.

Distinguish file offsets, image-relative addresses and runtime virtual addresses. Account for module relocation, object lifetime, allocation and type representation; an address observed once is not a stable identifier. Record the address space, module/build and evidence behind every location. Avoid copying offsets from an unrelated release.

Start with read-only observations and controlled changes in the test program or game. Compare candidates against more than one known state and distinguish authoritative values, cached copies, UI displays and derived values. Do not confuse a changing health-bar image with a verified memory location. For floating-point, packed or encoded values, identify the representation rather than repeatedly forcing an assumed integer.

If the user requested a change in the identified test target, make the narrowest reversible experiment supported by the actual tool. Check the expected original value/type and stop on mismatch. Verify the semantic effect and restoration rather than treating a successful write receipt as success in gameplay. Avoid persistent high-frequency polling or freezes unless explicitly required for the selected experiment, with a clear stop and cleanup path.

For a trainer/table, record the supported build, discovery evidence, original state and enable/disable behavior. Recheck after scene changes and restart; label untested portability. Code generation alone does not create a functioning memory backend. Never invent scan results, pointer chains, signatures or tool access.

First-party tool documentation: https://wiki.cheatengine.org/index.php?title=Cheat_Engine:Lua . Verify the installed tool's version and available API before using its examples. Pip does not install or start Cheat Engine through this playbook.
