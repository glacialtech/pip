'use strict';

const APP_HINTS = {
  browser: 'Use web_search for Google or YouTube. Prefer the browser extension: observe the results, open the relevant link, then check its title and URL. Without it, use ui_snapshot and a screenshot. Ctrl+L focuses the address bar; Ctrl+F searches this page. Opening results is not the same as finding the answer.',
  youtube: 'Search with web_search engine youtube, then observe result titles and channels. Select a relevant video by its observed link/ref. Verify the watch page title and URL before reporting it found; only play it if requested. Ignore sponsored results when choosing an ordinary video.',
  discord: 'Ctrl+K opens Quick Switcher. @ filters people and # filters channels. Match an actual result, not text in the search field. Verify the destination via the message composer or heading. Duplicate display names need a username or server context. A visible name in the sidebar does not prove that DM is open.',
  vscode: 'Ctrl+P finds files; Ctrl+Shift+P opens Command Palette; Ctrl+G goes to a line; Ctrl+Shift+F searches the workspace. Observe the file name and visible code before pointing to it. Code in a terminal, search result, minimap or another tab is not necessarily the active editor.',
  jetbrains: 'Ctrl+Shift+N finds files; Ctrl+Shift+A finds actions; Ctrl+G goes to a line. Search Everywhere is double Shift. Keymaps can differ, so observe the dialog before typing. Verify the editor tab and code line before pointing at code.',
  explorer: 'Ctrl+L focuses the folder path; Ctrl+F searches the current folder. Read the location and filenames before choosing an item. Opening a folder does not verify that a requested file exists.',
  office: 'Alt+Q searches commands in supported Office apps. Use named controls and confirm the document title. Keep edits separate from saving or sharing.',
  slack: 'Ctrl+K opens the jump-to box for people and channels; match an actual result, not the typed text. Confirm the conversation header names the person/channel before typing. A draft is not sent until you choose send.',
  spotify: 'Ctrl+L (or the Search button) focuses search; type, then pick a specific track/artist/playlist from the observed results. Verify the now-playing bar before saying something is playing; only play it if asked.',
  terminal: 'This is a shell — prefer the run tool for commands instead of typing into the window. If you must type here, confirm the prompt and working directory first; never run destructive commands without asking.'
};

function appHint(app = '') {
  const name = String(app).toLowerCase();
  const key = /youtube/.test(name) ? 'youtube' : /discord/.test(name) ? 'discord'
    : /visual studio code|vs\s?code|^code$/.test(name) ? 'vscode'
      : /jetbrains|clion|intellij|pycharm|webstorm|rider/.test(name) ? 'jetbrains'
        : /explorer|files|folder/.test(name) ? 'explorer'
          : /word|excel|powerpoint|office/.test(name) ? 'office'
            : /slack/.test(name) ? 'slack'
              : /spotify/.test(name) ? 'spotify'
                : /terminal|powershell|cmd|command prompt|windows terminal/.test(name) ? 'terminal' : 'browser';
  return APP_HINTS[key];
}

function searchUrl({ engine = 'google', query } = {}) {
  const text = String(query ?? '').trim();
  if (!text || text.length > 2000) throw new Error('Search query must be 1 to 2000 characters.');
  if (!['google', 'youtube'].includes(engine)) throw new Error('Search engine must be google or youtube.');
  const url = new URL(engine === 'youtube' ? 'https://www.youtube.com/results' : 'https://www.google.com/search');
  url.searchParams.set(engine === 'youtube' ? 'search_query' : 'q', text);
  return url.href;
}

const normal = (value) => String(value || '').normalize('NFKC').trim().toLowerCase().replace(/^@/, '').replace(/\s+/g, ' ');
const failed = (value) => /^(?:error|refused):/i.test(String(value || '').trim());
function checkStopped(signal) { if (signal?.aborted) throw new Error('Stopped.'); }
function exactCandidates(snapshot, target) {
  return (snapshot?.elements || []).filter((e) => ['ListItem', 'DataItem'].includes(e.type) && normal(e.name) === normal(target));
}
function verifiedDiscordDestination(snapshot, target) {
  const wanted = normal(target);
  // The composer names its recipient. Search boxes, lists and broad document
  // titles are intentionally excluded: they often still contain the search query.
  return (snapshot?.elements || []).some((e) => ['Edit', 'Document'].includes(e.type)
    && [`message @${wanted}`, `message ${wanted}`].includes(normal(e.name)));
}
async function navigateTarget(call, ops, signal) {
  const app = String(call.app || call.application || '').replace(/[\r\n\t]+/g, ' ').trim().slice(0, 80);
  const target = String(call.target || call.user || call.name || '').replace(/[\r\n\t]+/g, ' ').trim().slice(0, 120);
  if (!app || !target) return 'error: specify an app and a destination name';
  const step = async (fn, ...args) => { checkStopped(signal); const out = await fn(...args); checkStopped(signal); if (failed(out)) throw new Error(out.replace(/^error:\s*/i, '')); return out; };
  await step(ops.focus, app);
  if (!/discord/i.test(app)) {
    return JSON.stringify({ status: 'focused', app, target, hint: appHint(app), next: 'Observe the window and use its search or an exact named control to continue. Destination has not been opened yet.' });
  }
  await step(ops.press, 'ctrl+k');
  await step(ops.wait, 250);
  const initial = await step(ops.snapshot);
  if (!initial.focused || !['Edit', 'ComboBox'].includes(initial.focused.type)
      || !/quick switch|where would|search/i.test(initial.focused.name || '')) {
    return 'error: Discord quick switcher search field could not be verified. Observe the screen before typing.';
  }
  await step(ops.press, 'ctrl+a');
  await step(ops.type, '@' + target.replace(/^@/, ''));
  await step(ops.wait, 500);
  let found;
  for (let attempt = 0; attempt < 3; attempt++) {
    found = await step(ops.snapshot);
    if (exactCandidates(found, target).length) break;
    await step(ops.wait, 350);
  }
  const choices = exactCandidates(found, target);
  if (choices.length !== 1) {
    await step(ops.press, 'esc');
    return `error: Discord returned ${choices.length} exact accessible results for "${target}". Use the current screenshot to resolve the exact username; no result was selected.`;
  }
  // Invoke the exact freshly observed candidate, never Enter on an unknown default.
  await step(ops.activate, { ref: choices[0].ref, window: found.window.handle });
  await step(ops.wait, 500);
  const destination = await step(ops.snapshot);
  if (!verifiedDiscordDestination(destination, target)) {
    return JSON.stringify({ status: 'needs_verification', target, window: destination.window, next: 'A matching result was selected. Verify the conversation heading and recipient from the current screenshot before typing a message.' });
  }
  return JSON.stringify({ status: 'verified', app: 'Discord', recipient: target, evidence: 'The current message composer names this recipient.', sent: false });
}

module.exports = { APP_HINTS, appHint, searchUrl, navigateTarget, exactCandidates, verifiedDiscordDestination, checkStopped };
