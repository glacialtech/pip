---
name: pc-game-understanding
description: Identify and explain 50 popular PC games using on-demand profiles, visible HUD evidence and short frame sequences.
---
# PC game understanding

Use for questions about a named or visible game. The bundled set covers 50 popular PC titles across launchers; it is a curated coverage set, not a universal or live ranking. Use `game_knowledge {query:"list"}` for available titles and `game_knowledge {query:"<game>"}` for the relevant profile. Only retrieve the relevant title; do not load all 50 profiles into chat. Sources and scope are recorded with the profiles.

Start with the user's supplied image or identify the visible game from the current frame. If no usable image exists, call game_observe for a brief ordered sequence. A profile match from window text is a candidate, not proof of game identity. Distinguish launcher, live game, spectator/replay, menu and a video of a game. Resolve mode, edition, controlled character and current objective from visible evidence.

Use the profile as a reading guide: inspect its relevant HUD fields, objective and uncertainty notes. Extract only legible values. Explain what is observed, what is inferred and what remains unknown; give one or two steps addressing the user's question. Read actual keybind hints instead of assuming defaults. Compare timestamps before describing change or movement. Generic game knowledge cannot establish hidden players, internal memory or the future timing of an action.

For Roblox, load roblox-game-understanding to identify the specific experience; for Minecraft use minecraft-game-understanding for edition/mode/modpack distinctions. Script or mod development belongs in its separate development playbook. Requests to understand gameplay do not by themselves request game inputs or software changes.

Check the relevant first-party source when advice depends on current patches, exact mechanics, maps or items. If the game is absent, report the missing profile and use the generic observation method rather than claiming support. This is model-guided screen interpretation, not a retrained vision classifier or a continuous game bot. A vision-capable model remains necessary for images.
