# Pip's 50-skill expansion

Added 2026-11-21. The original 50-playbook expansion complemented ten existing skills. Later development and game-understanding additions bring the bundled library to 69 playbooks, with a separate on-demand 50-game profile library. Playbooks guide the available model and tools; they do not install engines, grant app access, start background services or retrain the model. Only up to two relevant core playbooks load for a task. You can request a specific playbook with `$skill-name`.

## desktop

| Skill | Use it for |
| --- | --- |
| [Windows troubleshooting](windows-troubleshooting/SKILL.md) | Diagnose Windows app and system errors from reproducible symptoms and logs. |
| [App navigation](app-navigation/SKILL.md) | Find a destination inside a desktop app using named controls and verified focus. |
| [Browser search](browser-search/SKILL.md) | Form effective web searches, inspect results and open the intended source. |
| [YouTube navigation](youtube-navigation/SKILL.md) | Find and verify a requested YouTube video, channel or playback destination. |
| [Discord navigation](discord-navigation/SKILL.md) | Locate the correct Discord person, conversation or channel without confusing display names. |
| [File organization](file-organization/SKILL.md) | Group files by useful criteria while preserving originals and resolving name collisions. |
| [Bulk renaming](safe-bulk-rename/SKILL.md) | Plan collision-free batch file renames and verify the old-to-new mapping. |
| [Download management](download-management/SKILL.md) | Locate completed downloads, distinguish partial files and organize the requested outputs. |
| [Clipboard formatting](clipboard-formatting/SKILL.md) | Transform pasted text into clean code, lists, tables or prose without changing its meaning. |
| [Screenshot analysis](screenshot-analysis/SKILL.md) | Explain a supplied screenshot using readable evidence and clearly marked uncertainty. |

## coding

| Skill | Use it for |
| --- | --- |
| [Code debugging](code-debugging/SKILL.md) | Trace a reproducible software bug from its symptom to a minimal verified fix. |
| [Code review](code-review/SKILL.md) | Review a change for actionable defects, regressions and missing behavioral checks. |
| [Code explanation](code-explanation/SKILL.md) | Explain unfamiliar code through its inputs, state changes, control flow and outputs. |
| [Code refactoring](code-refactoring/SKILL.md) | Restructure code while preserving observable behavior and public contracts. |
| [Test planning](test-planning/SKILL.md) | Choose behavioral tests around failure risks, boundaries and meaningful user outcomes. |
| [Git workflows](git-workflows/SKILL.md) | Inspect branches and changes, isolate work and resolve Git operations without losing local edits. |
| [API debugging](api-debugging/SKILL.md) | Diagnose HTTP request failures by inspecting endpoint, method, authentication and response evidence. |
| [SQL analysis](sql-analysis/SKILL.md) | Understand SQL queries, joins and execution plans while avoiding unintended data changes. |
| [Regex workbench](regex-workbench/SKILL.md) | Build and explain regular expressions against positive, negative and boundary examples. |
| [Terminal troubleshooting](terminal-troubleshooting/SKILL.md) | Fix shell command failures by separating quoting, paths, environment and process errors. |

## data-media

| Skill | Use it for |
| --- | --- |
| [Data cleaning](data-cleaning/SKILL.md) | Clean tabular data using explicit type, missing-value and duplicate rules with an audit trail. |
| [CSV workflows](csv-workflows/SKILL.md) | Read, transform and export CSV without corrupting quoting, encodings, identifiers or delimiters. |
| [Spreadsheet formulas](spreadsheet-formulas/SKILL.md) | Explain and correct spreadsheet formulas with explicit ranges, references and edge cases. |
| [Chart selection](chart-selection/SKILL.md) | Choose an honest chart for a specific comparison, distribution, trend or relationship. |
| [Document outlining](document-outlining/SKILL.md) | Organize a document around its audience, decision and evidence before drafting. |
| [Document editing](document-editing/SKILL.md) | Revise supplied prose for structure, clarity and consistency while preserving factual meaning. |
| [PDF reading](pdf-reading/SKILL.md) | Extract and explain PDF content while accounting for scans, layout, tables and page references. |
| [Presentation storytelling](presentation-storytelling/SKILL.md) | Build a slide narrative around the audience's decision, evidence and takeaway. |
| [Image critique](image-critique/SKILL.md) | Critique an image's composition, legibility and fitness for its intended use. |
| [Video analysis](video-analysis/SKILL.md) | Explain video evidence from accessible transcripts and sampled frames with explicit coverage limits. |

## productivity

| Skill | Use it for |
| --- | --- |
| [Task breakdown](task-breakdown/SKILL.md) | Turn a broad outcome into actionable steps with dependencies and completion criteria. |
| [Project planning](project-planning/SKILL.md) | Plan milestones, dependencies and scope for a project using realistic assumptions. |
| [Meeting notes](meeting-notes/SKILL.md) | Turn supplied meeting notes or transcripts into decisions, open questions and attributed actions. |
| [Decision comparison](decision-comparison/SKILL.md) | Compare options against the user's criteria, tradeoffs and uncertainty. |
| [Note organization](note-organization/SKILL.md) | Structure a collection of notes without losing provenance, unique details or unresolved questions. |
| [Study coaching](study-coaching/SKILL.md) | Teach a topic with worked examples, retrieval practice and feedback matched to the learner. |
| [Language practice](language-practice/SKILL.md) | Practice a language through contextual dialogue and focused corrections. |
| [Technical writing](technical-writing/SKILL.md) | Write clear technical explanations and procedures for a defined reader and environment. |
| [Email drafting](email-drafting/SKILL.md) | Draft an email with a clear purpose, appropriate tone and precise requested action. |
| [Calendar planning](calendar-planning/SKILL.md) | Arrange proposed time blocks with explicit dates, time zones and availability assumptions. |

## systems

| Skill | Use it for |
| --- | --- |
| [Whisper troubleshooting](whisper-troubleshooting/SKILL.md) | Diagnose speech transcription errors across audio capture, endpoint routing and model availability. |
| [Voice troubleshooting](voice-troubleshooting/SKILL.md) | Diagnose TTS voice selection and playback without silently falling back to an unwanted system voice. |
| [Ollama troubleshooting](ollama-troubleshooting/SKILL.md) | Diagnose local model connectivity, missing models and incompatible chat or vision requests. |
| [Local model selection](local-model-selection/SKILL.md) | Choose a local model for task capability, hardware limits, latency and download cost. |
| [PC performance diagnosis](pc-performance-diagnosis/SKILL.md) | Attribute CPU, RAM, disk or GPU usage to the right process and verify one focused improvement. |
| [Screen guidance](screen-guidance/SKILL.md) | Point to the right visible control and guide one step at a time without cluttering the screen. |
| [Whiteboard explanations](whiteboard-explanations/SKILL.md) | Explain an idea with a small labeled diagram using Pip's actual whiteboard shapes. |
| [Automation design](automation-design/SKILL.md) | Design a bounded repeatable workflow with inputs, verification, retries and a clear stopping condition. |
| [Privacy review](privacy-review/SKILL.md) | Review a requested data flow for unnecessary collection, retention and disclosure. |
| [Incident triage](incident-triage/SKILL.md) | Assess an operational failure, preserve evidence and choose the next reversible recovery step. |

## Game development and analysis additions

| Skill | Use it for |
| --- | --- |
| [Game cheat development](game-cheat-development/SKILL.md) | Console commands, mods, save edits, trainers and debug features for a selected game/version. |
| [Game memory analysis](game-memory-analysis/SKILL.md) | Runtime values, pointers, Cheat Engine table analysis and reversible experiments. |
| [Game scripting runtimes](game-scripting-runtimes/SKILL.md) | Lua/Luau executors, host API contracts and compatibility analysis. |
| [Roblox Luau development](roblox-luau-development/SKILL.md) | Studio scripts, developer controls, client/server behavior and supplied-script analysis. |
| [Minecraft client modding](minecraft-client-modding/SKILL.md) | Version-specific client features, loaders, commands, HUDs and local-world testing. |
| [JNI/JVM debugging](jni-jvm-debugging/SKILL.md) | Java/native integration, class loaders, thread/reference lifetimes and crash analysis. |

## Game understanding additions

| Skill | Use it for |
| --- | --- |
| [Roblox game understanding](roblox-game-understanding/SKILL.md) | Identify the actual experience, objective, HUD, mode and visible progression. |
| [Minecraft game understanding](minecraft-game-understanding/SKILL.md) | Edition, mode, inventory/crafting, survival and server/modpack-aware interpretation. |
| [PC game understanding](pc-game-understanding/SKILL.md) | Retrieve the relevant profile from the [50-game coverage set](pc-game-understanding/COVERAGE.md). |

The Roblox Luau development playbook now includes a paged engineering reference for types/modules, events, asynchronous lifetime, client/server contracts, UI state and testing.
