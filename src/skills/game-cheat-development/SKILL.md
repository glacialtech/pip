---
name: game-cheat-development
description: Develop game cheats, trainers, debug features, mods and save edits for an identified game and version using verified tools.
---
# Game cheat and trainer development

Use when asked to create a game cheat or trainer, add a debug menu, change game values or modify a save. This playbook coordinates development with Pip's existing file, command and analysis tools; it is not a universal injector or a bundled cheat engine.

Establish the exact game, version, platform, desired effect and test environment. For work on a running process, identify the selected executable and architecture rather than attaching to whichever window happens to be foreground. A request to add knowledge to Pip does not select a game process to modify. If these details are missing, prepare the approach and ask only for the details needed to implement or test it.

Choose the least fragile route supported by evidence: documented console commands or game rules, a supported mod/plugin API, a copied save/config, a debug feature in available source, then version-specific runtime analysis where appropriate. Read `references/workflows.md` for the chosen route. For binary/runtime investigation, load reverse-engineer-anything; for memory work load game-memory-analysis. For Roblox use roblox-luau-development; for Minecraft use minecraft-client-modding; for native JVM integration use jni-jvm-debugging.

Inspect available tools before generating integrations. Pip can write source and run available build/test tools; that does not establish that Cheat Engine, a debugger, a scripting executor or a mod loader is installed. Read the exact advertised schema or CLI help. Verify current platform APIs and tool compatibility from first-party sources rather than treating an old script as universally compatible.

Produce a focused project or patch with explicit target/version metadata, enable/disable behavior, a rollback path and reproducible build instructions. Preserve original saves and files with a checked backup before editing. Prefer a local test world, copied save or development project while validating the requested effect. Distinguish client-visible state from server-authoritative state; a changed HUD value is not proof the gameplay value changed.

Verify the effect, disable it, restart/reload and check unrelated behavior. Report separately whether source was generated, compilation passed and the actual game effect was tested. Do not invent addresses, pointer chains, offsets, compatibility or successful execution. Keep work within the selected target; external account actions, background monitoring and unrelated processes are separate tasks.
