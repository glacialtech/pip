# Pip browser companion

This optional Chromium extension connects to Pip on your own computer. It lets tasks use dedicated tab groups in your signed-in browser without moving your mouse or activating background tabs. It sends observations only when Pip requests a browser action.

## Pair once

1. Open Chrome's `chrome://extensions` or Edge's `edge://extensions` page.
2. Turn on Developer mode and choose **Load unpacked**.
3. Select this `browser-extension` folder.
4. In Pip Settings → Browser, copy the local address and pairing code.
5. Open this extension's toolbar popup, paste both fields, and click **Connect to Pip**.

Review the browser's requested permissions yourself. Pip does not silently install the extension or grant browser permissions. The pairing code grants access to this local browser connection; keep it private. Close Pip or use **Disconnect** in the popup to stop the connection. Removing `%APPDATA%/pip/browser/pairing.json` while Pip is closed creates a new code on the next launch and invalidates the previous pairing.

The default bridge is `http://127.0.0.1:17374`. It binds only to loopback, requires its random pairing token for every request, and rejects website origins. The extension reconnects after Pip restarts; reconnection can take up to 30 seconds. Only one browser profile is connected at a time.

## What works

- Open a background task tab and group it with that task's other tabs.
- List HTTP(S) tabs and observe visible page text, links, fields, and element references.
- Click, fill, select, scroll, and close task-owned tabs.
- Re-observe after an action to verify the actual result. References expire when a new observation is taken or navigation occurs.
- Read an existing HTTP(S) tab when the task asks for its context. Changes require a dedicated task tab.
- Capture a screenshot only when the task tab is already visible. Background tasks use DOM observations rather than taking the user's focus.

Password/payment credential fields, browser-internal pages, and file URLs are excluded. Cross-origin frames, canvas-only controls, native dialogs, downloads, and sites that reject synthetic DOM events may need the user's assistance. No arbitrary JavaScript evaluation tool is exposed.

## Development verification

Run `node --test scripts/browser-files.test.js scripts/browser-extension.test.js` from the project root. The bridge tests exercise real loopback HTTP authentication, extension polling/results, task routing, cancellation, and shutdown. Extension worker tests simulate Chrome APIs without touching user tabs. A manual unpacked-extension test in a user-approved browser profile is still required to verify browser permissions and a particular website.

Primary references: [Chrome worker lifecycle](https://developer.chrome.com/docs/extensions/develop/concepts/service-workers/lifecycle), [Chrome tab groups](https://developer.chrome.com/docs/extensions/reference/api/tabGroups), [Chrome scripting](https://developer.chrome.com/docs/extensions/reference/api/scripting).
