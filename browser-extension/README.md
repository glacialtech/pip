# Pip browser companion

This optional Chromium extension connects to Pip on your computer. It uses dedicated tab groups in your signed-in browser. When you ask Pip to open a site, it can bring that tab to the front. Background jobs open tabs without taking focus.

## Pair once

1. Open Chrome's `chrome://extensions` or Edge's `edge://extensions` page.
2. Turn on Developer mode and choose **Load unpacked**.
3. Select this `browser-extension` folder.
4. In Pip Settings → Browser, check the local address and select **Copy pairing code**.
5. Open the extension in the browser profile where you’re signed in. Match the local address, paste the code and choose **Connect to Pip**. Check that Pip shows your browser as connected.

After Pip updates, reload the extension once on that extensions page. Until then Pip can only read, open, navigate and scroll, and it says so.

Review the requested permissions before installing. Keep the pairing code private. **Disconnect** removes the saved code from this browser profile and notifies Pip. Closing Pip stops the connection but keeps your pairing for the next launch.

The default address is `http://127.0.0.1:17374`. If that port is busy, Pip uses another local port. Only one browser profile is active at a time; if another profile connects, automatic reconnect pauses in the previous profile until you click **Connect to Pip** there. If the extension fails to reconnect after a restart, compare the address in its popup with Settings → Browser. If the code is rejected, copy the current code from Settings and connect again.

## What works

- Open a tab and group it with that task's other tabs.
- List HTTP(S) tabs and observe visible page text, links, fields, and element references.
- Click, fill, select, scroll, and close task-owned tabs.
- Re-observe after an action to verify the actual result. References expire when a new observation is taken or navigation occurs.
- Read an existing HTTP(S) tab when the task asks for its context. Changes require a dedicated task tab.
- Capture a screenshot only when the task tab is already visible. Background tasks use DOM observations rather than taking the user's focus.

Password/payment credential fields, browser-internal pages, and file URLs are excluded. Cross-origin frames, canvas-only controls, native dialogs, downloads, and sites that reject synthetic DOM events may need the user's assistance. No arbitrary JavaScript evaluation tool is exposed.

## Development verification

Run `node --test scripts/browser-extension.test.js` from the project root. These tests run the worker with simulated Chrome APIs and a local HTTP test server. They cover pairing, command delivery, disconnects, tab ownership and blocked clicks without touching user tabs. To check browser permissions and site behavior, load the unpacked extension in a test profile and try a signed-in task.

Primary references: [Chrome worker lifecycle](https://developer.chrome.com/docs/extensions/develop/concepts/service-workers/lifecycle), [Chrome tab groups](https://developer.chrome.com/docs/extensions/reference/api/tabGroups), [Chrome scripting](https://developer.chrome.com/docs/extensions/reference/api/scripting).
