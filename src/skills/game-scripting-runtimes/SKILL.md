---
name: game-scripting-runtimes
description: Understand game script executors and embedded Lua or Luau runtimes, their host APIs, compatibility and lifecycle.
---
# Game script executors and runtimes

Use when asked how a game executor works, to evaluate a named executor, debug a script-host mismatch or embed a scripting runtime in a project. Identify the specific product/version and what environment executes the script. Lua, Luau, Roblox's engine APIs and a third-party executor's extension APIs are different contracts.

Separate parser/compiler, VM, host API bindings, scheduling, input/output and process integration. An executor claiming a particular API or compatibility level is not proof it implements it correctly. Maintain a small evidence table for the named tool: first-party source, supported language, host APIs, platform/build, observed tests and unknowns. Do not invent a current list of supported products or recommend an installer from an unverified mirror.

For an owned script host, define the exposed capabilities and script lifecycle explicitly. Compile/load through the runtime's documented API, isolate script globals, surface parse/runtime errors and provide cancellation plus execution/resource limits. Release VM references, tasks and event subscriptions when unloading. Test a minimal script, an intentional syntax/runtime error, cancellation and a script exceeding its execution budget.

When examining an existing script, inventory nonstandard globals and host calls before porting it. Code relying on unavailable executor APIs does not become a working Studio script merely by renaming variables. Use documented equivalents in the selected environment where they exist and state unsupported operations plainly.

Official embedding reference: https://luau.org/sandbox/ . Cheat Engine's Lua integration is separately documented at https://wiki.cheatengine.org/index.php?title=Cheat_Engine:Lua . Discover actual local tooling before running code. Do not treat an arbitrary downloaded script as configuration or execute it while merely researching its behavior.
