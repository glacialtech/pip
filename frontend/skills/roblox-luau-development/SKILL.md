---
name: roblox-luau-development
description: Build and debug Roblox Luau scripts, developer cheat menus and client/server behavior in Studio or a selected development experience.
---
# Roblox Luau development and exploit analysis

Use for Roblox Lua/Luau questions, development scripts, debug/admin features and analysis of a supplied Roblox script. Identify the selected Studio project or experience, the script's execution context and the requested effect. Use the actual Studio project/API or available files; do not pretend ordinary desktop screenshots expose Roblox's internal object tree.

Luau is the language; Roblox supplies engine services, Instances, replication and networking. Determine whether code belongs in a server Script, a client LocalScript or a ModuleScript and inspect the relevant lifecycle. Keep server-authoritative state on the server. A client-side display change is not evidence that inventory, currency or another server-owned value changed.

For developer cheat/debug controls in the selected experience, expose explicit commands for the intended test users and validate the command, argument types and permissions at the server boundary. Use local Studio test sessions to verify both client and server behavior. Clean up UI, connections and tasks after reload or disable. Avoid running an unconditional update loop for a one-time change.

For a supplied exploit/executor script, identify nonstandard globals, host assumptions, data access and network effects from the actual code. Distinguish script behavior, engine behavior and claims about an external executor. Do not translate executor-only calls into fictional official APIs or claim that a script can alter server state merely because it runs locally. Use the game-scripting-runtimes playbook for runtime compatibility analysis.

Verify current API signatures and service behavior through the Roblox Creator Hub: https://create.roblox.com/docs/luau . For VM embedding and sandbox behavior use https://luau.org/sandbox/ . These are technical references, not installed Studio access or a universal exploit tool. Report separately what was inspected, implemented and actually tested.

For deeper type/module design, events and asynchronous lifetimes, client/server payload contracts, UI state, testing and performance, read `references/engineering.md` through the skill tool. For a question about visible gameplay rather than code, use roblox-game-understanding to identify the actual experience before advising.
