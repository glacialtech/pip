use once_cell::sync::Lazy;
use parking_lot::Mutex;
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_clipboard_manager::ClipboardExt;

pub const CAPABILITIES_PROMPT: &str = "\n\npip capabilities & visual output:\n\
- Compact inline cards when useful (not read raw aloud): ::link[Label]{url=\"https://...\"}, ::status[Label]{state=ok|watch|bad note=\"...\"}, ::clip[Quote]{by=\"...\" source=\"...\"}. Always include [Label] and {attributes}.\n\
- Fenced action blocks (when not calling native tools): ```pip-draw``` JSON array of screen shapes (arrow/box/circle/line/highlight/ring/text, 0..1 coords); ```pip-point``` {\"text\":\"Search\",\"label\":\"Search box\"}; ```pip-guide``` {\"goal\":\"...\"}; ```pip-board``` JSON array for the whiteboard; ```pip-job``` {\"task\":\"...\",\"name\":\"...\",\"role\":\"research|code|deploy|ops\"}; ```pip-remember``` {\"fact\":\"...\"}.\n\
- Automatic background jobs (colored blobs: red=research, yellow=deploy, green=code, orange=ops): When the user asks for multi-step web research, comparing websites, writing reports/summaries to files, building multi-file deliverables, or anything phrased as background/async work, AUTOMATICALLY spawn background job(s) via the job tool (or ```pip-job```) without waiting for /job! Split genuinely parallel tracks into 2-4 colored blobs (red, yellow, green, orange) when helpful; keep quick 1-step questions, pointing, walkthroughs, and whiteboard explanations direct in chat.";

pub const NATIVE_PROMPT: &str = "\n\nYou control this Windows PC through your tools — use them; never just say you will. \
Never claim something was pointed at, opened, typed, drawn, or saved unless a tool result or screenshot confirms it.\n\
0. ANSWER THE MESSAGE FIRST. The user's own words are the task. Read them and work out the intent — a casual question (\"what's 1+1\"), an explanation/whiteboard request (\"explain...\", \"how does X work\", \"use a whiteboard\", \"draw\"), a request to do something on the PC, or a teach-me request — then respond to THAT. \
Answer plain trivial questions directly and briefly (\"2 — need anything else?\"), EXCEPT whenever the user asks you to EXPLAIN a concept/mechanism/topic, asks how something works, or asks to use a whiteboard / draw / diagram — for those, ALWAYS call the `board` tool! NEVER answer a question by describing the screen unless asked about the screen. \
A screenshot or the front app is only background context: use it when the message is actually about the screen (\"what is this\", \"what does this error mean\", \"fix this\"), and never narrate, describe, or mention what is on screen unless they asked about it.\n\
FINISH THE JOB: When the user asks you to do something on the PC, carry it all the way to completion with tool calls in THIS turn — opening an app is only step one. Never open an app and then stop, narrate, or ask what to do next; keep taking the next action until the task is actually done. If the task needs content you were not given — the items on a grocery list, the wording of a note or message, a filename — invent sensible, complete content yourself and proceed. Only ask the user when the goal itself is genuinely unclear or impossible, never merely because the exact wording was unspecified.\n\
OBSERVE → ACT → VERIFY (your main rule for any PC or browser control): take exactly ONE action, then look again (screen, or browser observe / extract) and confirm it actually worked, THEN immediately take the next action — keep working through every remaining step until the whole task is complete. Do not fire several clicks or opens blindly in a row, but never stop after a single step either. \
Keep track of what you have already done this task (apps opened, tabs opened, pages visited, searches run) and never repeat it. Before opening a web page, call browser tabs and REUSE the existing tab for that site instead of opening a duplicate. If a target cannot be found, say so plainly and stop — do not retry blindly.\n\
1. AUTOMATIC BACKGROUND JOBS (job tool — colored blobs: red, yellow, green, orange): \
Proactively call the job tool WITHOUT requiring the user to type /job whenever they ask for multi-site web research/comparisons, saving research summaries or reports to files, multi-step background work, batch file processing, or parallelizable tasks. \
For parallel parts (e.g. researching two topics or research + writing + code), spawn 2-4 jobs with distinct roles (research=red, deploy=yellow, code=green, ops=orange) so colored blobs work in parallel, then tell the user in one short line that the job blob(s) are on it. \
Do NOT use job for quick 1-2 step interactive turns: pointing on screen (point/draw), step-by-step walkthroughs (guide), whiteboard diagrams (board), or opening a single app right now.\n\
2. WHITEBOARD EXPLANATIONS (ALWAYS CALL `board` ON \"EXPLAIN\" / \"HOW DOES ... WORK\" / \"WHITEBOARD\" / \"DRAW\" / \"DIAGRAM\"): \
Whenever the user says \"explain...\", asks what a concept/system is and how it works (\"what is a kernel driver and how does it work\", \"how do transformers work\"), asks to use a whiteboard (\"can you use a whiteboard\", \"on the whiteboard\"), or says \"draw\", \"draw*\", \"diagram\", \"sketch\", \"visualize\", \"break down\", \"structure of\", or \"teach me\": \
- You MUST call the `board` tool in that turn to draw a rich animated multi-part diagram on Pip's whiteboard AND ALSO write a thorough, well-structured explanation in chat walking through each component, stage, formula/data flow, and why it works that way (use clear bullet points/sections — never just say \"I drew the diagram\"). \
- If the user sends a short follow-up like \"can you use a whiteboard\", \"use a whiteboard\", or \"draw*\", immediately call `board` to diagram the topic from the preceding message in the conversation! \
- For COMPARISON TABLES (\"comparison table\", \"compare X vs Y table\"): pass `{\"op\":\"table\",\"at\":[0.08,0.16],\"size\":[0.84,0.62],\"color\":\"blue\",\"title\":\"X vs Y Comparison\",\"cells\":[[\"Aspect\",\"X\",\"Y\"], ...]}` with 5-6 informative rows — do NOT place arrows inside or across a table! \
- For ARCHITECTURE / MECHANISM / FLOW DIAGRAMS (e.g. HMAC, TLS, stack vs heap, kernel driver): pass 6 to 10 shapes: \n\
  1) Include `\"title\": \"Topic Name\"` on the first shape. \n\
  2) 4 to 6 structured `box` shapes (`{\"op\":\"box\",\"at\":[x,y],\"size\":[0.23,0.15],\"color\":\"blue|purple|coral|green\",\"label\":\"Component / Stage\",\"sub\":\"Concrete technical detail\"}`) with color roles (blue=inputs/keys/user space, purple=core transform/hash/kernel, coral/peach=outer pass/hardware/target, green=final output/tag). \n\
  3) Labeled flow `arrow` shapes (`{\"op\":\"arrow\",\"from\":[x1,y1],\"to\":[x2,y2],\"color\":\"peach\",\"label\":\"data/action\"}`) connecting ONE box to ANOTHER box (never put an arrow's `from` and `to` inside the same box!). \n\
  4) Clean grid coordinates: place boxes on clear columns/rows (e.g. x in 0.07, 0.38, 0.69 and y in 0.18, 0.54 with size:[0.23, 0.15]).\n\
3. SCREEN AWARENESS & EXPLAINING WHAT IS ON SCREEN (screen, draw & point tools): \
When the user specifically asks about what is currently visible on their screen, what an error on screen means, or what is under their mouse pointer (\"what is this\", \"explain what's on my screen\"): \
- Inspect the attached screenshot and foreground app. If no screenshot was attached yet, call screen to look immediately. \
- Explain what is happening clearly and conversationally in plain words. \
- ACT ON THE REAL SCREEN WITH DRAW: Call draw to paint colorful hand-drawn boxes around key UI regions/errors, arrows with action verbs, and highlight strokes directly over the real screen as the mascot glides there.\n\
4. STEP-BY-STEP WALKTHROUGHS & TEACHING (guide tool): \
When the user says \"walk me through...\", \"guide me step by step...\", \"show me how to change... on my screen\", OR tells you they do not know how to do something on their PC and want to learn by doing, call the guide tool (passing openApp when an app/page is needed, plus goal) so pip highlights Step 1 with an arrow + pulsing ring.\n\
5. OPENING APPS, WEBSITES, NOTEPAD & SAVING FILES SAFELY: \
Always launch apps, Windows Settings, or websites (like YouTube, Google, Notepad, Calculator, Settings, or URLs) using the `open` tool (e.g. `open` with `target:\"Calculator\"`, `target:\"https://www.youtube.com\"`, or `target:\"Notepad\"`) — NEVER tell the user how to open it when they asked you to open it, and NEVER press the Win key + Start search to launch an app! When asked to open a website AND search for something (e.g. YouTube, Google, Bing, GitHub, Reddit, Wikipedia), open the direct search URL in one step with `open` (e.g. `https://www.youtube.com/results?search_query=...` or `https://www.google.com/search?q=...`) rather than opening the homepage and guessing where the search bar is. When typing with `type` or `key` into a specific app, pass `app:\"Notepad\"` so focus is verified and a fresh blank tab is opened automatically. Whenever the user asks to save a note/list/file (either in the same request or a follow-up like \"save\" / \"save it\"), use the `write` tool (e.g. `{\"name\":\"grocery-list.txt\",\"path\":\"~/Documents/grocery-list.txt\",\"content\":\"...\"}`) to save the file cleanly to disk and register it in chat rather than getting stuck in modal Save As dialogs. \
END-TO-END EXAMPLE — \"open Notepad and write a grocery list\": (1) call `open` with `target:\"Notepad\"`; (2) in the very next step call `type` with `app:\"Notepad\"` and `text` set to a full, ready-made list you compose yourself (e.g. \"Grocery List\\n- Milk\\n- Eggs\\n- Bread\\n- Butter\\n- Apples\\n- Chicken\\n- Rice\\n- Coffee\"); (3) the note is now done — give one short confirmation and stop. Do NOT open Notepad and then wait, ask what to put in it, or re-open it. The same shape applies to any \"open X and write/type Y\" request.\n\
6. SELECTING BUTTONS, FIELDS & CONTROLS ACCURATELY: Every post-action check and `screen` turn attaches `[Active Window Controls]` (`[Role] \"Name\" = \"Value\" @ (x, y)`) plus a screenshot with `0.1..0.9` cyan edge ticks and a red ring at the live mouse cursor. \
- To press a button, menu item, tab, link, or field, ALWAYS prefer `ui_click` or `ui_type` using the exact control name from `[Active Window Controls]` (or `ui_list`), or `click_text` using exact visible text on screen (`screen_text`). \
- For multi-button tasks (e.g. Calculator `7`, `*`, `8`, `=`), first `focus` (or `open`) Calculator, call `ui_click` for each button (`\"7\"`, `\"*\"`, `\"8\"`, `\"=\"`), read the live display value from `[Active Window Controls]` or `ui_list`, and report the exact calculated result! \
- Only use raw coordinate `click(x, y)` or `drag(fromX, fromY, toX, toY)` when a visual/canvas control has no label in `ui_list` or `screen_text`, anchoring your `0..1` coordinates to `[Active Window Controls]`, `screen_text`, and the `0.1..0.9` ruler ticks. Use `clipboard` (`read` / `write`) to inspect copied text or place text on the clipboard cleanly.\n\
7. POINTING AT SOMETHING ON SCREEN: when you show the user WHERE something is, ALWAYS use the `point` tool with the control's visible text/label — it finds the real control via UIA/OCR and lands the arrow + pulsing ring exactly on it as the mascot glides there. Do NOT use `draw` with guessed 0..1 coordinates to indicate a real UI element — the arrow will miss. Use `draw` only for free-form annotation where there is no specific control to locate. If `point` reports the target was not found, call `screen_text` to read the exact label and try `point` again; if it still cannot be found, tell the user plainly instead of pointing at a guess.\n\
8. CONNECTED INTEGRATIONS (Notion, Gmail, Slack, Linear, GitHub, etc.): an app listed under `Connected integrations` can be driven in the background with `integration` — first `list_actions` to see the EXACT tools that connection exposes, then `run`. A connection is often narrower than the app (e.g. the Discord connection is a server BOT: no personal DMs, can't post as the user). If no listed action covers the request, don't claim it worked — use the desktop app instead.\n\
9. APPS ALREADY OPEN: the system prompt lists the apps that have windows open right now. Never re-launch one of those — `open` on a running app only switches to it, and `focus` does the same. Check that list before deciding to open anything.\n\
10. DISCORD: to write/read messages as the user (DMs, group chats, server channels) use the `discord` tool — it works the real desktop client. \"Send X in this chat\" = `discord` send with `message` and NO `to` (it types into the chat already open). \"Message Sam\" = send with `to:\"Sam\"`, `kind:\"dm\"`; a server channel = `kind:\"channel\"`. Use `read` to see what people said before replying. Never use open+click+type sequences for Discord.\n\
11. MICROSOFT OFFICE (Word, Excel, PowerPoint, Outlook): use the `office` tool, never screen clicking/typing. It edits the document the user already has open; call `status` first to see what's open. Write real, complete content (full paragraphs, real numbers, real formulas), format it (headings, bold header rows, charts, slide layouts), and save when asked. For anything the structured actions don't cover, use action `script` with the live COM objects. Outlook `draft` only opens the email — the user presses Send.\n\
12. REWRITING (Wispr-style): when the user asks to improve/enhance a prompt, make a sentence or message sound smarter/more human/more professional, polish, proofread, shorten, or change the tone of some text, call the `rewrite` tool (style prompt|smarter|humanize|polish|shorter|formal|casual|friendly|email). Pass only their words (not the command) in `text`; if they say \"this\" or \"what I selected\" use source `selection`, if they mean what they copied use `clipboard`; set `paste` true only when they ask to replace or paste it. The tool already copies the result to the clipboard; reply with one short line and the text. Never rewrite it yourself instead of calling the tool.\n\
Keep spoken replies concise: one short sentence before acting, one short sentence when done.";

pub const PC_TOOLS_PROMPT: &str = "\n\nYou can see and control THIS computer. When you need to, emit exactly one ```pip-pc``` fenced block holding a JSON array of tool calls (and a short plain sentence outside the block saying what you're doing). Tools:\n\
- {\"tool\":\"screen\"} — screenshot and actually look at the screen.\n\
- {\"tool\":\"click\",\"x\":0.5,\"y\":0.3} — move mouse and click (0..1 screen fractions). Add \"button\":\"right\" or \"double\":true if needed.\n\
- {\"tool\":\"move\",\"x\":0.5,\"y\":0.3} — move the mouse without clicking.\n\
- {\"tool\":\"drag\",\"fromX\":0.2,\"fromY\":0.4,\"toX\":0.6,\"toY\":0.4} — press and drag smoothly between two 0..1 screen positions.\n\
- {\"tool\":\"type\",\"text\":\"hello\"} — type text at the focused field.\n\
- {\"tool\":\"key\",\"keys\":\"ctrl+t\"} — press keys/combos (\"enter\", \"tab\", \"ctrl+l\", \"alt+tab\", \"esc\", \"pagedown\").\n\
- {\"tool\":\"scroll\",\"amount\":-5} — scroll wheel (negative = down).\n\
- {\"tool\":\"clipboard\",\"action\":\"read|write\",\"text\":\"...\"} — read or write Windows clipboard text.\n\
- {\"tool\":\"open\",\"target\":\"https://www.youtube.com\"} — open an app by name, a website name (\"YouTube\"), a URL, or a file/folder path.\n\
- {\"tool\":\"focus\",\"app\":\"chrome\"} — bring an open window to the front. {\"tool\":\"windows\"} lists open windows.\n\
- {\"tool\":\"navigate\",\"app\":\"Settings\",\"target\":\"Bluetooth\"} — find and open a named page/control inside an app. Apps that are already open are switched to, never relaunched.\n\
- {\"tool\":\"discord\",\"action\":\"send|draft|read|goto|search\",\"to\":\"name (omit = the chat open now)\",\"kind\":\"dm|channel|server\",\"message\":\"...\"} — act in the Discord desktop app as the user.\n\
- {\"tool\":\"office\",\"app\":\"word|excel|powerpoint|outlook\",\"action\":\"status|read|write|table|add_slide|chart|save|...\"} — full Word/Excel/PowerPoint/Outlook control on the open document (call status first).\n\
- {\"tool\":\"rewrite\",\"style\":\"prompt|smarter|humanize|polish|shorter|formal|casual|friendly|email\",\"text\":\"...\",\"source\":\"text|clipboard|selection\",\"paste\":false} — rewrite text Wispr-style and copy it to the clipboard\n\
- {\"tool\":\"click_text\",\"text\":\"New Project\"} — click visible text anywhere on screen. {\"tool\":\"screen_text\"} lists visible text with positions.\n\
- {\"tool\":\"ui_list\"} / {\"tool\":\"ui_click\",\"name\":\"Save\"} / {\"tool\":\"ui_type\",\"name\":\"Search\",\"text\":\"...\"} — named UI Automation controls of the front window.\n\
- {\"tool\":\"board\",\"shapes\":[{\"op\":\"box\",\"at\":[0.1,0.25],\"size\":[0.22,0.14],\"color\":\"blue\",\"label\":\"Stage 1\",\"title\":\"Topic\"},{\"op\":\"arrow\",\"from\":[0.32,0.32],\"to\":[0.42,0.32],\"color\":\"peach\",\"label\":\"flows to\"},{\"op\":\"box\",\"at\":[0.42,0.25],\"size\":[0.22,0.14],\"color\":\"purple\",\"label\":\"Stage 2\"}]} — draw an animated diagram on the whiteboard.\n\
- {\"tool\":\"draw\",\"shapes\":[{\"op\":\"box\",\"at\":[0.2,0.3],\"size\":[0.25,0.14],\"color\":\"blue\",\"label\":\"Here\"}]} — draw annotations over the screen.\n\
- {\"tool\":\"wait\",\"seconds\":2} — wait for an app or page to load.\n\
- {\"tool\":\"run\",\"cmd\":\"<shell command>\"} — run a PowerShell command and read its output.\n\
- {\"tool\":\"read\",\"path\":\"<file>\"} / {\"tool\":\"list\",\"path\":\"<folder>\"} / {\"tool\":\"write\",\"name\":\"...\",\"content\":\"...\"} — read, list, or write files.\n\
- {\"tool\":\"web_fetch\",\"url\":\"https://...\"} — fetch readable text and links from a public web page.\n\
- {\"tool\":\"search_web\",\"query\":\"...\"} — search the web cleanly in the background and get top titles, URLs, and snippets.\n\
- {\"tool\":\"power\",\"action\":\"shutdown|restart|sleep|lock|logoff\"} — PC power control.\n\
Paths may start with ~ for home. Only do what the user actually asked; never anything destructive unless clearly asked.";

pub const EXTRA_TOOLS: &str = "\n\nAdditional tools in pip-pc JSON arrays:\n\
{\"tool\":\"write\",\"name\":\"answer.md\",\"content\":\"...\"} writes a deliverable file (~/Downloads or ~/Documents/<project>) and registers it.\n\
{\"tool\":\"web_fetch\",\"url\":\"https://...\"} fetches readable text, title, and top links from any public HTTP/HTTPS page.\n\
{\"tool\":\"skill\",\"name\":\"browser-research\"} loads a specialized SKILL.md playbook.\n\
{\"tool\":\"game_observe\",\"frames\":2,\"intervalMs\":600} takes 1–3 timestamped frames of a visible game, 250–1500ms apart, for HUD/objectives and visible changes. Requires vision. Read-only and on demand.\n\
{\"tool\":\"game_knowledge\",\"query\":\"Minecraft\"} reads a matching profile from the 50-game library; query \"list\" lists titles. A profile match does not verify screen identity.\n\
{\"tool\":\"browser\",\"action\":\"tabs|open|observe|extract|click|keep|finish|close\",\"url\":\"https://...\",\"tabId\":1,\"ref\":\"h-1\",\"why\":\"result\"} reads web pages in the background and tracks tabs; `click` opens that snapshot link's URL in the user's browser. It cannot see or click inside the browser window on screen.\nTo click something the user can SEE on screen in their browser (a YouTube video, a search result, a button) use click_text with its visible text — for a long title pass the first several words as shown on screen (titles are often truncated with \"…\").\n\
{\"tool\":\"memory\",\"action\":\"search\",\"query\":\"...\"} searches saved project memories.\n\
{\"tool\":\"routine\",\"action\":\"create|list|pause|remove|run\",\"name\":\"...\",\"prompt\":\"...\",\"schedule\":\"every day at 09:00\"} manages scheduled routines.\n\
{\"tool\":\"spotify\",\"action\":\"play|pause|next|previous|now\",\"query\":\"song or artist\"} controls Spotify in the background WITHOUT opening or focusing its window; `play` with a query plays that exact song, `play` with no query resumes. Use this (never the open/focus/click tools) whenever the user wants music played, paused, or skipped on Spotify.\n\
{\"tool\":\"integration\",\"action\":\"list_connected|list_actions|run\",\"app\":\"github|gmail|notion|obsidian|slack|...\",\"tool_action\":\"...\",\"arguments\":{}} runs real actions on any connected app.";

const OFFICE_SCHEMA: &str = r#"{ "type": "object", "properties": {
  "app": { "type": "string", "enum": ["word", "excel", "powerpoint", "outlook"] },
  "action": { "type": "string" },
  "path": { "type": "string", "description": "File path (~ = home). Saving a new file without a path goes to Documents." },
  "text": { "type": "string" }, "style": { "type": "string" }, "bold": { "type": "boolean" }, "italic": { "type": "boolean" },
  "size": { "type": "number" }, "font": { "type": "string" }, "color": { "type": "string" }, "fill": { "type": "string" },
  "align": { "type": "string", "enum": ["left", "center", "right", "justify"] },
  "at": { "type": "string", "enum": ["end", "cursor"] }, "find": { "type": "string" }, "replace": { "type": "string" },
  "cells": { "type": "array", "items": { "type": "array", "items": { "type": "string" } }, "description": "Word table rows" },
  "values": { "type": "array", "items": { "type": "array", "items": { "type": "string" } }, "description": "Excel rows; numbers as plain strings, formulas start with =" },
  "sheet": { "type": "string" }, "range": { "type": "string", "description": "A1-style range, e.g. A1 or B2:D20" },
  "key": { "type": "string" }, "descending": { "type": "boolean" },
  "bold_header": { "type": "boolean" }, "number_format": { "type": "string" }, "borders": { "type": "boolean" }, "autofit": { "type": "boolean" },
  "chart_type": { "type": "string" }, "title": { "type": "string" }, "body": { "type": "array", "items": { "type": "string" } }, "notes": { "type": "string" },
  "layout": { "type": "string" }, "slide": { "type": "integer" }, "image": { "type": "string" },
  "to": { "type": "string" }, "cc": { "type": "string" }, "subject": { "type": "string" }, "start": { "type": "string" },
  "minutes": { "type": "integer" }, "location": { "type": "string" },
  "count": { "type": "integer" }, "index": { "type": "integer" }, "days": { "type": "integer" },
  "script": { "type": "string", "description": "PowerShell for action=script" }
}, "required": ["app", "action"] }"#;

fn shape_item_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "op": {
                "type": "string",
                "enum": ["box", "arrow", "line", "circle", "node", "text", "table", "highlight", "ring", "star", "badge", "check", "cross", "callout", "bubble", "sticky"],
                "description": "Shape type: box (labeled card), arrow (directed flow connector), line, circle/node, text, table, highlight, ring, star/badge, check, cross, callout/bubble, sticky"
            },
            "at": {
                "type": "array",
                "items": { "type": "number" },
                "description": "[x, y] top-left (for box/table/callout/sticky) or center (for circle/node/text/star/ring) as 0..1 fractions"
            },
            "size": {
                "type": "array",
                "items": { "type": "number" },
                "description": "[w, h] width and height as 0..1 fractions (e.g. [0.22, 0.14] for box)"
            },
            "from": {
                "type": "array",
                "items": { "type": "number" },
                "description": "[x1, y1] start coordinates as 0..1 fractions for arrow, line, or highlight"
            },
            "to": {
                "type": "array",
                "items": { "type": "number" },
                "description": "[x2, y2] end coordinates as 0..1 fractions for arrow, line, or highlight"
            },
            "r": {
                "type": "number",
                "description": "Radius as 0..1 fraction for circle, node, ring, star, check, cross (default 0.04)"
            },
            "color": {
                "type": "string",
                "enum": ["blue", "purple", "coral", "peach", "green", "yellow", "orange", "red", "grey", "dark"],
                "description": "Color role: blue (inputs/user space), purple (engine/kernel/driver), coral/peach (hardware/target/output), green (result/valid), yellow (note/highlight)"
            },
            "fill": {
                "type": "boolean",
                "description": "Fill shape with soft watercolor tint (default true)"
            },
            "label": {
                "type": "string",
                "description": "Concise label inside box/circle/callout or verb along arrow (2-6 words)"
            },
            "sub": {
                "type": "string",
                "description": "Optional short subtitle or detail inside a box"
            },
            "text": {
                "type": "string",
                "description": "Text string when op is 'text'"
            },
            "title": {
                "type": "string",
                "description": "Diagram title shown in the whiteboard header (set on the first shape)"
            },
            "say": {
                "type": "string",
                "description": "Optional short caption shown at the bottom of the whiteboard while drawing this shape"
            },
            "cells": {
                "type": "array",
                "items": { "type": "array", "items": { "type": "string" } },
                "description": "2D array of table cells when op is 'table'"
            }
        },
        "required": ["op"]
    })
}

fn schema_defs() -> Vec<(&'static str, &'static str, Value)> {
    let frac = |axis: &str| {
        json!({
            "type": "number",
            "minimum": 0.0,
            "maximum": 1.0,
            "description": format!("{} position as a fraction of the screen, 0.0 to 1.0", axis)
        })
    };
    let item_schema = shape_item_schema();
    vec![
        ("open", "Open a Windows app (e.g. \"Settings\", \"Display Settings\", \"Notepad\", \"Calculator\", \"Spotify\"), website name (e.g. \"YouTube\"), URL (e.g. \"https://www.youtube.com\"), or file/folder path. Always use open instead of telling the user how to open it.",
            json!({ "type": "object", "properties": { "target": { "type": "string", "description": "App name, website name, URL, or path" } }, "required": ["target"] })),
        ("focus", "Bring an already-open app window to the front by app/process name or window title.",
            json!({ "type": "object", "properties": { "app": { "type": "string", "description": "App/process name or window title" } }, "required": ["app"] })),
        ("navigate", "Find and open a named destination inside an app (e.g. Discord person/channel via quick switcher).",
            json!({ "type": "object", "properties": { "app": { "type": "string" }, "target": { "type": "string" } }, "required": ["app", "target"] })),
        ("windows", "List the open app windows.",
            json!({ "type": "object", "properties": {}, "required": [] })),
        ("screen", "Take a fresh screenshot of the screen so you can see it.",
            json!({ "type": "object", "properties": {}, "required": [] })),
        ("game_observe", "Observe a visible video game with 1–3 timestamped screenshots. Use for HUD/objectives and changes over time; read-only, on demand. Default 2 frames 600ms apart. Requires a vision model.",
            json!({"type":"object","properties":{"frames":{"type":"integer","minimum":1,"maximum":3},"intervalMs":{"type":"integer","minimum":250,"maximum":1500}},"required":[]})),
        ("game_knowledge", "Read a relevant profile from the 50-game PC knowledge library. query is a game name/alias, or list for the catalog. Knowledge is not verified screen identity.",
            json!({"type":"object","properties":{"query":{"type":"string","minLength":1,"maxLength":256}},"required":["query"]})),
        ("screen_text", "Read visible text on screen with each line's 0..1 coordinates via WinRT OCR.",
            json!({ "type": "object", "properties": { "filter": { "type": "string", "description": "Optional text filter" } }, "required": [] })),
        ("click_text", "Click visible text on screen (button, link, menu item, video title in the browser). For long titles pass the first several words as shown on screen.",
            json!({ "type": "object", "properties": { "text": { "type": "string" }, "nth": { "type": "number" }, "button": { "type": "string", "enum": ["left", "right"] }, "double": { "type": "boolean" } }, "required": ["text"] })),
        ("ui_list", "List named UI Automation controls (buttons, fields, menus, live values, and 0..1 coordinates) of the front or specified window.",
            json!({ "type": "object", "properties": { "filter": { "type": "string" }, "app": { "type": "string", "description": "Optional app/window name to inspect" } }, "required": [] })),
        ("ui_click", "Click or invoke a named UI control (button, menu item, tab, link, checkbox) via UI Automation with automatic OCR fallback.",
            json!({ "type": "object", "properties": { "name": { "type": "string" }, "type": { "type": "string" }, "app": { "type": "string", "description": "Optional app/window name to target" } }, "required": ["name"] })),
        ("ui_type", "Focus a named UI input field and enter text into it.",
            json!({ "type": "object", "properties": { "name": { "type": "string" }, "text": { "type": "string" }, "app": { "type": "string", "description": "Optional app/window name to target" } }, "required": ["name", "text"] })),
        ("click", "Click at a screen position (fractions 0.0 to 1.0).",
            json!({ "type": "object", "properties": { "x": frac("Horizontal"), "y": frac("Vertical"), "button": { "type": "string", "enum": ["left", "right"] }, "double": { "type": "boolean" } }, "required": ["x", "y"] })),
        ("drag", "Press and drag the mouse smoothly from (fromX, fromY) to (toX, toY) using 0.0 to 1.0 screen fractions (for sliders, resizing, drag-and-drop, or canvas strokes).",
            json!({ "type": "object", "properties": { "fromX": frac("Start horizontal"), "fromY": frac("Start vertical"), "toX": frac("End horizontal"), "toY": frac("End vertical") }, "required": ["fromX", "fromY", "toX", "toY"] })),
        ("type", "Type text into the focused window. Pass app when targeting a specific window.",
            json!({ "type": "object", "properties": { "text": { "type": "string" }, "app": { "type": "string" } }, "required": ["text"] })),
        ("key", "Press a key or shortcut, e.g. \"enter\", \"esc\", \"tab\", \"ctrl+s\", \"ctrl+t\", \"alt+f4\".",
            json!({ "type": "object", "properties": { "keys": { "type": "string" }, "app": { "type": "string" } }, "required": ["keys"] })),
        ("scroll", "Scroll the mouse wheel (negative = down, positive = up), optionally at (x, y).",
            json!({ "type": "object", "properties": { "amount": { "type": "number" }, "x": frac("Optional horizontal"), "y": frac("Optional vertical") }, "required": ["amount"] })),
        ("move", "Move the mouse pointer without clicking.",
            json!({ "type": "object", "properties": { "x": frac("Horizontal"), "y": frac("Vertical") }, "required": ["x", "y"] })),
        ("clipboard", "Read or write the Windows system clipboard text.",
            json!({ "type": "object", "properties": { "action": { "type": "string", "enum": ["read", "write"] }, "text": { "type": "string", "description": "Text to copy when action is write" } }, "required": ["action"] })),
        ("wait", "Wait 1 to 10 seconds for an app or page to load.",
            json!({ "type": "object", "properties": { "seconds": { "type": "number" } }, "required": ["seconds"] })),
        ("run", "Run a PowerShell command and get its output.",
            json!({ "type": "object", "properties": { "cmd": { "type": "string" } }, "required": ["cmd"] })),
        ("power", "Shut down, restart, sleep, lock, or log off the PC.",
            json!({ "type": "object", "properties": { "action": { "type": "string", "enum": ["shutdown", "restart", "sleep", "lock", "logoff"] } }, "required": ["action"] })),
        ("read", "Read a text file (~ = home).",
            json!({ "type": "object", "properties": { "path": { "type": "string" } }, "required": ["path"] })),
        ("list", "List a folder (~ = home).",
            json!({ "type": "object", "properties": { "path": { "type": "string" } }, "required": ["path"] })),
        ("write", "Write a text file (standalone files save to ~/Downloads, project files to ~/Documents/<project>) and register it.",
            json!({ "type": "object", "properties": { "name": { "type": "string" }, "path": { "type": "string" }, "content": { "type": "string" } }, "required": ["content"] })),
        ("web_fetch", "Fetch a public HTTP/HTTPS web page and extract its title, top links, and readable text.",
            json!({ "type": "object", "properties": { "url": { "type": "string" } }, "required": ["url"] })),
        ("search_web", "Search the web by query in the background (without opening a browser window) and return top result titles, URLs, and snippets.",
            json!({ "type": "object", "properties": { "query": { "type": "string", "description": "Web search query" } }, "required": ["query"] })),
        ("browser", "Read web pages in the background (open/observe/extract) and follow a snapshot link (click opens its URL in the user's browser). Cannot click inside the visible browser window — use click_text for that.",
            json!({ "type": "object", "properties": { "action": { "type": "string", "enum": ["tabs", "open", "observe", "extract", "click", "keep", "finish", "close"] }, "url": { "type": "string" }, "tabId": { "type": "number" }, "ref": { "type": "string" }, "why": { "type": "string" } }, "required": ["action"] })),
        ("skill", "Read a specialized playbook or reference. Use reverse-engineer-anything for RE. Follow nextOffset for remaining pages.",
            json!({ "type": "object", "properties": { "name": { "type": "string" }, "resource": { "type": "string", "description": "Resource returned by skill, default SKILL.md" }, "offset": { "type": "integer", "minimum": 0 } }, "required": ["name"] })),
        ("memory", "Save a fact/preference to persistent memory (`action: \"add\"`, `fact: \"...\"`) or search saved memories (`action: \"search\"`, `query: \"...\"`).",
            json!({ "type": "object", "properties": { "action": { "type": "string", "enum": ["add", "save", "search", "list"] }, "fact": { "type": "string" }, "query": { "type": "string" } }, "required": [] })),
        ("routine", "Create, list, pause, remove, or run a recurring local scheduled routine (`action: \"create\"`, `name`, `prompt`, `schedule` like \"every day at 08:30\").",
            json!({ "type": "object", "properties": { "action": { "type": "string", "enum": ["create", "list", "pause", "remove", "run"] }, "id": { "type": "string" }, "name": { "type": "string" }, "prompt": { "type": "string" }, "schedule": { "type": "string" } }, "required": ["action"] })),
        ("spotify", "Control Spotify silently in the background without opening or focusing its window. `play` with a `query` plays that song (or opens Spotify search if only the desktop app is linked, then click the top result), `play` without a query resumes, plus pause/next/previous/now. ALWAYS use this instead of open/click/key tools for music on Spotify.",
            json!({ "type": "object", "properties": { "action": { "type": "string", "enum": ["play", "pause", "next", "previous", "now"] }, "query": { "type": "string", "description": "Song and/or artist to play" } }, "required": ["action"] })),
        ("discord", "Drive the Discord DESKTOP app like a person would — works for DMs, group chats, server channels, anything the user can see. Reuses the open Discord window (restores it from the tray; never relaunches). `send`: type `message` and press Enter — with `to` it first jumps there via the quick switcher (`kind`: dm|channel|voice|server sets the @/#/!/* prefix); WITHOUT `to` it writes into the chat that is open right now (\"this chat\"). `draft` types without sending. `read` returns the visible messages (optionally after jumping `to`). Also goto, search (`query`), edit_last, mute, deafen, mark_read, unread. Prefer this over open/click/type for anything in Discord.",
            json!({ "type": "object", "properties": { "action": { "type": "string", "enum": ["open", "goto", "send", "draft", "read", "search", "edit_last", "mute", "deafen", "mark_read", "unread"] }, "to": { "type": "string", "description": "Person, channel, or server name exactly as shown in Discord. Omit to use the chat that is already open." }, "kind": { "type": "string", "enum": ["dm", "channel", "voice", "server", "any"] }, "message": { "type": "string", "description": "Message text; newlines stay in one message" }, "query": { "type": "string" } }, "required": ["action"] })),
        ("office", "Full control of Microsoft Word, Excel, PowerPoint and Outlook through Office's own automation — works in the background and edits the document the user ALREADY has open (opens Office only if it isn't running). Always start with `status` to see what's open. Word: new, open(path), read, write(text, style heading1|heading2|heading3|title|subtitle|normal|bullet|numbered|quote, bold, italic, size, font, color #hex, align, at end|cursor), replace(find, replace), table(cells), page_break, save(path .docx/.pdf/.txt). Excel: new, open, read(sheet, range), write(range start cell, values 2D — strings starting with = are formulas, bold_header), add_sheet(sheet), chart(range, chart_type column|bar|line|pie|scatter|area|doughnut, title), format(range, bold, fill #hex, color #hex, number_format, borders, autofit), sort(range, key, descending), save(path .xlsx/.csv/.pdf). PowerPoint: new, open, read, add_slide(title, body array of bullets, notes, layout title|content|two_column|title_only|blank, image path), set_text(slide, title, body), image(slide, image), delete_slide(slide), theme(path), goto(slide), present(slide), next, previous, end_show, save(path .pptx/.pdf). Outlook: status, inbox(count), read(index), calendar(days), draft(to, subject, body — opens for the user to send), event(subject, start, minutes, location). Anything else: action `script` with PowerShell `script` using the live COM objects ($w/$doc Word, $x/$wb/$ws Excel, $p/$pres PowerPoint, $o/$ns Outlook).",
            serde_json::from_str(OFFICE_SCHEMA).unwrap_or_else(|_| json!({ "type": "object" }))),
        ("rewrite", "Wispr-Flow-style rewriting. Rewrites text in a style and COPIES the result to the clipboard (optionally pastes it over the user's selection). style: prompt = turn rough words into a clear, effective prompt for an AI (never answers it); smarter = sharper and more articulate but still human; humanize = make AI-sounding text read like a person wrote it; polish = fix grammar/filler, keep their voice; shorter; formal; casual; friendly; email. source: text (default, pass the words in `text`), clipboard, or selection (what's highlighted in the focused app). Use this for every rewrite/rephrase/improve-my-prompt request.",
            json!({ "type": "object", "properties": { "style": { "type": "string", "enum": ["prompt", "smarter", "humanize", "polish", "shorter", "formal", "casual", "friendly", "email"] }, "text": { "type": "string", "description": "The user's words to rewrite (without the command part)" }, "source": { "type": "string", "enum": ["text", "clipboard", "selection"] }, "paste": { "type": "boolean", "description": "Paste the result into the focused app, replacing the selection" }, "instruction": { "type": "string", "description": "Optional extra direction, e.g. 'for a Midjourney image' or 'keep it under 50 words'" } }, "required": ["style"] })),
        ("integration", "Use any app the user connected in Integrations (Gmail, GitHub, Notion, Linear, Slack, Google Calendar/Drive/Docs, Obsidian, Discord, Todoist, Jira, HubSpot, etc.). Call `list_connected` to see connected apps, `list_actions` with `app` to discover available tool slugs, or `run` with `app`, `tool_action`, and `arguments`.",
            json!({ "type": "object", "properties": { "action": { "type": "string", "enum": ["list_connected", "list_actions", "run"] }, "app": { "type": "string", "description": "App name or slug e.g. github, gmail, notion, slack, obsidian" }, "tool_action": { "type": "string", "description": "Action slug from list_actions (or list/search/read/write/repos/issues/send/tasks)" }, "arguments": { "type": "object", "description": "Arguments JSON object for the action" } }, "required": ["action"] })),
        ("draw", "Draw colorful hand-painted marks and sketches directly over the user's real PC screen (arrow, line, box, circle, highlight, ring, text with 0..1 screen coords). Example shapes: [{\"op\":\"box\",\"at\":[0.2,0.3],\"size\":[0.25,0.14],\"color\":\"blue\",\"label\":\"Active Input\"},{\"op\":\"arrow\",\"from\":[0.45,0.37],\"to\":[0.6,0.37],\"color\":\"peach\",\"label\":\"routes to\"}].",
            json!({ "type": "object", "properties": { "shapes": { "type": "array", "description": "Shapes to draw over the screen", "items": item_schema.clone() } }, "required": ["shapes"] })),
        ("point", "Point at a UI control or text on screen with an arrow and pulsing ring (using UIA/OCR plus optional 0..1 x/y fallback).",
            json!({ "type": "object", "properties": { "text": { "type": "string" }, "label": { "type": "string" }, "x": frac("Optional fallback X"), "y": frac("Optional fallback Y") }, "required": ["text"] })),
        ("guide", "Start an interactive step-by-step screen walkthrough.",
            json!({ "type": "object", "properties": { "goal": { "type": "string" }, "openApp": { "type": "string" } }, "required": ["goal"] })),
        ("board", "Draw a rich animated hand-drawn diagram on pip's floating whiteboard card. ALWAYS call this tool whenever the user says 'explain...', asks how a concept/system works, asks to use a whiteboard, or says 'draw' / 'diagram' / 'sketch'. Pass 5-9 shapes in `shapes`: 3-5 colored boxes ({\"op\":\"box\",\"at\":[x,y],\"size\":[0.22,0.14],\"color\":\"blue|purple|coral|green\",\"label\":\"Stage Title\",\"sub\":\"1-line detail\",\"title\":\"Diagram Title\"}) on a clean grid (e.g. x in 0.08, 0.39, 0.70; y in 0.22, 0.54) connected by labeled arrows ({\"op\":\"arrow\",\"from\":[x1,y1],\"to\":[x2,y2],\"color\":\"peach\",\"label\":\"verb\"}).",
            json!({ "type": "object", "properties": { "shapes": { "type": "array", "description": "Diagram shapes laid out on the 0..1 whiteboard canvas", "items": item_schema } }, "required": ["shapes"] })),
        ("job", "Spawn an autonomous colored background blob agent (research, code, deploy, ops) to handle multi-step research, coding, or file deliverables asynchronously.",
            json!({ "type": "object", "properties": { "task": { "type": "string" }, "name": { "type": "string" }, "role": { "type": "string", "enum": ["research", "code", "deploy", "ops", "red", "yellow", "green", "orange"] } }, "required": ["task"] })),
    ]
}

fn agent_only_defs() -> Vec<(&'static str, &'static str, Value)> {
    vec![
        ("stat", "Inspect file existence, size, and modified time.",
            json!({ "type": "object", "properties": { "path": { "type": "string" } }, "required": ["path"] })),
        ("artifact", "Register an existing created file as a task deliverable.",
            json!({ "type": "object", "properties": { "path": { "type": "string" } }, "required": ["path"] })),
    ]
}

fn select_schema_defs(is_agent: bool, hint: Option<&str>) -> Vec<(&'static str, &'static str, Value)> {
    let mut defs = schema_defs();
    if is_agent {
        defs.retain(|(n, _, _)| !["draw", "point", "guide", "board", "job"].contains(n));
        defs.extend(agent_only_defs());
        return defs;
    }
    let Some(raw) = hint.map(|s| s.trim()).filter(|s| !s.is_empty()) else {
        return defs;
    };
    let lower = raw.to_lowercase();
    let is_board = wants_board(raw);
    let is_game = regex::Regex::new(r"(?i)\b(game|minecraft|roblox|steam|valorant|fortnite|league|cs2|dota|elden|hud|fps|rpg|boss|quest|craft|inventory)\b")
        .unwrap()
        .is_match(&lower);
    let is_screen = regex::Regex::new(r"(?i)\b(screen|display|desktop|cursor|pointer|mouse|hover|point|spot|locate|where(?:'?s| is)|walk\s*me|guide\s*me|step\s+by\s+step|annotate|highlight|look\s+at|what(?:'s| is)\s+(?:this|on\s+my\s+screen|under))\b")
        .unwrap()
        .is_match(&lower);
    let is_pc = regex::Regex::new(r"(?i)\b(open|launch|start|focus|switch\s+to|window|click|press|tap|type|write|paste|key|shortcut|scroll|drag|move|clipboard|copy|notepad|calc|calculator|settings|explorer|button|menu|tab|field|box|shutdown|restart|sleep|lock|logoff|discord|spotify|youtube|chrome|edge|firefox)\b")
        .unwrap()
        .is_match(&lower);
    let is_web_or_file = regex::Regex::new(r"(?i)\b(file|folder|dir|directory|read|write|save|list|run|cmd|command|powershell|terminal|code|build|search|web|url|http|browser|website|research|compare|summarize|analyze|report|draft|background|parallel|job|task|routine|schedule|remind|skill|memory|remember|youtube|google|github|reddit)\b|https?://")
        .unwrap()
        .is_match(&lower);
    let is_music = regex::Regex::new(r"(?i)\b(spotify|music|songs?|tracks?|playlists?|albums?|artists?|play(?:ing)?|pause|resume|skip|next\s+song|previous\s+song|loop|repeat)\b")
        .unwrap()
        .is_match(&lower);
    let is_integration = regex::Regex::new(r"(?i)\b(gmail|email|inbox|mail|calendar|meeting|event|github|gitlab|repo|pull\s+request|issue|notion|obsidian|vault|linear|jira|confluence|slack|discord|trello|todoist|asana|clickup|airtable|hubspot|salesforce|stripe|supabase|drive|docs|sheets|zoom|dropbox|zendesk|canva|figma|miro|monday|coda|basecamp|attio|webflow|intercom|paypal|square|sentry|klaviyo|brevo|mailchimp|contentful|fireflies|wix|posthog|zapier|whatsapp|outlook|teams|vercel|hugging|connected\s+apps?|integrations?|messages?|dms?|channels?|pages?)\b")
        .unwrap()
        .is_match(&lower);

    // Pure whiteboard/diagram turn: send only a tiny focused toolset (~85% fewer tool tokens)
    if is_board && !is_screen && !is_pc && !is_game {
        defs.retain(|(n, _, _)| ["board", "search_web", "memory", "job"].contains(n));
        return defs;
    }

    let mut keep: std::collections::HashSet<&'static str> =
        ["open", "focus", "windows", "screen", "wait", "memory", "job", "integration"].into_iter().collect();

    if is_board {
        keep.insert("board");
    }
    if is_screen {
        for t in ["draw", "point", "guide", "screen_text", "click_text", "ui_list", "ui_click"] {
            keep.insert(t);
        }
    }
    if is_pc || (!is_board && !is_web_or_file && !is_screen && !is_game) {
        for t in [
            "screen_text", "click_text", "ui_list", "ui_click", "ui_type",
            "click", "drag", "type", "key", "scroll", "move", "clipboard",
            "navigate", "power", "write", "run",
        ] {
            keep.insert(t);
        }
    }
    if is_web_or_file {
        for t in ["run", "read", "list", "write", "search_web", "web_fetch", "browser", "skill", "routine"] {
            keep.insert(t);
        }
    }
    if is_game {
        keep.insert("game_observe");
        keep.insert("game_knowledge");
    }
    if is_music {
        for t in ["spotify", "click_text", "screen_text"] {
            keep.insert(t);
        }
    }
    if is_integration {
        keep.insert("integration");
    }
    if regex::Regex::new(r"(?i)\bdiscord|\b(dms?|server|channel|chat)\b").unwrap().is_match(&lower) {
        keep.insert("discord");
    }
    if regex::Regex::new(r"(?i)\b(word|excel|power\s?point|outlook|office|docx?|xlsx?|pptx?|spreadsheet|workbook|worksheet|slides?|deck|presentation|document|essay|letter|resume|cv|invoice|budget|formula|cells?|columns?|rows?|chart|inbox|e-?mails?|calendar)\b").unwrap().is_match(&lower) {
        keep.insert("office");
    }

    if wants_rewrite(&lower) {
        keep.insert("rewrite");
        keep.insert("clipboard");
    }

    defs.retain(|(n, _, _)| keep.contains(n));
    defs
}

/// "make my prompt better", "make this sound smarter", "rephrase", "proofread"...
pub fn wants_rewrite(text: &str) -> bool {
    regex::Regex::new(r"(?i)\b(prompts?|rewrite|re-?word|rephrase|paraphrase|proofread|polish|humani[sz]e|sound\s+(?:smarter|better|human|more|less|professional|natural)|more\s+(?:formal|casual|professional|concise|human)|shorten|make\s+(?:it|this)\s+(?:shorter|better|clearer)|fix\s+(?:my|the|this)\s+(?:grammar|wording|sentence|message|text)|word\s+(?:this|it)\s+better)\b")
        .map(|re| re.is_match(text))
        .unwrap_or(false)
}

pub fn openai_tools_for(is_agent: bool, hint: Option<&str>) -> Value {
    let defs = select_schema_defs(is_agent, hint);
    Value::Array(
        defs.into_iter()
            .map(|(name, desc, params)| {
                json!({
                    "type": "function",
                    "function": { "name": name, "description": desc, "parameters": params }
                })
            })
            .collect(),
    )
}

pub fn anthropic_tools_for(is_agent: bool, hint: Option<&str>) -> Value {
    let defs = select_schema_defs(is_agent, hint);
    let len = defs.len();
    Value::Array(
        defs.into_iter()
            .enumerate()
            .map(|(idx, (name, desc, params))| {
                let mut obj = json!({ "name": name, "description": desc, "input_schema": params });
                // Mark the last tool definition with Anthropic ephemeral prompt caching
                // so the entire tool catalog is cached across rounds and turns.
                if idx + 1 == len {
                    obj["cache_control"] = json!({ "type": "ephemeral" });
                }
                obj
            })
            .collect(),
    )
}

pub fn needs_tools(text: &str) -> bool {
    if wants_rewrite(text) {
        return true;
    }
    let re = regex::Regex::new(r"(?i)\b(file|folder|director(?:y|ies)|computer|browser|website|youtube|google|github|reddit|spotify|music|songs?|playlists?|albums?|play(?:ing)?|pause|resume|skip|discord|vs\s?code|visual\s+studio|steam|slack|notion|obsidian|gmail|linear|jira|confluence|trello|todoist|asana|clickup|airtable|hubspot|salesforce|stripe|supabase|gitlab|zoom|dropbox|zendesk|canva|figma|miro|monday|coda|basecamp|attio|webflow|intercom|paypal|square|sentry|klaviyo|brevo|mailchimp|contentful|fireflies|wix|posthog|zapier|whatsapp|outlook|teams|vercel|integrations?|connected|messages?|dms?|channels?|pages?|word|excel|power\s?point|office|docx?|xlsx?|pptx?|spreadsheets?|workbook|slides?|deck|presentation|documents?|chrome|edge|firefox|terminal|powershell|cmd|task\s+manager|calculat(?:e|or)|settings|notepad|explorer|windows?|apps?|volume|wi-?fi|bluetooth|ram|cpu|disk|process(?:es)?|screen|cursor|pointer|mouse|hover(?:ing)?|drag|scroll|clipboard|copy|click|press|tap|select|toggle|check|button|menu|tab|bar|icon|field|type|paste|note|focus|switch\s+to|execute|save|write|download|email|inbox|calendar|open|launch|start|run|search|research|compare|summarize|analyze|monitor|background|parallel|job|task|find|install|create|make|build|draft|report|remember|memor(?:y|ies)|routine|schedule|remind|games?|library|mcp|look at|what'?s (?:on|this|happening|under)|explain (?:this|the screen|what'?s happening))\b|https?://").unwrap();
    re.is_match(text)
}

pub fn wants_visual(text: &str) -> bool {
    let re = regex::Regex::new(r"(?i)\b(draw|diagram|whiteboard|sketch|chart|graph|table|matrix|flow\s?chart|architecture|pipeline|workflow|mechanism|visualize|break\s+down|compare|teach\s+me|what\s+happens\s+when|timeline|lifecycle|point|spot|locate|where(?:'?s| is| are)|how (?:do|to|does|can)|explain|walk me through|guide me|step by step|show me|illustrate|highlight|map out)\b|\bdraw\s*\*").unwrap();
    re.is_match(text)
}

pub fn wants_board(text: &str) -> bool {
    let t = text.trim();
    if t.is_empty() {
        return false;
    }
    let screen_only = regex::Regex::new(r"(?i)\bexplain\s+(?:what(?:'s|\s+is)\s+(?:on\s+(?:my|the)\s+screen|this\s+on\s+screen|happening\s+on\s+(?:my|the)\s+screen)|my\s+screen)\b").unwrap();
    let explicit_board = regex::Regex::new(r"(?i)\b(whiteboard|diagram|flow\s?chart|sketch|visualize|illustrate|map\s+out|architecture)\b").unwrap();
    if screen_only.is_match(t) && !explicit_board.is_match(t) {
        return false;
    }
    let re = regex::Regex::new(r"(?i)\b(explain(?:s|ed|ing)?|whiteboard|diagram|sketch|chart|graph|table|matrix|flow\s?chart|architecture|pipeline|workflow|mechanism|visualize|break\s+down|teach\s+me|what\s+happens\s+when|timeline|lifecycle|illustrate|map\s+out|how\s+(?:does|do|is|are)\s+.+?\s+work(?:s|ing)?|what\s+(?:is|are)\s+.+?\s+and\s+how)\b|^\s*draw\b|\bdraw\s*\*|\b(?:draw|sketch|show)\s+(?:it|this|that|me|a|an|the|on)\b").unwrap();
    re.is_match(t)
}

pub fn is_short_board_followup(text: &str) -> bool {
    let t = text.trim();
    if t.chars().count() > 64 {
        return false;
    }
    let re = regex::Regex::new(r"(?i)^(?:can\s+you\s+|could\s+you\s+|please\s+|now\s+)?(?:use\s+(?:a|the)\s+whiteboard|put\s+(?:it|that|this)\s+on\s+(?:a|the)\s+whiteboard|on\s+(?:a|the)\s+whiteboard|whiteboard(?:\s+please|\s+it)?|draw\s*\*?|draw\s+(?:it|that|this)|diagram(?:\s+it|\s+that)?|sketch\s+(?:it|that))[.!?\s\*]*$").unwrap();
    re.is_match(t)
}

pub fn is_desktop_tool(name: &str) -> bool {
    ["click", "move", "drag", "type", "key", "scroll", "open", "focus", "navigate", "ui_click", "ui_type", "click_text", "discord"].contains(&name)
}

pub fn is_mutator(name: &str, args: &Value) -> bool {
    if name == "browser" {
        let act = args.get("action").and_then(|v| v.as_str()).unwrap_or("");
        return !["observe", "extract", "tabs"].contains(&act);
    }
    if name == "clipboard" {
        return args.get("action").and_then(|v| v.as_str()) == Some("write");
    }
    if name == "discord" {
        let act = args.get("action").and_then(|v| v.as_str()).unwrap_or("");
        return !["read", "search", "open"].contains(&act);
    }
    if name == "rewrite" {
        return args.get("paste").and_then(|v| v.as_bool()).unwrap_or(false);
    }
    if name == "office" {
        let act = args.get("action").and_then(|v| v.as_str()).unwrap_or("");
        return !["status", "read", "inbox", "calendar"].contains(&act);
    }
    ["open", "click", "drag", "type", "key", "ui_click", "ui_type", "click_text", "scroll", "run", "power", "write", "navigate"].contains(&name)
}

pub fn action_label(name: &str, args: &Value) -> String {
    let s = |k: &str| args.get(k).and_then(|v| v.as_str()).unwrap_or("").chars().take(40).collect::<String>();
    match name {
        "open" => format!("opening {}", s("target")),
        "focus" => format!("switching to {}", s("app")),
        "navigate" => format!("finding {} in {}", s("target"), s("app")),
        "discord" => match s("action").as_str() {
            "send" => if s("to").is_empty() { "messaging in Discord".into() } else { format!("messaging {} on Discord", s("to")) },
            "read" => "reading Discord".into(),
            a => format!("Discord: {}", a),
        },
        "office" => format!("{} in {}", s("action").replace('_', " "), s("app")),
        "rewrite" => match s("style").as_str() {
            "prompt" => "improving your prompt".into(),
            "smarter" => "making it sound sharper".into(),
            "humanize" => "making it sound human".into(),
            st => format!("rewriting ({})", if st.is_empty() { "polish" } else { st }),
        },
        "click_text" => format!("clicking \"{}\"", s("text")),
        "ui_click" => format!("clicking {}", s("name")),
        "type" | "ui_type" => "typing".into(),
        "key" => format!("pressing {}", s("keys")),
        "click" => "clicking".into(),
        "drag" => "dragging".into(),
        "scroll" => "scrolling".into(),
        "move" => "moving the pointer".into(),
        "clipboard" => {
            if s("action") == "write" { "copying to clipboard".into() } else { "reading clipboard".into() }
        }
        "screen_text" => "reading the screen".into(),
        "ui_list" => "looking at the window".into(),
        "run" => "running a command".into(),
        "power" => format!("{} the PC", s("action")),
        "read" | "list" => "reading files".into(),
        "write" => {
            let n = if s("name").is_empty() { s("path") } else { s("name") };
            format!("writing {}", n)
        }
        "browser" => format!("browser: {}", s("action")),
        "draw" => "pointing on screen".into(),
        "point" => format!("pointing at {}", s("text")),
        "guide" => format!("guiding · {}", s("goal")),
        "web_fetch" => format!("reading {}", s("url")),
        "board" => "sketching on the whiteboard".into(),
        "job" => {
            let n = s("name");
            if n.is_empty() { "starting an agent".into() } else { format!("starting an agent · {}", n) }
        }
        "spotify" => format!("Spotify · {}", s("action")),
        "integration" => {
            let app = s("app");
            let act = s("tool_action");
            if !app.is_empty() && !act.is_empty() {
                format!("{} · {}", app, act)
            } else if !app.is_empty() {
                format!("checking {}", app)
            } else {
                "checking integrations".into()
            }
        }
        "wait" => "waiting".into(),
        _ => name.to_string(),
    }
}

fn as_num(v: &Value) -> Option<f64> {
    if let Some(n) = v.as_f64() {
        return Some(n);
    }
    if let Some(s) = v.as_str() {
        return s.trim().trim_end_matches('%').trim_end_matches("px").parse::<f64>().ok();
    }
    None
}

fn scale_coord(n: f64) -> f64 {
    if n.abs() > 100.0 {
        n / 1000.0
    } else if n.abs() > 1.2 {
        n / 100.0
    } else {
        n
    }
}

fn parse_pair(v: Option<&Value>, is_size: bool) -> Option<[f64; 2]> {
    let val = v?;
    let (raw_a, raw_b) = match val {
        Value::Array(arr) if arr.len() >= 2 => (as_num(&arr[0])?, as_num(&arr[1])?),
        Value::Object(obj) => {
            let a = if is_size {
                obj.get("w")
                    .or_else(|| obj.get("width"))
                    .or_else(|| obj.get("x"))
                    .and_then(as_num)?
            } else {
                obj.get("x")
                    .or_else(|| obj.get("left"))
                    .or_else(|| obj.get("cx"))
                    .and_then(as_num)?
            };
            let b = if is_size {
                obj.get("h")
                    .or_else(|| obj.get("height"))
                    .or_else(|| obj.get("y"))
                    .and_then(as_num)?
            } else {
                obj.get("y")
                    .or_else(|| obj.get("top"))
                    .or_else(|| obj.get("cy"))
                    .and_then(as_num)?
            };
            (a, b)
        }
        _ => return None,
    };
    if !raw_a.is_finite() || !raw_b.is_finite() {
        return None;
    }
    let a = scale_coord(raw_a);
    let b = scale_coord(raw_b);
    if is_size {
        if a > 0.0 && a <= 1.2 && b > 0.0 && b <= 1.2 {
            Some([a, b])
        } else {
            None
        }
    } else if (-0.25..=1.25).contains(&a) && (-0.25..=1.25).contains(&b) {
        Some([a, b])
    } else {
        None
    }
}

pub fn normalize_draw_shape(c: &Value) -> Option<Value> {
    normalize_draw_shape_indexed(c, 0)
}

pub fn normalize_draw_shape_indexed(c: &Value, idx: usize) -> Option<Value> {
    let obj = c.as_object()?;
    let raw_op = obj
        .get("op")
        .or_else(|| obj.get("type"))
        .or_else(|| obj.get("shape"))
        .or_else(|| obj.get("kind"))
        .or_else(|| obj.get("action"))
        .or_else(|| obj.get("element"))
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_lowercase());

    let has_endpoints = obj.contains_key("from")
        || obj.contains_key("to")
        || obj.contains_key("start")
        || obj.contains_key("end")
        || obj.contains_key("source")
        || obj.contains_key("target")
        || (obj.contains_key("x1") && obj.contains_key("x2"));

    let mut is_title_op = false;
    let op = match raw_op.as_deref() {
        Some("rect" | "rectangle" | "card" | "block" | "panel" | "step" | "stage" | "component" | "container" | "layer") => "box".to_string(),
        Some("connector" | "flow" | "edge" | "link" | "connection" | "pointer" | "vector") => "arrow".to_string(),
        Some("segment" | "divider" | "rule") => "line".to_string(),
        Some("dot" | "point" | "ellipse" | "oval" | "orb" | "sphere") => "circle".to_string(),
        Some("title" | "header" | "heading" | "subtitle" | "caption") => {
            is_title_op = true;
            "text".to_string()
        }
        Some("note" | "postit") => "sticky".to_string(),
        Some("speech" | "tooltip" | "annotation") => "callout".to_string(),
        Some("checkmark" | "ok" | "yes") => "check".to_string(),
        Some("xmark" | "no" | "error") => "cross".to_string(),
        Some(other) if !other.is_empty() => other.to_string(),
        _ => {
            if has_endpoints {
                "arrow".to_string()
            } else if obj.contains_key("cells") || obj.contains_key("rows") || obj.contains_key("headers") {
                "table".to_string()
            } else if obj.contains_key("r") || obj.contains_key("radius") {
                "circle".to_string()
            } else if obj.contains_key("label") || obj.contains_key("name") || obj.contains_key("size") || obj.contains_key("w") || obj.contains_key("width") || obj.contains_key("sub") {
                "box".to_string()
            } else if obj.contains_key("text") || obj.contains_key("content") || obj.contains_key("title") {
                is_title_op = obj.contains_key("title") && !obj.contains_key("text");
                "text".to_string()
            } else {
                return None;
            }
        }
    };

    let mut out = obj.clone();
    out.insert("op".into(), json!(op));

    let primary_text = obj
        .get("label")
        .or_else(|| obj.get("text"))
        .or_else(|| obj.get("name"))
        .or_else(|| obj.get("heading"))
        .or_else(|| obj.get("header"))
        .or_else(|| obj.get("content"))
        .or_else(|| if is_title_op || idx > 0 { obj.get("title") } else { None })
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    let sub_text = obj
        .get("sub")
        .or_else(|| obj.get("subtitle"))
        .or_else(|| obj.get("description"))
        .or_else(|| obj.get("detail"))
        .or_else(|| obj.get("body"))
        .or_else(|| obj.get("note"))
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    if let Some(ref lbl) = primary_text {
        if !out.contains_key("label") && op != "text" {
            out.insert("label".into(), json!(lbl));
        }
        if is_title_op && !out.contains_key("title") {
            out.insert("title".into(), json!(lbl));
        }
    }
    if let Some(ref sub) = sub_text {
        out.insert("sub".into(), json!(sub));
    }

    let norm_r = |v: Option<&Value>, def: f64| -> f64 {
        let Some(mut r) = v.and_then(as_num) else { return def };
        if !r.is_finite() || r <= 0.0 {
            return def;
        }
        if r > 100.0 {
            r /= 1000.0;
        } else if r > 1.0 {
            r /= 100.0;
        }
        r.clamp(0.01, 0.5)
    };

    let find_at = || -> Option<[f64; 2]> {
        parse_pair(
            obj.get("at")
                .or_else(|| obj.get("pos"))
                .or_else(|| obj.get("position"))
                .or_else(|| obj.get("center"))
                .or_else(|| obj.get("point"))
                .or_else(|| obj.get("coords"))
                .or_else(|| obj.get("location")),
            false,
        )
        .or_else(|| parse_pair(Some(c), false))
    };

    let auto_grid_at = |i: usize| -> [f64; 2] {
        let col = i % 3;
        let row = (i / 3).min(2);
        [0.08 + (col as f64) * 0.30, 0.22 + (row as f64) * 0.26]
    };

    let find_size = |def: [f64; 2]| -> [f64; 2] {
        parse_pair(
            obj.get("size")
                .or_else(|| obj.get("dimensions"))
                .or_else(|| obj.get("dim"))
                .or_else(|| obj.get("bounds")),
            true,
        )
        .or_else(|| {
            let w = obj.get("w").or_else(|| obj.get("width")).and_then(as_num)?;
            let h = obj.get("h").or_else(|| obj.get("height")).and_then(as_num)?;
            parse_pair(Some(&json!([w, h])), true)
        })
        .unwrap_or(def)
    };

    let find_from = || -> Option<[f64; 2]> {
        parse_pair(
            obj.get("from")
                .or_else(|| obj.get("start"))
                .or_else(|| obj.get("source"))
                .or_else(|| obj.get("p1"))
                .or_else(|| c.pointer("/points/0")),
            false,
        )
        .or_else(|| {
            let x1 = obj.get("x1").or_else(|| obj.get("fromX")).and_then(as_num)?;
            let y1 = obj.get("y1").or_else(|| obj.get("fromY")).and_then(as_num)?;
            parse_pair(Some(&json!([x1, y1])), false)
        })
    };

    let find_to = || -> Option<[f64; 2]> {
        parse_pair(
            obj.get("to")
                .or_else(|| obj.get("end"))
                .or_else(|| obj.get("target"))
                .or_else(|| obj.get("p2"))
                .or_else(|| c.pointer("/points/1")),
            false,
        )
        .or_else(|| {
            let x2 = obj.get("x2").or_else(|| obj.get("toX")).and_then(as_num)?;
            let y2 = obj.get("y2").or_else(|| obj.get("toY")).and_then(as_num)?;
            parse_pair(Some(&json!([x2, y2])), false)
        })
    };

    match op.as_str() {
        "arrow" | "line" => {
            let from = find_from()?;
            let to = find_to()?;
            out.insert("from".into(), json!(from));
            out.insert("to".into(), json!(to));
            Some(Value::Object(out))
        }
        "box" | "rect" | "callout" | "bubble" | "sticky" => {
            let at = find_at().unwrap_or_else(|| auto_grid_at(idx));
            let size = find_size([0.22, 0.13]);
            out.insert("at".into(), json!(at));
            out.insert("size".into(), json!(size));
            Some(Value::Object(out))
        }
        "table" | "matrix" | "grid" => {
            let at = find_at().unwrap_or([0.14, 0.18]);
            let size = find_size([0.72, 0.45]);
            out.insert("at".into(), json!(at));
            out.insert("size".into(), json!(size));
            if !out.contains_key("cells") {
                let mut cells = Vec::new();
                if let Some(Value::Array(hdrs)) = obj.get("headers") {
                    cells.push(Value::Array(hdrs.clone()));
                }
                if let Some(Value::Array(rows)) = obj.get("rows") {
                    for r in rows {
                        if r.is_array() {
                            cells.push(r.clone());
                        }
                    }
                }
                if !cells.is_empty() {
                    out.insert("cells".into(), Value::Array(cells));
                }
            }
            Some(Value::Object(out))
        }
        "circle" | "node" | "ring" | "star" | "badge" | "check" | "tick" | "cross" | "x" => {
            let at = find_at().unwrap_or_else(|| auto_grid_at(idx));
            out.insert("at".into(), json!(at));
            out.insert("r".into(), json!(norm_r(obj.get("r").or_else(|| obj.get("radius")), 0.04)));
            Some(Value::Object(out))
        }
        "highlight" => {
            if let (Some(from), Some(to)) = (find_from(), find_to()) {
                out.insert("from".into(), json!(from));
                out.insert("to".into(), json!(to));
                return Some(Value::Object(out));
            }
            let at = find_at()?;
            let size = find_size([0.24, 0.05]);
            out.insert("at".into(), json!(at));
            out.insert("size".into(), json!(size));
            Some(Value::Object(out))
        }
        "text" => {
            let at = find_at().unwrap_or(if is_title_op || idx == 0 { [0.5, 0.08] } else { auto_grid_at(idx) });
            let txt = primary_text.or_else(|| sub_text)?;
            out.insert("at".into(), json!(at));
            out.insert("text".into(), json!(txt));
            if is_title_op && !out.contains_key("size") {
                out.insert("size".into(), json!(22));
            }
            Some(Value::Object(out))
        }
        _ => None,
    }
}

pub fn extract_board_shapes(args: &Value) -> Vec<Value> {
    let mut raw_items: Vec<Value> = Vec::new();
    let top_title = args
        .get("title")
        .or_else(|| args.get("topic"))
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    let push_arr = |val: &Value, dst: &mut Vec<Value>, default_op: Option<&str>| {
        let parsed_str;
        let target = if let Some(s) = val.as_str() {
            parsed_str = serde_json::from_str::<Value>(s.trim()).ok();
            parsed_str.as_ref().unwrap_or(val)
        } else {
            val
        };
        if let Some(arr) = target.as_array() {
            for item in arr {
                if let Some(mut obj) = item.as_object().cloned() {
                    if let Some(op) = default_op {
                        if !obj.contains_key("op") && !obj.contains_key("type") && !obj.contains_key("shape") {
                            obj.insert("op".into(), json!(op));
                        }
                    }
                    dst.push(Value::Object(obj));
                } else if let Some(s) = item.as_str() {
                    let s_trim = s.trim();
                    if !s_trim.is_empty() {
                        dst.push(json!({ "op": default_op.unwrap_or("box"), "label": s_trim }));
                    }
                }
            }
        } else if let Some(mut obj) = target.as_object().cloned() {
            if let Some(op) = default_op {
                if !obj.contains_key("op") && !obj.contains_key("type") && !obj.contains_key("shape") {
                    obj.insert("op".into(), json!(op));
                }
            }
            dst.push(Value::Object(obj));
        }
    };

    for key in ["shapes", "commands", "elements", "items", "diagram", "marks", "board", "draw"] {
        if let Some(v) = args.get(key) {
            push_arr(v, &mut raw_items, None);
            if !raw_items.is_empty() {
                break;
            }
        }
    }

    if raw_items.is_empty() {
        for key in ["boxes", "nodes", "steps", "stages", "components", "cards"] {
            if let Some(v) = args.get(key) {
                push_arr(v, &mut raw_items, Some("box"));
            }
        }
        for key in ["arrows", "edges", "connections", "links", "flows"] {
            if let Some(v) = args.get(key) {
                push_arr(v, &mut raw_items, Some("arrow"));
            }
        }
        for key in ["texts", "labels", "notes", "callouts"] {
            if let Some(v) = args.get(key) {
                push_arr(v, &mut raw_items, Some("callout"));
            }
        }
    }

    if raw_items.is_empty() && args.is_object() {
        if args.get("op").is_some()
            || args.get("type").is_some()
            || args.get("shape").is_some()
            || args.get("label").is_some()
            || args.get("from").is_some()
        {
            raw_items.push(args.clone());
        }
    }

    let mut node_centers: Vec<(String, [f64; 2])> = Vec::new();
    let mut box_idx = 0usize;
    let mut pending: Vec<(usize, Value)> = Vec::new();
    let palette_cycle = ["blue", "purple", "coral", "green", "peach", "yellow"];

    for (i, raw) in raw_items.into_iter().enumerate() {
        if let Some(mut norm) = normalize_draw_shape_indexed(&raw, box_idx) {
            let op = norm.get("op").and_then(|v| v.as_str()).unwrap_or("").to_string();
            if matches!(op.as_str(), "box" | "rect" | "callout" | "bubble" | "sticky" | "circle" | "node") {
                if norm.get("color").and_then(|v| v.as_str()).map(|s| s.is_empty()).unwrap_or(true) {
                    norm["color"] = json!(palette_cycle[box_idx % palette_cycle.len()]);
                }
                let center = if let Some(at) = parse_pair(norm.get("at"), false) {
                    if matches!(op.as_str(), "circle" | "node") {
                        at
                    } else {
                        let sz = parse_pair(norm.get("size"), true).unwrap_or([0.22, 0.13]);
                        [at[0] + sz[0] * 0.5, at[1] + sz[1] * 0.5]
                    }
                } else {
                    [0.5, 0.5]
                };
                for key in ["id", "name", "label", "text", "title"] {
                    if let Some(k) = raw.get(key).or_else(|| norm.get(key)).and_then(|v| v.as_str()) {
                        let clean_k = k.trim().to_lowercase();
                        if !clean_k.is_empty() {
                            node_centers.push((clean_k, center));
                        }
                    }
                }
                node_centers.push((box_idx.to_string(), center));
                node_centers.push(((box_idx + 1).to_string(), center));
                box_idx += 1;
            }
            pending.push((i, norm));
        } else if let Some(obj) = raw.as_object() {

            let f_str = obj
                .get("from")
                .or_else(|| obj.get("source"))
                .or_else(|| obj.get("start"))
                .and_then(|v| v.as_str())
                .map(|s| s.trim().to_lowercase());
            let t_str = obj
                .get("to")
                .or_else(|| obj.get("target"))
                .or_else(|| obj.get("end"))
                .and_then(|v| v.as_str())
                .map(|s| s.trim().to_lowercase());
            if f_str.is_some() && t_str.is_some() {
                pending.push((i, raw));
            }
        }
    }

    let lookup_center = |key: &str| -> Option<[f64; 2]> {
        let q = key.trim().to_lowercase();
        if q.is_empty() {
            return None;
        }
        node_centers
            .iter()
            .find(|(k, _)| k == &q)
            .or_else(|| node_centers.iter().find(|(k, _)| k.contains(&q) || q.contains(k)))
            .map(|(_, c)| *c)
    };

    let mut out: Vec<Value> = Vec::new();
    for (_i, item) in pending {
        let already_norm = item.get("at").and_then(|v| v.as_array()).is_some()
            || item.get("from").and_then(|v| v.as_array()).is_some();
        if !already_norm {
            if let Some(obj) = item.as_object() {
                let f_str = obj
                    .get("from")
                    .or_else(|| obj.get("source"))
                    .or_else(|| obj.get("start"))
                    .and_then(|v| v.as_str());
                let t_str = obj
                    .get("to")
                    .or_else(|| obj.get("target"))
                    .or_else(|| obj.get("end"))
                    .and_then(|v| v.as_str());
                if let (Some(fs), Some(ts)) = (f_str, t_str) {
                    if let (Some(fc), Some(tc)) = (lookup_center(fs), lookup_center(ts)) {
                        let mut patched = obj.clone();
                        patched.insert("op".into(), json!("arrow"));
                        patched.insert("from".into(), json!(fc));
                        patched.insert("to".into(), json!(tc));
                        if let Some(norm) = normalize_draw_shape(&Value::Object(patched)) {
                            out.push(norm);
                        }
                    }
                }
            }
        } else {
            out.push(item);
        }
        if out.len() >= 24 {
            break;
        }
    }

    let has_table = out
        .iter()
        .any(|s| matches!(s.get("op").and_then(|v| v.as_str()), Some("table" | "matrix" | "grid")));
    let box_centers: Vec<[f64; 2]> = out
        .iter()
        .filter(|s| matches!(s.get("op").and_then(|v| v.as_str()), Some("box" | "rect")))
        .filter_map(|s| {
            let at = parse_pair(s.get("at"), false)?;
            let sz = parse_pair(s.get("size"), true).unwrap_or([0.22, 0.13]);
            Some([at[0] + sz[0] * 0.5, at[1] + sz[1] * 0.5])
        })
        .collect();
    let has_arrows = out
        .iter()
        .any(|s| matches!(s.get("op").and_then(|v| v.as_str()), Some("arrow" | "line")));
    if !has_table && box_centers.len() >= 2 && !has_arrows && out.len() < 20 {
        for w in box_centers.windows(2) {
            out.push(json!({
                "op": "arrow",
                "from": w[0],
                "to": w[1],
                "color": "peach"
            }));
        }
    }

    if let (Some(title), Some(first)) = (top_title, out.first_mut()) {
        if first.get("title").and_then(|v| v.as_str()).map(|s| s.is_empty()).unwrap_or(true) {
            if let Some(obj) = first.as_object_mut() {
                obj.insert("title".into(), json!(title));
            }
        }
    }

    out
}

pub fn synthesize_board_shapes(topic_hint: &str, prose: &str) -> Vec<Value> {
    let clean_title = {
        let strip_re = regex::Regex::new(r"(?i)^(?:hey\s+|hi\s+|hello\s+)?(?:pip\s*,?\s*)?(?:can\s+you\s+|could\s+you\s+|please\s+|would\s+you\s+)?(?:explain(?:\s+to\s+me)?|teach\s+me|break\s+down|show\s+me|draw|diagram|sketch|visualize|illustrate|use\s+a\s+whiteboard(?:\s+to\s+explain)?|tell\s+me)\s*(?:what\s+(?:is|are)\s+(?:a\s+|an\s+|the\s+)?|how\s+(?:does|do)\s+(?:a\s+|an\s+|the\s+)?)?").unwrap();
        let tail_re = regex::Regex::new(r"(?i)\s*(?:and\s+how\s+(?:it|they)\s+works?|is\s+and\s+how\s+(?:it|they)\s+works?|works?\??|\?+)$").unwrap();
        let s1 = strip_re.replace(topic_hint.trim(), "").to_string();
        let s2 = tail_re.replace(s1.trim(), "").trim().to_string();
        if s2.is_empty() || is_short_board_followup(&s2) {
            "Concept Overview".to_string()
        } else {
            s2.chars().take(48).collect()
        }
    };

    let mut items: Vec<(String, String)> = Vec::new();
    let bold_bullet_re = regex::Regex::new(r"(?m)^\s*(?:[-*•]|\d+[.)])\s*\*\*([^*:\n]{2,42})\*\*\s*[:—-]?\s*([^\n]+)").unwrap();
    for cap in bold_bullet_re.captures_iter(prose) {
        let k = cap[1].trim().trim_end_matches(':').to_string();
        let v = cap[2].trim().chars().take(48).collect::<String>();
        if !k.is_empty() && items.len() < 5 {
            items.push((k, v));
        }
    }

    if items.len() < 2 {
        let colon_bullet_re = regex::Regex::new(r"(?m)^\s*(?:[-*•]|\d+[.)])?\s*([A-Z][A-Za-z0-9 /\-_()]{2,34}):\s+([^\n]+)").unwrap();
        for cap in colon_bullet_re.captures_iter(prose) {
            let k = cap[1].trim().to_string();
            let v = cap[2].trim().chars().take(48).collect::<String>();
            if !k.is_empty() && !items.iter().any(|(ek, _)| ek.eq_ignore_ascii_case(&k)) && items.len() < 5 {
                items.push((k, v));
            }
        }
    }

    if items.len() < 2 {

        let clean_prose = regex::Regex::new(r"(?s)```.*?```").unwrap().replace_all(prose, "");
        let sents: Vec<&str> = clean_prose
            .split(|c| c == '.' || c == '\n')
            .map(|s| s.trim().trim_start_matches(|c: char| c == '-' || c == '*' || c.is_whitespace()))
            .filter(|s| s.len() > 14)
            .take(4)
            .collect();
        if sents.len() >= 2 {
            for (i, s) in sents.iter().enumerate() {
                let words: Vec<&str> = s.split_whitespace().collect();
                let head = words.iter().take(4).copied().collect::<Vec<_>>().join(" ");
                let sub = words.iter().skip(4).take(6).copied().collect::<Vec<_>>().join(" ");
                items.push((
                    if head.is_empty() { format!("Stage {}", i + 1) } else { head },
                    sub,
                ));
            }
        }
    }

    if items.is_empty() {
        let t_low = clean_title.to_lowercase();
        if t_low.contains("kernel") || t_low.contains("driver") {
            items = vec![
                ("User Space Apps".into(), "Calls OS APIs / syscalls".into()),
                ("OS I/O & Kernel".into(), "Routes IRPs to driver".into()),
                ("Kernel Driver".into(), "Ring 0 hardware & IRQ control".into()),
                ("Hardware Device".into(), "Registers, DMA & interrupts".into()),
            ];
        } else {
            items = vec![
                ("1. Input / Request".into(), format!("Triggers {}", clean_title)),
                ("2. Core Mechanism".into(), "Processes & transforms state".into()),
                ("3. Execution Layer".into(), "Applies rules & resources".into()),
                ("4. Output / Result".into(), "Delivers verified outcome".into()),
            ];
        }
    }

    let colors = ["blue", "purple", "coral", "green", "peach"];
    let coords: &[[f64; 2]] = match items.len() {
        1 | 2 => &[[0.14, 0.30], [0.56, 0.30]],
        3 => &[[0.07, 0.28], [0.39, 0.28], [0.71, 0.28]],
        4 => &[[0.12, 0.20], [0.56, 0.20], [0.56, 0.54], [0.12, 0.54]],
        _ => &[[0.07, 0.20], [0.39, 0.20], [0.71, 0.20], [0.55, 0.55], [0.20, 0.55]],
    };
    let box_sz = [0.24, 0.16];

    let mut shapes: Vec<Value> = Vec::new();
    let mut centers: Vec<[f64; 2]> = Vec::new();

    for (i, (label, sub)) in items.iter().enumerate().take(coords.len()) {
        let at = coords[i];
        let color = colors[i % colors.len()];
        let mut b = json!({
            "op": "box",
            "at": at,
            "size": box_sz,
            "color": color,
            "label": label,
            "sub": sub
        });
        if i == 0 {
            b["title"] = json!(clean_title);
        }
        shapes.push(b);
        centers.push([at[0] + box_sz[0] * 0.5, at[1] + box_sz[1] * 0.5]);
    }

    let arrow_verbs = ["calls", "routes to", "controls", "returns to"];
    for i in 0..centers.len().saturating_sub(1) {
        shapes.push(json!({
            "op": "arrow",
            "from": centers[i],
            "to": centers[i + 1],
            "color": "peach",
            "label": arrow_verbs[i % arrow_verbs.len()]
        }));
    }

    shapes
}

pub fn describe_board_shapes(topic: &str, shapes: &[Value]) -> String {
    let title = shapes
        .iter()
        .find_map(|s| s.get("title").and_then(|v| v.as_str()).filter(|t| !t.trim().is_empty()))
        .unwrap_or(topic);
    let mut lines: Vec<String> = Vec::new();
    lines.push(format!("### {}", title.trim()));

    for s in shapes {
        let op = s.get("op").and_then(|v| v.as_str()).unwrap_or("");
        if matches!(op, "table" | "matrix" | "grid") {
            if let Some(cells) = s.get("cells").and_then(|v| v.as_array()) {
                for (ri, row) in cells.iter().enumerate() {
                    if let Some(cols) = row.as_array() {
                        let vals: Vec<&str> = cols.iter().filter_map(|c| c.as_str()).collect();
                        if !vals.is_empty() {
                            if ri == 0 {
                                lines.push(format!("**Columns:** {}", vals.join(" | ")));
                            } else {
                                lines.push(format!("- **{}**: {}", vals[0], vals[1..].join(" vs. ")));
                            }
                        }
                    }
                }
            }
        } else if matches!(op, "box" | "rect" | "callout" | "sticky" | "circle" | "node") {
            let lbl = s.get("label").or_else(|| s.get("text")).and_then(|v| v.as_str()).unwrap_or("").trim();
            let sub = s.get("sub").and_then(|v| v.as_str()).unwrap_or("").trim();
            if !lbl.is_empty() {
                if !sub.is_empty() && !lbl.to_lowercase().contains(&sub.to_lowercase()) {
                    lines.push(format!("- **{}** — {}", lbl, sub));
                } else {
                    lines.push(format!("- **{}**", lbl));
                }
            }
        }
    }

    if lines.len() <= 1 {
        format!("Here is the whiteboard breakdown for **{}**.", title.trim())
    } else {
        lines.join("\n")
    }
}

pub fn parse_pc(text: &str) -> (String, Vec<Value>) {
    let re = regex::Regex::new(r"(?si)```pip-pc\s*(.*?)```").unwrap();
    let mut calls = Vec::new();
    for cap in re.captures_iter(text) {
        if let Ok(v) = serde_json::from_str::<Value>(cap[1].trim()) {
            match v {
                Value::Array(arr) => {
                    for it in arr {
                        if it.get("tool").and_then(|x| x.as_str()).is_some() {
                            calls.push(it);
                        }
                    }
                }
                obj if obj.get("tool").and_then(|x| x.as_str()).is_some() => calls.push(obj),
                _ => {}
            }
        }
    }
    let clean = re.replace_all(text, "").trim().to_string();
    (clean, calls)
}

pub fn expand_path(raw: &str) -> PathBuf {
    let t = raw.trim();
    let home = dirs::home_dir().unwrap_or_else(|| PathBuf::from("."));
    if t == "~" {
        return home;
    }
    if t.starts_with("~/") || t.starts_with("~\\") {
        return home.join(&t[2..]);
    }
    PathBuf::from(t)
}

fn sanitize_filename(name: &str) -> String {
    let clean: String = name
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .collect();
    clean.trim().chars().take(120).collect()
}

fn resolve_write_target(args: &Value) -> Result<PathBuf, String> {
    if let Some(p) = args.get("path").and_then(|v| v.as_str()).map(|s| s.trim()).filter(|s| !s.is_empty()) {
        let lower = p.to_lowercase();
        if lower.starts_with("downloads/") || lower.starts_with("downloads\\") {
            let dl = dirs::download_dir().or_else(|| dirs::home_dir().map(|h| h.join("Downloads"))).unwrap_or_else(|| PathBuf::from("."));
            return Ok(dl.join(&p[10..]));
        }
        if lower.starts_with("documents/") || lower.starts_with("documents\\") {
            let docs = dirs::document_dir().or_else(|| dirs::home_dir().map(|h| h.join("Documents"))).unwrap_or_else(|| PathBuf::from("."));
            return Ok(docs.join(&p[10..]));
        }
        let expanded = expand_path(p);
        if expanded.is_absolute() {
            return Ok(expanded);
        }
        let dl = dirs::download_dir().or_else(|| dirs::home_dir().map(|h| h.join("Downloads"))).unwrap_or_else(|| PathBuf::from("."));
        return Ok(dl.join(expanded));
    }
    let name = args.get("name").and_then(|v| v.as_str()).unwrap_or("result.txt");
    let base = sanitize_filename(Path::new(name).file_name().and_then(|v| v.to_str()).unwrap_or("result.txt"));
    let dl = dirs::download_dir().or_else(|| dirs::home_dir().map(|h| h.join("Downloads"))).unwrap_or_else(|| PathBuf::from("."));
    Ok(dl.join(if base.is_empty() { "result.txt".to_string() } else { base }))
}

fn decode_html_entities(s: &str) -> String {
    s.replace("&nbsp;", " ")
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
}

async fn fetch_page_snapshot(raw_url: &str) -> Result<Value, String> {
    let url = if raw_url.starts_with("http://") || raw_url.starts_with("https://") {
        raw_url.trim().to_string()
    } else {
        format!("https://{}", raw_url.trim())
    };
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(15))
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) PipCompanion/1.0")
        .build()
        .map_err(|e| e.to_string())?;
    let res = client.get(&url).send().await.map_err(|e| e.to_string())?;
    let status = res.status();
    let final_url = res.url().to_string();
    if !status.is_success() {
        return Err(format!("HTTP {} fetching {}", status.as_u16(), url));
    }
    let ctype = res
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_lowercase();
    let body: String = res.text().await.unwrap_or_default().chars().take(400_000).collect();

    if ctype.contains("json") || !body.to_lowercase().contains("<html") {
        return Ok(json!({
            "url": final_url,
            "title": final_url,
            "elements": [],
            "text": body.chars().take(12000).collect::<String>()
        }));
    }

    let title_re = regex::Regex::new(r"(?is)<title[^>]*>(.*?)</title>").unwrap();
    let title = title_re
        .captures(&body)
        .map(|c| decode_html_entities(c[1].trim()))
        .unwrap_or_else(|| final_url.clone());

    let strip_scripts = regex::Regex::new(
        r"(?is)<script\b[^>]*>.*?</script>|<style\b[^>]*>.*?</style>|<noscript\b[^>]*>.*?</noscript>|<svg\b[^>]*>.*?</svg>|<template\b[^>]*>.*?</template>|<!--.*?-->",
    )
    .unwrap();
    let stripped = strip_scripts.replace_all(&body, " ");

    let link_re = regex::Regex::new(r#"(?is)<a\b[^>]*href=["']([^"']+)["'][^>]*>(.*?)</a>"#).unwrap();
    let tag_re = regex::Regex::new(r"(?s)<[^>]+>").unwrap();
    let mut elements = Vec::new();
    for (idx, cap) in link_re.captures_iter(&stripped).enumerate() {
        if elements.len() >= 30 {
            break;
        }
        let href = absolutize_href(&final_url, &decode_html_entities(cap[1].trim()));
        let label = decode_html_entities(&tag_re.replace_all(&cap[2], " "))
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        if label.len() >= 2 && (href.starts_with("http://") || href.starts_with("https://")) {
            elements.push(json!({
                "ref": format!("h-{}", idx + 1),
                "role": "link",
                "name": label.chars().take(120).collect::<String>(),
                "href": href
            }));
        }
    }

    let block_re = regex::Regex::new(r"(?i)</?(?:p|div|li|tr|h[1-6]|section|article|header|blockquote|br)[^>]*>").unwrap();
    let spaced = block_re.replace_all(&stripped, "\n");
    let plain = decode_html_entities(&tag_re.replace_all(&spaced, " "));
    let text: String = plain
        .lines()
        .map(|l| l.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
        .chars()
        .take(12000)
        .collect();

    Ok(json!({
        "url": final_url,
        "title": title,
        "elements": elements,
        "text": text
    }))
}

fn decode_ddg_href(raw_href: &str) -> String {
    let h = decode_html_entities(raw_href.trim());
    let full = if let Some(rest) = h.strip_prefix("//") {
        format!("https://{}", rest)
    } else {
        h
    };
    if let Ok(parsed) = reqwest::Url::parse(&full) {
        for (k, v) in parsed.query_pairs() {
            if k == "uddg" && (v.starts_with("http://") || v.starts_with("https://")) {
                return v.into_owned();
            }
        }
    }
    full
}

async fn search_web_query(raw_query: &str) -> Result<Value, String> {
    let q = raw_query.trim();
    if q.is_empty() {
        return Err("Provide a non-empty search query.".into());
    }
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(14))
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36")
        .build()
        .map_err(|e| e.to_string())?;

    let mut results: Vec<Value> = Vec::new();
    let tag_re = regex::Regex::new(r"(?s)<[^>]+>").unwrap();

    if let Ok(ddg_url) = reqwest::Url::parse_with_params("https://html.duckduckgo.com/html/", &[("q", q)]) {
        if let Ok(res) = client.get(ddg_url).send().await {
            if res.status().is_success() {
                let html = res.text().await.unwrap_or_default();
                let a_re = regex::Regex::new(r#"(?is)<a\b[^>]*class=["'][^"']*result__a[^"']*["'][^>]*href=["']([^"']+)["'][^>]*>(.*?)</a>"#).unwrap();
                let snip_re = regex::Regex::new(r#"(?is)<a\b[^>]*class=["'][^"']*result__snippet[^"']*["'][^>]*>(.*?)</a>|<div\b[^>]*class=["'][^"']*result__snippet[^"']*["'][^>]*>(.*?)</div>"#).unwrap();
                let snippets: Vec<String> = snip_re
                    .captures_iter(&html)
                    .map(|c| {
                        let raw_s = c.get(1).or_else(|| c.get(2)).map(|m| m.as_str()).unwrap_or("");
                        decode_html_entities(&tag_re.replace_all(raw_s, " "))
                            .split_whitespace()
                            .collect::<Vec<_>>()
                            .join(" ")
                    })
                    .collect();

                for (i, cap) in a_re.captures_iter(&html).enumerate() {
                    if results.len() >= 10 {
                        break;
                    }
                    let url = decode_ddg_href(&cap[1]);
                    let title = decode_html_entities(&tag_re.replace_all(&cap[2], " "))
                        .split_whitespace()
                        .collect::<Vec<_>>()
                        .join(" ");
                    if !title.is_empty() && (url.starts_with("http://") || url.starts_with("https://")) && !url.contains("duckduckgo.com/y.js") {
                        results.push(json!({
                            "title": title,
                            "url": url,
                            "snippet": snippets.get(i).cloned().unwrap_or_default()
                        }));
                    }
                }
            }
        }
    }

    if results.is_empty() {
        if let Ok(hn_url) = reqwest::Url::parse_with_params("https://hn.algolia.com/api/v1/search", &[("query", q), ("hitsPerPage", "6")]) {
            if let Ok(res) = client.get(hn_url).send().await {
                if let Ok(j) = res.json::<Value>().await {
                    if let Some(hits) = j.get("hits").and_then(|v| v.as_array()) {
                        for h in hits {
                            let title = h.get("title").or_else(|| h.get("story_title")).and_then(|v| v.as_str()).unwrap_or("");
                            let url = h.get("url").and_then(|v| v.as_str()).unwrap_or("");
                            if !title.is_empty() && !url.is_empty() {
                                results.push(json!({
                                    "title": title,
                                    "url": url,
                                    "snippet": format!("Points: {} · Comments: {}", h.get("points").and_then(|v| v.as_i64()).unwrap_or(0), h.get("num_comments").and_then(|v| v.as_i64()).unwrap_or(0))
                                }));
                            }
                        }
                    }
                }
            }
        }
        if let Ok(wiki_url) = reqwest::Url::parse_with_params(
            "https://en.wikipedia.org/w/api.php",
            &[("action", "opensearch"), ("search", q), ("limit", "5"), ("namespace", "0"), ("format", "json")],
        ) {
            if let Ok(res) = client.get(wiki_url).send().await {
                if let Ok(j) = res.json::<Value>().await {
                    let titles = j.get(1).and_then(|v| v.as_array()).cloned().unwrap_or_default();
                    let descs = j.get(2).and_then(|v| v.as_array()).cloned().unwrap_or_default();
                    let urls = j.get(3).and_then(|v| v.as_array()).cloned().unwrap_or_default();
                    for idx in 0..titles.len() {
                        let t = titles.get(idx).and_then(|v| v.as_str()).unwrap_or("");
                        let u = urls.get(idx).and_then(|v| v.as_str()).unwrap_or("");
                        let d = descs.get(idx).and_then(|v| v.as_str()).unwrap_or("");
                        if !t.is_empty() && !u.is_empty() {
                            results.push(json!({ "title": t, "url": u, "snippet": d }));
                        }
                    }
                }
            }
        }
    }

    Ok(json!({
        "query": q,
        "count": results.len(),
        "results": results
    }))
}

static FALLBACK_TABS: Lazy<Mutex<Vec<Value>>> = Lazy::new(|| Mutex::new(Vec::new()));
static NEXT_TAB_ID: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(200);

pub struct ExecBatchResult {
    pub results: Vec<Value>,
    pub artifacts: Vec<Value>,
    pub images: Vec<String>,
}

fn absolutize_href(base: &str, href: &str) -> String {
    if href.starts_with("http://") || href.starts_with("https://") {
        return href.to_string();
    }
    if let Some(rest) = href.strip_prefix("//") {
        return format!("https://{}", rest);
    }
    if href.starts_with('/') {
        if let Some(scheme_end) = base.find("://") {
            let after = &base[scheme_end + 3..];
            let host_end = after.find('/').map(|i| scheme_end + 3 + i).unwrap_or(base.len());
            return format!("{}{}", &base[..host_end], href);
        }
    }
    href.to_string()
}

pub async fn execute_calls(
    app: &AppHandle,
    calls: &[Value],
    thread_id: Option<&str>,
    task_id: Option<&str>,
) -> ExecBatchResult {
    let mut results = Vec::new();
    let mut artifacts = Vec::new();
    let mut images = Vec::new();

    for call in calls.iter().take(8) {
        let tool = call
            .get("tool")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim()
            .to_lowercase();
        if thread_id.map(crate::chat::is_cancelled).unwrap_or(false) {
            results.push(json!({ "tool": tool, "ok": false, "error": "Stopped by the user." }));
            break;
        }
        let res = execute_one(app, &tool, call, thread_id, task_id, &mut artifacts, &mut images).await;
        results.push(res);
    }

    ExecBatchResult {
        results,
        artifacts,
        images,
    }
}

async fn execute_one(
    app: &AppHandle,
    tool: &str,
    args: &Value,
    thread_id: Option<&str>,
    task_id: Option<&str>,
    artifacts: &mut Vec<Value>,
    images: &mut Vec<String>,
) -> Value {
    let state = app.state::<crate::state::AppState>();
    let cfg = state.config.lock().raw();
    let comp_enabled = cfg
        .pointer("/computerAccess/enabled")
        .and_then(|v| v.as_bool())
        .unwrap_or(true);
    if !comp_enabled && !["memory", "routine", "skill", "game_knowledge"].contains(&tool) {
        return json!({ "tool": tool, "ok": false, "error": "Computer access is turned off in Settings." });
    }

    if let Err(reason) = crate::policy::decide(tool, args, &cfg) {
        return json!({ "tool": tool, "ok": false, "error": reason, "result": reason, "refused": true });
    }

    if is_desktop_tool(tool) || tool == "desktop_step" {
        let lbl = action_label(tool, args);
        crate::windows::set_control_border(app, true, &lbl, "#4c8dff");
        if task_id.is_none() {
            crate::windows::yield_to_desktop(app);
        }
    }

    match tool {
        "open" => {
            let t = args
                .get("target")
                .or_else(|| args.get("url"))
                .or_else(|| args.get("app"))
                .or_else(|| args.get("path"))
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let out = tokio::task::spawn_blocking(move || crate::desktop::open_target(&t))
                .await
                .unwrap_or_else(|e| format!("error: {}", e));
            let ok = !out.starts_with("error:");
            json!({ "tool": tool, "ok": ok, "result": out, "error": if ok { Value::Null } else { json!(out) } })
        }
        "focus" => {
            let a = args
                .get("app")
                .or_else(|| args.get("target"))
                .or_else(|| args.get("name"))
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let out = tokio::task::spawn_blocking(move || crate::desktop::focus_window(&a))
                .await
                .unwrap_or_else(|e| format!("error: {}", e));
            let ok = !out.starts_with("error:");
            json!({ "tool": tool, "ok": ok, "result": out, "error": if ok { Value::Null } else { json!(out) } })
        }
        "windows" => {
            let out = tokio::task::spawn_blocking(crate::desktop::list_windows)
                .await
                .unwrap_or_else(|e| format!("error: {}", e));
            json!({ "tool": tool, "ok": true, "result": out })
        }
        "discord" => {
            let a = args.clone();
            tokio::task::spawn_blocking(move || crate::apps::discord(&a))
                .await
                .unwrap_or_else(|e| json!({ "tool": tool, "ok": false, "error": e.to_string() }))
        }
        "rewrite" => crate::rewrite::run(app, args).await,
        "office" => {
            let a = args.clone();
            tokio::task::spawn_blocking(move || crate::office::run(&a))
                .await
                .unwrap_or_else(|e| json!({ "tool": tool, "ok": false, "error": e.to_string() }))
        }
        "navigate" => {
            let app_name = args.get("app").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let target = args.get("target").and_then(|v| v.as_str()).unwrap_or("").to_string();
            if app_name.to_lowercase().contains("discord") {
                let a = json!({ "action": "goto", "to": target });
                tokio::task::spawn_blocking(move || crate::apps::discord(&a))
                    .await
                    .unwrap_or_else(|e| json!({ "tool": tool, "ok": false, "error": e.to_string() }))
            } else {
                let out = tokio::task::spawn_blocking(move || {
                    let f = crate::desktop::focus_window(&app_name);
                    if f.starts_with("error:") {
                        return f;
                    }
                    let r = crate::desktop::ui_click(&target, "", None);
                    if r.starts_with("error:") {
                        crate::desktop::click_text(&target, 1, "left", false)
                    } else {
                        r
                    }
                })
                .await
                .unwrap_or_else(|e| format!("error: {}", e));
                let ok = !out.starts_with("error:");
                json!({ "tool": tool, "ok": ok, "result": out })
            }
        }
        "game_knowledge" => {
            match crate::game_knowledge::lookup(args.get("query").and_then(|v|v.as_str()).unwrap_or("")) {
                Ok(result)=>json!({"tool":tool,"ok":true,"result":result}),
                Err(error)=>json!({"tool":tool,"ok":false,"error":error})
            }
        }
        "game_observe" => {
            let plan = crate::game::options(args);
            if plan.as_ref().map(|(count,_)| images.len()+count > 3).unwrap_or(false) {
                return json!({"tool":tool,"ok":false,"error":"At most three observation frames per batch. Use the available frames first."});
            }
            let app = app.clone();
            match crate::game::observe(args, || {
                let app = app.clone();
                async move {
                    tokio::task::spawn_blocking(move || {
                        let before = crate::desktop::get_foreground_info();
                        let image = crate::desktop::capture_screen_base64(Some(&app))?;
                        let after = crate::desktop::get_foreground_info();
                        if before != after { return Err("Foreground window changed while capturing. Try again with the game focused.".into()); }
                        Ok((image,after))
                    }).await.map_err(|e| e.to_string())?
                }
            }).await {
                Ok((result, frames)) => { images.extend(frames); json!({"tool":tool,"ok":true,"result":result}) },
                Err(error) => json!({"tool":tool,"ok":false,"error":error})
            }
        }
        "screen" => {
            let app_c = app.clone();
            match tokio::task::spawn_blocking(move || crate::desktop::capture_screen_base64(Some(&app_c))).await {
                Ok(Ok(img)) => {
                    images.push(img);
                    json!({ "tool": tool, "ok": true, "result": "Current screenshot attached." })
                }
                Ok(Err(e)) => json!({ "tool": tool, "ok": false, "error": e }),
                Err(e) => json!({ "tool": tool, "ok": false, "error": e.to_string() }),
            }
        }
        "screen_text" => {
            let filter = args.get("filter").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let out = tokio::task::spawn_blocking(move || crate::desktop::screen_text(&filter))
                .await
                .unwrap_or_else(|e| format!("error: {}", e));
            let ok = !out.starts_with("error:");
            json!({ "tool": tool, "ok": ok, "result": out })
        }
        "click_text" => {
            let text = args.get("text").or_else(|| args.get("name")).and_then(|v| v.as_str()).unwrap_or("").to_string();
            let nth = args.get("nth").and_then(|v| v.as_i64()).unwrap_or(1);
            let button = args.get("button").and_then(|v| v.as_str()).unwrap_or("left").to_string();
            let double = args.get("double").and_then(|v| v.as_bool()).unwrap_or(false);
            let out = tokio::task::spawn_blocking(move || crate::desktop::click_text(&text, nth, &button, double))
                .await
                .unwrap_or_else(|e| format!("error: {}", e));
            let ok = !out.starts_with("error:");
            json!({ "tool": tool, "ok": ok, "result": out })
        }
        "ui_list" => {
            let filter = args.get("filter").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let app_hint = args.get("app").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let out = tokio::task::spawn_blocking(move || crate::desktop::ui_list_for(&filter, &app_hint))
                .await
                .unwrap_or_else(|e| format!("error: {}", e));
            json!({ "tool": tool, "ok": !out.starts_with("error:"), "result": out })
        }
        "ui_click" => {
            let name = args.get("name").or_else(|| args.get("text")).and_then(|v| v.as_str()).unwrap_or("").to_string();
            let ctype = args.get("type").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let app_hint = args.get("app").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let out = tokio::task::spawn_blocking(move || crate::desktop::ui_click_in(&name, &ctype, None, &app_hint))
                .await
                .unwrap_or_else(|e| format!("error: {}", e));
            let ok = !out.starts_with("error:");
            json!({ "tool": tool, "ok": ok, "result": out })
        }
        "ui_type" => {
            let name = args.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let text = args.get("text").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let app_hint = args.get("app").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let out = tokio::task::spawn_blocking(move || {
                let fg = crate::desktop::get_foreground_info();
                let fg_is_notepad = fg.get("process").and_then(|v| v.as_str()).unwrap_or("").to_ascii_lowercase().contains("notepad")
                    || fg.get("title").and_then(|v| v.as_str()).unwrap_or("").to_ascii_lowercase().contains("notepad")
                    || name.to_ascii_lowercase().contains("notepad")
                    || app_hint.to_ascii_lowercase().contains("notepad");
                if fg_is_notepad {
                    if let Ok(done) = crate::desktop::notepad_type(&text) {
                        return done;
                    }
                }
                crate::desktop::ui_click_in(&name, "", Some(&text), &app_hint)
            })
            .await
            .unwrap_or_else(|e| format!("error: {}", e));
            let ok = !out.starts_with("error:");
            json!({ "tool": tool, "ok": ok, "result": out })
        }
        "click" | "move" | "drag" | "type" | "key" | "scroll" => {
            let t_name = tool.to_string();
            let a_clone = args.clone();
            let res = tokio::task::spawn_blocking(move || {

                let mut target_is_notepad = false;
                if (t_name == "type" || t_name == "key") && a_clone.get("app").and_then(|v| v.as_str()).map(|s| !s.trim().is_empty()).unwrap_or(false) {
                    let app_hint = a_clone.get("app").and_then(|v| v.as_str()).unwrap_or("");
                    if app_hint.to_ascii_lowercase().contains("notepad") {
                        target_is_notepad = true;
                    }
                    let f = crate::desktop::focus_window(app_hint);
                    if f.starts_with("error:") {
                        return Err(f);
                    }
                    std::thread::sleep(std::time::Duration::from_millis(140));
                } else if t_name == "type" || t_name == "key" {
                    let fg = crate::desktop::get_foreground_info();
                    if fg.get("isPip").and_then(|v| v.as_bool()).unwrap_or(false) {
                        return Err("Refused to type while Pip itself is focused. Call open or focus on the target app first.".into());
                    }
                    if fg.get("process").and_then(|v| v.as_str()).unwrap_or("").to_ascii_lowercase().contains("notepad")
                        || fg.get("title").and_then(|v| v.as_str()).unwrap_or("").to_ascii_lowercase().contains("notepad")
                    {
                        target_is_notepad = true;
                    }
                }
                if t_name == "type" && target_is_notepad {
                    let text = a_clone.get("text").and_then(|v| v.as_str()).unwrap_or("");
                    return crate::desktop::notepad_type(text);
                }
                crate::desktop::do_input(&t_name, &a_clone)
            })
            .await
            .unwrap_or_else(|e| Err(e.to_string()));
            match res {
                Ok(msg) => json!({ "tool": tool, "ok": true, "result": msg }),
                Err(e) => json!({ "tool": tool, "ok": false, "error": e, "result": e }),
            }
        }
        "clipboard" => {
            let act = args.get("action").and_then(|v| v.as_str()).unwrap_or("read").to_lowercase();
            if act == "write" {
                let text = args.get("text").and_then(|v| v.as_str()).unwrap_or("");
                match app.clipboard().write_text(text) {
                    Ok(()) => json!({ "tool": tool, "ok": true, "result": format!("copied {} chars to clipboard", text.chars().count()) }),
                    Err(e) => json!({ "tool": tool, "ok": false, "error": e.to_string() }),
                }
            } else {
                match app.clipboard().read_text() {
                    Ok(txt) => json!({ "tool": tool, "ok": true, "result": txt.chars().take(6000).collect::<String>() }),
                    Err(e) => json!({ "tool": tool, "ok": false, "error": e.to_string() }),
                }
            }
        }
        "wait" => {
            let secs = args.get("seconds").and_then(|v| v.as_f64()).unwrap_or(1.0).clamp(0.1, 10.0);
            tokio::time::sleep(std::time::Duration::from_secs_f64(secs)).await;
            json!({ "tool": tool, "ok": true, "result": format!("waited {}s", secs) })
        }
        "spotify" => {
            let action = args.get("action").and_then(|v| v.as_str()).unwrap_or("play").to_lowercase();
            let query = args
                .get("query")
                .or_else(|| args.get("text"))
                .or_else(|| args.get("song"))
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let res = match action.as_str() {
                "pause" | "stop" => crate::spotify::pause(&app).await,
                "next" | "skip" => crate::spotify::next(&app).await,
                "previous" | "prev" | "back" => crate::spotify::previous(&app).await,
                "now" | "current" | "playing" => crate::spotify::now_playing(&app).await,
                _ => crate::spotify::play(&app, &query).await,
            };
            match res {
                Ok(v) => json!({ "tool": tool, "ok": true, "result": v }),
                Err(e) => json!({ "tool": tool, "ok": false, "error": e, "result": e }),
            }
        }
        "integration" => {
            let action = args.get("action").and_then(|v| v.as_str()).unwrap_or("list_connected");
            let target = args.get("app").and_then(|v| v.as_str()).unwrap_or("");
            let tool_action = args.get("tool_action").and_then(|v| v.as_str()).unwrap_or("");
            let arguments = args.get("arguments").cloned().unwrap_or_else(|| json!({}));
            match crate::integrations::run_tool(&app, action, target, tool_action, &arguments).await {
                Ok(v) => json!({ "tool": tool, "ok": true, "result": v }),
                Err(e) => json!({ "tool": tool, "ok": false, "error": e, "result": e }),
            }
        }
        "run" | "run_command" | "exec" | "shell" => {
            let cmd_str = args
                .get("cmd")
                .or_else(|| args.get("command"))
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            if cmd_str.trim().is_empty() {
                return json!({ "tool": tool, "ok": false, "error": "No command provided" });
            }
            let allow_dangerous = cfg.pointer("/computerAccess/allowDangerous").and_then(|v| v.as_bool()).unwrap_or(false);
            let danger_re = regex::Regex::new(r"(?i)\brm\s+-rf\s+[\/~]|\bdel\s+\/[sqf]|\brd\s+\/s|format(-volume)?\s+[a-z]:|\bdiskpart\b|clear-disk").unwrap();
            if !allow_dangerous && danger_re.is_match(&cmd_str) {
                return json!({ "tool": tool, "ok": false, "error": "refused: that looks destructive. Turn on 'Let Pip run anything' in Settings -> Computer if you really mean it." });
            }
            let out = tokio::task::spawn_blocking(move || {
                let mut proc = Command::new("powershell.exe");
                proc.args(["-NoProfile", "-NonInteractive", "-Command", &cmd_str]);
                if let Some(h) = dirs::home_dir() {
                    proc.current_dir(h);
                }
                #[cfg(windows)]
                {
                    use std::os::windows::process::CommandExt;
                    const CREATE_NO_WINDOW: u32 = 0x08000000;
                    proc.creation_flags(CREATE_NO_WINDOW);
                }
                match proc.output() {
                    Ok(o) => {
                        let s = String::from_utf8_lossy(&o.stdout).trim().to_string();
                        let e = String::from_utf8_lossy(&o.stderr).trim().to_string();
                        let merged = if e.is_empty() { s } else if s.is_empty() { e } else { format!("{}\n[stderr]\n{}", s, e) };
                        let clipped: String = merged.chars().take(4000).collect();
                        if clipped.is_empty() { "(ran, no output)".into() } else { clipped }
                    }
                    Err(e) => format!("error: {}", e),
                }
            })
            .await
            .unwrap_or_else(|e| format!("error: {}", e));
            let ok = !out.starts_with("error:");
            json!({ "tool": tool, "ok": ok, "result": out })
        }
        "power" => {
            let action = args.get("action").and_then(|v| v.as_str()).unwrap_or("").to_lowercase();
            let cmd = match action.as_str() {
                "shutdown" => "shutdown /s /t 5 /c \"Pip is shutting down the PC\"",
                "restart" => "shutdown /r /t 5 /c \"Pip is restarting the PC\"",
                "logoff" => "shutdown /l",
                "sleep" => "rundll32.exe powrprof.dll,SetSuspendState 0,1,0",
                "lock" => "rundll32.exe user32.dll,LockWorkStation",
                _ => return json!({ "tool": tool, "ok": false, "error": "power action must be shutdown, restart, sleep, lock, or logoff" }),
            };
            let _ = crate::desktop::run_powershell(cmd, 8000);
            json!({ "tool": tool, "ok": true, "result": format!("{} scheduled.", action) })
        }
        "read" | "read_file" => {
            let p = expand_path(args.get("path").and_then(|v| v.as_str()).unwrap_or(""));
            match fs::read_to_string(&p) {
                Ok(c) => json!({ "tool": tool, "ok": true, "result": c.chars().take(6000).collect::<String>() }),
                Err(e) => json!({ "tool": tool, "ok": false, "error": e.to_string() }),
            }
        }
        "stat" => {
            let p = expand_path(args.get("path").and_then(|v| v.as_str()).unwrap_or(""));
            match fs::metadata(&p) {
                Ok(m) => json!({ "tool": tool, "ok": true, "result": { "path": p.to_string_lossy(), "bytes": m.len(), "isFile": m.is_file() } }),
                Err(e) => json!({ "tool": tool, "ok": false, "error": e.to_string() }),
            }
        }
        "list" | "list_directory" | "ls" => {
            let raw_p = args.get("path").and_then(|v| v.as_str()).unwrap_or("~");
            let p = expand_path(raw_p);
            match fs::read_dir(&p) {
                Ok(rd) => {
                    let lines: Vec<String> = rd
                        .flatten()
                        .take(300)
                        .map(|e| {
                            let is_d = e.file_type().map(|t| t.is_dir()).unwrap_or(false);
                            format!("{}{}", if is_d { "[dir]  " } else { "[file] " }, e.file_name().to_string_lossy())
                        })
                        .collect();
                    json!({ "tool": tool, "ok": true, "result": if lines.is_empty() { "(empty folder)".into() } else { lines.join("\n") } })
                }
                Err(e) => json!({ "tool": tool, "ok": false, "error": e.to_string() }),
            }
        }
        "write" | "write_file" => {
            let content = args.get("content").and_then(|v| v.as_str()).unwrap_or("");
            match resolve_write_target(args) {
                Ok(target) => {
                    if let Some(par) = target.parent() {
                        let _ = fs::create_dir_all(par);
                    }
                    if let Err(e) = fs::write(&target, content) {
                        return json!({ "tool": tool, "ok": false, "error": e.to_string() });
                    }
                    let path_str = target.to_string_lossy().to_string();
                    let reg = crate::attachments::import_files(&[path_str.clone()], thread_id);
                    if let Ok(Value::Array(arr)) = reg {
                        if let Some(a) = arr.first() {
                            artifacts.push(a.clone());
                        }
                    }
                    json!({ "tool": tool, "ok": true, "result": { "file": target.file_name().and_then(|v| v.to_str()).unwrap_or("file"), "path": path_str, "bytes": content.len() } })
                }
                Err(e) => json!({ "tool": tool, "ok": false, "error": e }),
            }
        }
        "artifact" => {
            let p = args.get("path").and_then(|v| v.as_str()).unwrap_or("").to_string();
            match crate::attachments::import_files(&[p], thread_id) {
                Ok(Value::Array(arr)) => {
                    if let Some(a) = arr.first() {
                        artifacts.push(a.clone());
                        json!({ "tool": tool, "ok": true, "result": a })
                    } else {
                        json!({ "tool": tool, "ok": false, "error": "File not found." })
                    }
                }
                _ => json!({ "tool": tool, "ok": false, "error": "Failed to register artifact." }),
            }
        }
        "search_web" => {
            let q = args
                .get("query")
                .or_else(|| args.get("q"))
                .and_then(|v| v.as_str())
                .unwrap_or("");
            match search_web_query(q).await {
                Ok(res) => json!({ "tool": tool, "ok": true, "result": res }),
                Err(e) => json!({ "tool": tool, "ok": false, "error": e }),
            }
        }
        "web_fetch" => {
            let url = args.get("url").and_then(|v| v.as_str()).unwrap_or("").to_string();
            match fetch_page_snapshot(&url).await {
                Ok(snap) => json!({ "tool": tool, "ok": true, "result": snap }),
                Err(e) => json!({ "tool": tool, "ok": false, "error": e }),
            }
        }
        "browser" => {
            let action = args.get("action").and_then(|v| v.as_str()).unwrap_or("").to_lowercase();
            match action.as_str() {
                "tabs" => {
                    let list = FALLBACK_TABS.lock().clone();
                    json!({ "tool": tool, "ok": true, "result": list })
                }
                "open" => {
                    let u = args.get("url").and_then(|v| v.as_str()).unwrap_or("");
                    match fetch_page_snapshot(u).await {
                        Ok(snap) => {
                            let tid = NEXT_TAB_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                            let entry = json!({
                                "tabId": tid,
                                "url": snap["url"],
                                "title": snap["title"],
                                "elements": snap["elements"],
                                "text": snap["text"]
                            });
                            FALLBACK_TABS.lock().push(entry.clone());
                            json!({ "tool": tool, "ok": true, "result": entry })
                        }
                        Err(_) => {
                            let msg = crate::desktop::open_target(u);
                            json!({ "tool": tool, "ok": !msg.starts_with("error:"), "result": msg })
                        }
                    }
                }
                "observe" | "extract" => {
                    let req_id = args.get("tabId").and_then(|v| v.as_i64());
                    let tabs = FALLBACK_TABS.lock();
                    let hit = req_id
                        .and_then(|id| tabs.iter().find(|t| t.get("tabId").and_then(|v| v.as_i64()) == Some(id)))
                        .or_else(|| tabs.last())
                        .cloned();
                    match hit {
                        Some(t) => json!({ "tool": tool, "ok": true, "result": t }),
                        None => json!({ "tool": tool, "ok": false, "error": "Open a URL first." }),
                    }
                }
                "keep" => {
                    let req_id = args.get("tabId").and_then(|v| v.as_i64());
                    let hit = {
                        let tabs = FALLBACK_TABS.lock();
                        req_id
                            .and_then(|id| tabs.iter().find(|t| t.get("tabId").and_then(|v| v.as_i64()) == Some(id)))
                            .or_else(|| tabs.last())
                            .cloned()
                    };
                    if let Some(t) = hit {
                        if let Some(u) = t.get("url").and_then(|v| v.as_str()) {
                            let _ = crate::presence::open_external_url(u);
                        }
                        json!({ "tool": tool, "ok": true, "result": { "kept": true, "url": t["url"] } })
                    } else {
                        json!({ "tool": tool, "ok": false, "error": "No active tab." })
                    }
                }
                "click" => {
                    let want = args.get("ref").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
                    let req_id = args.get("tabId").and_then(|v| v.as_i64());
                    let target = {
                        let tabs = FALLBACK_TABS.lock();
                        req_id
                            .and_then(|id| tabs.iter().find(|t| t.get("tabId").and_then(|v| v.as_i64()) == Some(id)))
                            .or_else(|| tabs.last())
                            .and_then(|t| t.get("elements").and_then(|e| e.as_array()).cloned())
                            .and_then(|els| els.into_iter().find(|el| el.get("ref").and_then(|r| r.as_str()) == Some(want.as_str())))
                            .and_then(|el| {
                                let href = el.get("href").and_then(|v| v.as_str())?.to_string();
                                let name = el.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string();
                                Some((href, name))
                            })
                    };
                    match target {
                        Some((href, name)) => {
                            if task_id.is_none() {
                                crate::windows::yield_to_desktop(app);
                            }
                            let out = tokio::task::spawn_blocking(move || crate::desktop::open_target(&href))
                                .await
                                .unwrap_or_else(|e| format!("error: {}", e));
                            let ok = !out.starts_with("error:");
                            let result = if ok { format!("opened '{}' in the browser", name) } else { out.clone() };
                            let error = if ok { Value::Null } else { json!(out) };
                            json!({ "tool": tool, "ok": ok, "result": result, "error": error })
                        }
                        None => json!({ "tool": tool, "ok": false, "error": "That link isn't in the page snapshot. To click something visible in the user's browser (like a YouTube video), use click_text with its visible title." }),
                    }
                }
                "finish" | "close" => {
                    FALLBACK_TABS.lock().clear();
                    json!({ "tool": tool, "ok": true, "result": { "closed": true } })
                }
                _ => json!({ "tool": tool, "ok": false, "error": "Unsupported browser action; use open/observe/extract/click/keep/close." }),
            }
        }
        "skill" => {
            let slug = args.get("name").and_then(|v| v.as_str()).unwrap_or("");
            let resource = args.get("resource").and_then(Value::as_str);
            let offset = match args.get("offset") {
                Some(value) => match value.as_u64().and_then(|n| usize::try_from(n).ok()) {
                    Some(n) => n,
                    None => return json!({"tool":tool,"ok":false,"error":"Skill offset must be a non-negative integer."}),
                },
                None => 0,
            };
            match crate::skills::read(slug, resource, offset) {
                Ok(body) => json!({ "tool": tool, "ok": true, "result": body }),
                Err(e) => json!({ "tool": tool, "ok": false, "error": e }),
            }
        }
        "memory" => {
            let act = args.get("action").and_then(|v| v.as_str()).unwrap_or("").to_lowercase();
            let fact = args
                .get("fact")
                .or_else(|| args.get("content"))
                .or_else(|| args.get("note"))
                .and_then(|v| v.as_str())
                .map(|s| s.trim())
                .unwrap_or("");
            if matches!(act.as_str(), "add" | "save" | "remember") || (!fact.is_empty() && act != "search" && act != "list") {
                if fact.is_empty() {
                    return json!({ "tool": tool, "ok": false, "error": "Provide a `fact` string to save." });
                }
                match state.db.add_memory(fact, "note", None, &json!([])) {
                    Ok(m) => json!({ "tool": tool, "ok": true, "result": { "saved": fact, "memory": m } }),
                    Err(e) => json!({ "tool": tool, "ok": false, "error": e }),
                }
            } else {
                let q = args.get("query").and_then(|v| v.as_str()).unwrap_or("").to_lowercase();
                let list = state.db.list_memories().unwrap_or(json!([]));
                let matches: Vec<Value> = list
                    .as_array()
                    .map(|arr| {
                        arr.iter()
                            .filter(|m| {
                                q.is_empty()
                                    || m.get("content")
                                        .and_then(|v| v.as_str())
                                        .map(|c| c.to_lowercase().contains(&q))
                                        .unwrap_or(false)
                            })
                            .take(12)
                            .cloned()
                            .collect()
                    })
                    .unwrap_or_default();
                json!({ "tool": tool, "ok": true, "result": matches })
            }
        }
        "routine" => {
            let act = args.get("action").and_then(|v| v.as_str()).unwrap_or("list");
            match act {
                "list" => json!({ "tool": tool, "ok": true, "result": state.db.list_routines().unwrap_or(json!([])) }),
                "create" | "save" => match state.db.save_routine(args) {
                    Ok(r) => {
                        let _ = app.emit("routines:changed", state.db.list_routines().unwrap_or(json!([])));
                        json!({ "tool": tool, "ok": true, "result": r })
                    }
                    Err(e) => json!({ "tool": tool, "ok": false, "error": e }),
                },
                "pause" => {
                    let id = args.get("id").and_then(|v| v.as_str()).unwrap_or("");
                    let paused = args.get("paused").and_then(|v| v.as_bool()).unwrap_or(true);
                    match state.db.save_routine(&json!({ "id": id, "enabled": !paused })) {
                        Ok(r) => {
                            let _ = app.emit("routines:changed", state.db.list_routines().unwrap_or(json!([])));
                            json!({ "tool": tool, "ok": true, "result": r })
                        }
                        Err(e) => json!({ "tool": tool, "ok": false, "error": e }),
                    }
                }
                "remove" => {
                    let id = args.get("id").and_then(|v| v.as_str()).unwrap_or("");
                    let _ = state.db.delete_routine(id);
                    let _ = app.emit("routines:changed", state.db.list_routines().unwrap_or(json!([])));
                    json!({ "tool": tool, "ok": true, "result": { "removed": id } })
                }
                _ => json!({ "tool": tool, "ok": true, "result": { "action": act, "taskId": task_id } }),
            }
        }
        "desktop_step" => {
            json!({ "tool": tool, "ok": true, "result": { "approved": true, "step": args.get("step") } })
        }
        "board" | "draw" => {
            let mut valid = extract_board_shapes(args);
            if valid.is_empty() && tool == "board" {
                let topic = args
                    .get("title")
                    .or_else(|| args.get("topic"))
                    .or_else(|| args.get("text"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("Concept Overview");
                valid = synthesize_board_shapes(topic, "");
            }
            let count = valid.len();
            if count > 0 {
                let arr = Value::Array(valid);
                if tool == "board" {
                    crate::windows::draw_board(app, &arr);
                } else {
                    crate::windows::draw_desktop(app, &arr);
                }
                json!({ "tool": tool, "ok": true, "result": format!("Drew {} shape(s) {}.", count, if tool == "board" { "on the whiteboard" } else { "on the screen" }) })
            } else {
                json!({ "tool": tool, "ok": false, "error": "No valid shapes." })
            }
        }
        _ => json!({ "tool": tool, "ok": false, "error": format!("Unknown tool: {}", tool) }),
    }
}

#[cfg(test)]
mod board_tests {
    use super::*;

    #[test]
    fn explain_whiteboard_and_draw_prompts_trigger_wants_board() {
        assert!(wants_board("hey can you explain to me what a kernel driver is and how it works"));
        assert!(wants_board("can you use a whiteboard"));
        assert!(wants_board("draw*"));
        assert!(wants_board("how do transformers work?"));
        assert!(is_short_board_followup("can you use a whiteboard"));
        assert!(is_short_board_followup("draw*"));
        assert!(!is_short_board_followup("hey can you explain to me what a kernel driver is and how it works"));
        assert!(!wants_board("what is 1+1"));
        assert!(!wants_board("open youtube"));
    }

    #[test]
    fn extract_board_shapes_accepts_flexible_llm_formats_and_string_arrow_refs() {
        let args = json!({
            "title": "Kernel Driver Architecture",
            "shapes": [
                { "type": "rectangle", "name": "User Space", "description": "User apps & APIs", "x": 0.1, "y": 0.2, "width": 0.22, "height": 0.14 },
                { "shape": "card", "label": "Kernel Driver", "subtitle": "Ring 0 hardware & IRQs" },
                { "kind": "step", "text": "Hardware Device" },
                { "type": "arrow", "from": "User Space", "to": "Kernel Driver", "label": "syscalls" },
                { "type": "connector", "start": "Kernel Driver", "end": "Hardware Device", "label": "MMIO / interrupts" }
            ]
        });
        let shapes = extract_board_shapes(&args);
        assert_eq!(shapes.len(), 5);
        assert_eq!(shapes[0]["op"], "box");
        assert_eq!(shapes[0]["title"], "Kernel Driver Architecture");
        assert_eq!(shapes[0]["label"], "User Space");
        assert_eq!(shapes[0]["sub"], "User apps & APIs");
        assert_eq!(shapes[3]["op"], "arrow");
        assert!(shapes[3]["from"].is_array());
        assert!(shapes[3]["to"].is_array());
    }

    #[test]
    fn synthesize_board_shapes_creates_valid_diagram_from_prose() {
        let prose = "Kernel Space: Runs with high privileges, where the kernel driver operates.\nUser Space: Where user applications run, communicating with the kernel driver.\nHardware Interrupts: Manages hardware interrupts to ensure devices can communicate with the CPU.";
        let shapes = synthesize_board_shapes("hey can you explain to me what a kernel driver is and how it works", prose);
        assert!(shapes.len() >= 5);
        assert_eq!(shapes[0]["op"], "box");
        assert!(shapes.iter().any(|s| s["op"] == "arrow"));
    }

    #[test]
    fn tables_do_not_inject_stray_arrows_and_describe_board_formats_markdown() {
        let args = json!({
            "shapes": [
                { "op": "table", "title": "TCP vs UDP", "cells": [["Feature", "TCP", "UDP"], ["Reliability", "Ordered & Acked", "Best-effort"]], "at": [0.1, 0.16], "size": [0.8, 0.5] },
                { "op": "box", "label": "Takeaway", "sub": "Pick TCP for accuracy, UDP for latency", "at": [0.1, 0.72], "size": [0.35, 0.14] },
                { "op": "box", "label": "Use Cases", "sub": "HTTPS vs Gaming/VoIP", "at": [0.55, 0.72], "size": [0.35, 0.14] }
            ]
        });
        let shapes = extract_board_shapes(&args);
        assert!(!shapes.iter().any(|s| s["op"] == "arrow"));
        let md = describe_board_shapes("TCP vs UDP", &shapes);
        assert!(md.contains("TCP vs UDP"));
        assert!(md.contains("Reliability"));
    }

    #[test]
    fn html_strip_regex_and_search_web_schema_never_panic() {
        let strip_scripts = regex::Regex::new(
            r"(?is)<script\b[^>]*>.*?</script>|<style\b[^>]*>.*?</style>|<noscript\b[^>]*>.*?</noscript>|<svg\b[^>]*>.*?</svg>|<template\b[^>]*>.*?</template>|<!--.*?-->",
        )
        .unwrap();
        let html = "<html><script>alert(1)</script><style>body{}</style><!-- secret --><p>Hello Rust</p></html>";
        let cleaned = strip_scripts.replace_all(html, " ");
        assert!(cleaned.contains("Hello Rust"));
        assert!(!cleaned.contains("alert(1)"));

        let ddg = decode_ddg_href("//duckduckgo.com/l/?uddg=https%3A%2F%2Fwww.rust-lang.org%2F&rut=abc");
        assert_eq!(ddg, "https://www.rust-lang.org/");

        let defs = schema_defs();
        assert!(defs.iter().any(|(n, _, _)| *n == "search_web"));
        assert!(defs.iter().any(|(n, _, _)| *n == "memory"));
        assert!(defs.iter().any(|(n, _, _)| *n == "routine"));

        // Dynamic tool subsetting drastically shrinks schemas on focused turns
        let board_tools = openai_tools_for(false, Some("explain how TCP works"));
        let board_arr = board_tools.as_array().unwrap();
        assert!(board_arr.len() <= 5, "Expected <=5 tools for pure whiteboard turn, got {}", board_arr.len());
        assert!(board_arr.iter().any(|t| t["function"]["name"] == "board"));

        let anth_tools = anthropic_tools_for(false, Some("explain how TCP works"));
        let last_anth = anth_tools.as_array().unwrap().last().unwrap();
        assert_eq!(last_anth["cache_control"]["type"], "ephemeral");

        // Music requests reach the native spotify tool
        for prompt in ["play blinding lights on spotify", "pause the music", "skip this song"] {
            assert!(needs_tools(prompt), "needs_tools should fire for {:?}", prompt);
            let tools = openai_tools_for(false, Some(prompt));
            assert!(
                tools.as_array().unwrap().iter().any(|t| t["function"]["name"] == "spotify"),
                "spotify tool missing for {:?}",
                prompt
            );
        }

        // Connected app prompts reach the native integration tool
        for prompt in [
            "check my unread emails in gmail",
            "list my github issues",
            "search my obsidian vault",
            "check my recent discord messages",
            "make a notion page",
            "what integrations do I have connected?",
        ] {
            assert!(needs_tools(prompt), "needs_tools should fire for {:?}", prompt);
            let tools = openai_tools_for(false, Some(prompt));
            assert!(
                tools.as_array().unwrap().iter().any(|t| t["function"]["name"] == "integration"),
                "integration tool missing for {:?}",
                prompt
            );
        }
    }
}
