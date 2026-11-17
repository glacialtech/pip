'use strict';
const { app, BrowserWindow } = require('electron');
const fs = require('node:fs');
const path = require('node:path');
const os = require('node:os');
const assert = require('node:assert/strict');
const { execFileSync } = require('node:child_process');
const temp = fs.mkdtempSync(path.join(os.tmpdir(), 'pip-ui-'));
const output = path.resolve(__dirname, '../artifacts');
fs.mkdirSync(output, { recursive: true });
app.setPath('userData', temp);
fs.writeFileSync(path.join(temp, 'config.json'), JSON.stringify({
  configVersion: 2, launchAtLogin: false, greetOnLaunch: false,
  manageOllama: false, manageWhisper: false, manageTts: false,
  voice: { enabled: false }, hotkey: '', askHotkey: ''
}));
const errors = [];
app.on('browser-window-created', (_event, win) => {
  win.webContents.on('console-message', (_event, level, message) => { if (level >= 3) errors.push(message); });
  win.webContents.on('render-process-gone', (_event, details) => errors.push('Renderer exited: ' + details.reason));
});
const pause = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
async function until(fn, label) {
  const deadline = Date.now() + 20000;
  while (Date.now() < deadline) { if (await fn()) return; await pause(100); }
  throw new Error('Timed out: ' + label);
}
async function screenshot(win, name) {
  await win.webContents.executeJavaScript('new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)))');
  const image = await win.webContents.capturePage(); fs.writeFileSync(path.join(output, name + '.png'), image.toPNG());
}
async function run() {
  execFileSync('node', ['-e', `
    const { Database } = require(${JSON.stringify(path.resolve(__dirname, '../src/main/db'))});
    (async () => {
      const db = await new Database(process.argv[1]).open();
      const older = db.createThread('A place for small ideas'); db.addMessage(older.id, 'user', 'A place to collect ideas.');
      await new Promise(r => setTimeout(r, 5));
      const thread = db.createThread('Making room for the afternoon');
      db.addMessage(thread.id, 'user', 'Help me make a little room in my afternoon.');
      db.addMessage(thread.id, 'assistant', 'Let’s keep it simple. Pick the one thing you’d feel good about finishing today.\\n\\n- Give it a quiet **25 minutes**.\\n- Put the smaller things in a list for later.\\n- Leave a little space between tasks.\\n\\nWhat’s taking up the most room in your head?'); db.close();
    })().catch(e=>{ console.error(e); process.exitCode=1; });
  `, temp], { windowsHide: true });
  require('../src/main/main');
  await until(() => BrowserWindow.getAllWindows().length === 3, 'three app windows');
  const windows = BrowserWindow.getAllWindows();
  await until(() => windows.every((w) => !w.webContents.isLoading()), 'renderer load');
  const home = windows.find((w) => w.webContents.getURL().includes('/home/'));
  const notch = windows.find((w) => w.webContents.getURL().includes('/notch/'));
  const companion = windows.find((w) => w.webContents.getURL().includes('/companion/'));
  assert.ok(home && notch && companion);
  const js = (source) => home.webContents.executeJavaScript(source);
  await until(() => js("document.querySelectorAll('.thread-row').length === 2"), 'conversation history');
  assert.equal((await js('window.pip.getSettings()')).tts.mode, 'api');
  await js("document.querySelector('.thread').click()");
  await until(() => js("document.querySelectorAll('.msg.assistant').length === 1"), 'saved transcript');
  assert.equal(await js("document.querySelectorAll('.msg.assistant li').length"), 3);
  await screenshot(home, 'conversations');
  await js("document.querySelector('#threadSearch').value='no such conversation'; document.querySelector('#threadSearch').dispatchEvent(new Event('input'))");
  assert.equal(await js("document.querySelectorAll('.thread-row').length"), 0);
  await js("document.querySelector('#threadSearch').value=''; document.querySelector('#threadSearch').dispatchEvent(new Event('input')); document.querySelector('#newChat').click()");
  assert.equal(await js("Boolean(document.querySelector('#emptyHint'))"), true);
  await screenshot(home, 'new-conversation');
  await js("document.querySelector('#openSettings').click()");
  assert.equal(await js("document.querySelector('#settingsView').classList.contains('hidden')"), false);
  await js("document.querySelector('[data-cat=voice].sv-nav-btn').click()");
  assert.equal(await js("document.querySelector('#svCatTitle').textContent"), 'Voice');
  await screenshot(home, 'voice-settings');
  await js("document.querySelector('#settingsBack').click()");
  home.setSize(720, 560);
  await pause(200);
  assert.equal(await js('document.documentElement.scrollWidth <= innerWidth'), true);
  await screenshot(home, 'conversations-small');
  home.setSize(1160, 800);
  await notch.webContents.executeJavaScript("document.querySelector('#presence').click()");
  await pause(450);
  assert.equal(await notch.webContents.executeJavaScript("document.querySelector('#presence').getAttribute('aria-expanded')"), 'true');
  assert.ok(notch.getBounds().height > await notch.webContents.executeJavaScript("document.querySelector('#notch').getBoundingClientRect().height"));
  await screenshot(notch, 'notch-expanded');
  await notch.webContents.executeJavaScript("document.dispatchEvent(new KeyboardEvent('keydown',{key:'Escape'}))");
  assert.equal(await notch.webContents.executeJavaScript("document.querySelector('#presence').getAttribute('aria-expanded')"), 'false');
  for (const win of windows) {
    assert.deepEqual(await win.webContents.executeJavaScript("[...document.images].filter(i=>i.getAttribute('src') && i.complete && !i.naturalWidth).map(i=>i.getAttribute('src'))"), []);
  }
  assert.deepEqual(errors, []);
  console.log('UI checks passed: windows, bridge, history, Markdown, search, empty state, integrated settings, small layout, notch, assets, renderer errors.');
  console.log('Screenshots: ' + output);
}
run().then(() => app.quit()).catch((error) => { console.error(error.stack || error); app.exit(1); });
