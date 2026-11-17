'use strict';
// Real Electron windows, isolated profile. Run with Electron, optionally passing an
// older app.asar and "baseline" to compare idle metrics without exercising its UI.
const { app, BrowserWindow } = require('electron');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const root = process.argv[2] ? path.resolve(process.argv[2]) : path.resolve(__dirname, '..');
const baseline = process.argv[3] === 'baseline';
const profile = fs.mkdtempSync(path.join(os.tmpdir(), 'pip-window-check-'));
app.setPath('userData', profile);
app.setLoginItemSettings = () => {};
fs.writeFileSync(path.join(profile, 'config.json'), JSON.stringify({
  configVersion: 2, launchAtLogin: false, greetOnLaunch: false, manageOllama: false,
  manageWhisper: false, manageTts: false, hotkey: '', askHotkey: '', dictationHotkey: '', textHotkey: ''
}));
const moduleAt = (name) => require(path.join(root, 'src', 'main', name));
moduleAt('updates').maybePrompt = () => {};
moduleAt('notch-events').NotchEventManager.prototype.morningBrief = async () => {};
moduleAt('browser-bridge').BrowserBridge.prototype.start = async () => {};
moduleAt('voice-input').VoiceInput.prototype.start = () => false;
const wait = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
app.on('browser-window-created', (_event, window) => {
  window.webContents.on('console-message', (_e, level, message, line, source) => {
    if (level >= 3) console.error(`${source}:${line} ${message}`);
  });
});
const childWindow = (part) => BrowserWindow.getAllWindows().find((w) => w.webContents.getURL().includes('/' + part + '/'));
async function until(predicate, label) {
  for (let i = 0; i < 120; i++) { if (await predicate()) return; await wait(50); }
  throw new Error('Timed out: ' + label);
}
async function run() {
  moduleAt('main');
  await until(() => childWindow('notch')?.isVisible(), 'visible notch');
  await wait(baseline ? 11000 : 2000);
  app.getAppMetrics(); // seed CPU deltas before measuring a settled desktop
  await wait(5000);
  const metrics = app.getAppMetrics();
  console.log(JSON.stringify({
    baseline, windows: BrowserWindow.getAllWindows().length, processes: metrics.length,
    privateMiB: Math.round(metrics.reduce((n, proc) => n + (proc.memory.privateBytes || 0), 0) / 1024),
    cpuPercent: Number(metrics.reduce((n, proc) => n + Math.max(0, proc.cpu.percentCPUUsage), 0).toFixed(2))
  }));
  if (baseline) return;
  assert.equal(BrowserWindow.getAllWindows().length, 1);
  const notch = childWindow('notch');
  await notch.webContents.executeJavaScript('window.pip.focusHome()');
  let home;
  await until(() => { home = childWindow('home'); return home?.isVisible(); }, 'first lazy chat open');
  try {
    await until(() => home.webContents.executeJavaScript("!document.querySelector('#island').classList.contains('closed')"), 'expanded island');
  } catch (error) {
    console.error(await home.webContents.executeJavaScript("JSON.stringify({visibility: document.visibilityState, focused: document.hasFocus(), island: document.querySelector('#island').outerHTML.slice(0,160)})"));
    throw error;
  }
  await home.webContents.executeJavaScript("window.PipHome.openSettings(); document.querySelector('#input').value = 'Keep this draft'");
  for (let i = 0; i < 3; i += 1) {
    await wait(520);
    await home.webContents.executeJavaScript('window.islandClose()');
    await until(() => notch.isVisible(), 'notch prepaint');
    assert.equal(home.isVisible(), true, 'notch is in place before chat disappears');
    await until(() => !home.isVisible(), 'fold complete');
    await notch.webContents.executeJavaScript('window.pip.focusHome()');
    await until(() => home.isVisible(), 'reopened island');
  }
  assert.equal(await home.webContents.executeJavaScript("document.querySelector('#input').value"), 'Keep this draft');
  console.log('Three native window handoffs passed. The draft survived.');
  await home.webContents.executeJavaScript("window.pip.setState('thinking')");
  await until(() => childWindow('companion')?.isVisible(), 'companion wakes for activity');
  await home.webContents.executeJavaScript("window.pip.setState('idle')");
  await wait(10500);
  await until(() => !childWindow('companion'), 'docked companion releases its window');
  console.log('Companion woke on activity and released its window after docking.');
}
run().then(() => app.quit()).catch((error) => { console.error(error.stack); app.exit(1); });
