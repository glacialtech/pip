# Route-specific workflows

## Console commands and game rules

Find the game's documentation for its exact build and edition. Confirm whether the command exists, what permissions or modes it needs and whether it persists. Explain the requested command and its undo before applying it. Verify a visible or logged result. Do not invent a developer console or reuse a command from another game with a similar engine.

## Mods, clients and debug features

Inspect the existing project, target loader, language and build configuration. Add a small feature with a clear toggle and clean shutdown. Use the engine's update/render lifecycle rather than an unlimited busy loop. Keep game state changes on the appropriate game/server thread. For a developer console, use a narrow command set with argument validation rather than evaluating unrestricted input. Build in the actual project and test both enabled and disabled states in a suitable local environment.

## Save and configuration edits

Locate the actual selected save/config and determine its format and schema. Copy the file to a checked backup and record its hash. For binary or packed formats, discover a format-aware parser before editing bytes. Change only the requested field, preserve unknown fields and compare before/after data. Verify the edited copy parses and loads; retain the original and a restoration procedure. Account for cloud synchronization or the running game overwriting the file.

## Runtime memory and trainers

Use game-memory-analysis to establish the process, architecture, value representation and evidence for candidate locations. Identify a semantic value rather than assuming the first matching number is the desired state. A screenshot and a string search are not runtime memory access. Use only an actual discovered debugger/analysis capability; do not fabricate scan results or claim that Pip's screen tool reads process memory. Package any demonstrated change with target identity checks, clean enable/disable behavior and a stop condition if the build or expected original state differs.

## Compatibility and completion

Keep a small compatibility record: game/edition/build, OS/architecture, tool/loader/runtime version, feature, observed result and test date. A success for one build does not establish support for all games or later patches. Record unknowns and untested cases. Do not turn a generated source file into a claim of a working executable, an unrun build into a compiled artifact or a changed local display into proof of a server-side effect.
