# Bundled design knowledge

Retrieved 2026-11-20. Five complementary, established design skills were selected;
this is a curated set, not a claim of a universal top-five ranking.

- **frontend-design** — [Anthropic skills](https://github.com/anthropics/skills/tree/main/skills/frontend-design).
  Pip-specific entry point; complete upstream skill under `frontend-design/references/upstream.md`.
  Apache-2.0 terms retained as `references/LICENSE.md`.
- **web-design-guidelines** — workflow inspired by [Vercel agent skills](https://github.com/vercel-labs/agent-skills/tree/main/skills/web-design-guidelines)
  and [Web Interface Guidelines](https://github.com/vercel-labs/web-interface-guidelines).
  Pip's checklist is independently written. No upstream source snapshot is bundled for this entry.
- **ui-ux-pro-max** — [NextLevelBuilder](https://github.com/nextlevelbuilder/ui-ux-pro-max-skill).
  MIT. Pip-specific knowledge entry point; upstream skill, quick-reference and app polish
  checklist retained under references with the license. The Python engine and datasets are not bundled.
- **interaction-design** and **design-system-patterns** — [wshobson/agents UI Design](https://github.com/wshobson/agents/tree/main/plugins/ui-design/skills).
  MIT, copyright Seth Hobson. Pip-specific entry points; upstream skills and design-system
  details retained under references with the licenses.

The entry points adapt workflows to Pip's actual skill reader and tools. Upstream
reference Markdown is unchanged; its command examples describe optional engines,
not an assurance that those engines or dependencies are installed. User and project
instructions take precedence. Nothing here installs packages or starts a service.

`game-understanding` is a Pip-authored method, paired with the bounded `game_observe`
tool. The knowledge library improves instructions; it does not retrain the selected
model or make a text-only model able to see.

## 2026-11-21 expansion

The 50 playbooks listed in [CATALOG.md](CATALOG.md) are original Pip-specific
instructions authored for this project, not third-party packages or installed
engines. Their exact membership and example tasks are recorded in
`expansion-50.json`. Existing attributed design and REA resources are unchanged.

## Game development and runtime analysis additions

Six original Pip playbooks add a game cheat/development workflow, memory analysis,
script-runtime compatibility, Roblox Luau, Minecraft clients and JNI/JVM debugging.
They are authored guidance, not copied manuals or a universal executor. They refer
to the following first-party sources, checked 2026-11-21:

- [Roblox Luau](https://create.roblox.com/docs/luau)
- [Luau embedding](https://luau.org/sandbox/)
- [Fabric developer guides](https://docs.fabricmc.net/develop/)
- [NeoForge setup](https://docs.neoforged.net/docs/gettingstarted/)
- [Oracle JNI design](https://docs.oracle.com/en/java/javase/25/docs/specs/jni/design.html)
- [Cheat Engine Lua integration](https://wiki.cheatengine.org/index.php?title=Cheat_Engine:Lua)

Pip must consult documentation matching the actual target version. No third-party
executor binaries, debugger, driver, model weights or auto-injection service are bundled.

## Game understanding expansion

The three game-understanding playbooks, 50 original game profiles and expanded
Roblox engineering reference were authored for Pip on 2026-11-21. The profile
library's [COVERAGE.md](pc-game-understanding/COVERAGE.md) records selection scope
and per-title first-party URLs. It is a curated cross-launcher coverage set,
not a verified universal popularity ranking. All 41 Steam source IDs were checked
against Valve's app-details endpoint, with two initial source-ID mistakes corrected.
The cross-launcher pages are source pointers; some publisher pages block automated
access. No current patch, item, binding or live-game recognition accuracy is claimed.

Additional Roblox references:
- https://create.roblox.com/docs/luau/type-checking
- https://create.roblox.com/docs/scripting/events/remote
- https://create.roblox.com/docs/projects/client-server

Minecraft fundamentals reference:
- https://www.minecraft.net/en-us/minecraft-tips-for-beginners
