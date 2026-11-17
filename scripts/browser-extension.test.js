'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');
const { randomUUID } = require('node:crypto');
function worker() {
  const local = {}, session = {}, tabData = new Map(), calls = [];
  let nextId = 1;
  const storage = (bag) => ({ get: async (keys) => Object.fromEntries((Array.isArray(keys) ? keys : [keys]).map((k) => [k, bag[k]])), set: async (patch) => Object.assign(bag, patch) });
  const chrome = { storage: { local: storage(local), session: storage(session) },
    runtime: { onMessage: { addListener() {} }, onInstalled: { addListener() {} }, onStartup: { addListener() {} }, getPlatformInfo: async () => ({ os: 'win' }) },
    alarms: { onAlarm: { addListener() {} }, create() {} },
    tabs: {
      create: async (options) => { calls.push(['create', options]); const tab = { id: nextId++, groupId: -1, windowId: 1, status: 'complete', ...options }; tabData.set(tab.id, tab); return { ...tab }; },
      get: async (id) => { if (!tabData.has(id)) throw new Error('No such tab'); return { ...tabData.get(id) }; },
      query: async (query) => [...tabData.values()].filter((tab) => !query.active || tab.active),
      group: async (options) => { calls.push(['group', options]); tabData.get(options.tabIds).groupId = options.groupId ?? 7; return options.groupId ?? 7; },
      remove: async (id) => { tabData.delete(id); calls.push(['remove', id]); },
      captureVisibleTab: async (windowId) => { calls.push(['capture', windowId]); return 'data:image/png;base64,AAAA'; }
    }, tabGroups: { update: async (id, options) => calls.push(['groupUpdate', id, options]) },
    scripting: { executeScript: async (options) => { calls.push(['script', options]); return [{ result: { title: 'Fixture', elements: [] } }]; } }
  };
  const scope = { chrome, crypto: { randomUUID }, navigator: { userAgent: 'Chrome Test' }, URL, AbortController, setTimeout, clearTimeout, console };
  vm.createContext(scope); vm.runInContext(fs.readFileSync(path.resolve(__dirname, '../browser-extension/worker.js'), 'utf8') + '\nglobalThis.testing = { perform, pageAction };', scope);
  return { scope, calls, tabData, ...scope.testing };
}
test('extension opens background task tabs and reuses a separate group per task', async () => {
  const { perform, calls, tabData } = worker();
  const first = await perform({ taskId: 'task-a', call: { action: 'open', url: 'https://example.com' } });
  const second = await perform({ taskId: 'task-a', call: { action: 'open', url: 'https://example.org' } });
  assert.equal(tabData.get(first.tabId).active, false); assert.equal(tabData.get(second.tabId).active, false);
  assert.equal(calls.filter((c) => c[0] === 'group')[1][1].groupId, first.groupId);
  await assert.rejects(perform({ taskId: 'task-b', call: { action: 'close', tabId: first.tabId } }), /other task tabs/);
  await assert.rejects(perform({ taskId: 'task-a', call: { action: 'open', url: 'file:///private' } }), /HTTP/);
});
test('extension observes existing tabs, refuses background screenshots, and passes only validated task page commands', async () => {
  const { perform, calls, tabData } = worker();
  const own = await perform({ taskId: 'task-a', call: { action: 'open', url: 'https://example.com' } });
  await assert.rejects(perform({ taskId: 'task-a', call: { action: 'screenshot', tabId: own.tabId } }), /background/);
  assert.equal(calls.some((c) => c[0] === 'capture'), false);
  const observed = await perform({ taskId: 'task-b', call: { action: 'observe', tabId: own.tabId } }); assert.equal(observed.title, 'Fixture');
  tabData.get(own.tabId).active = true;
  assert.match((await perform({ taskId: 'task-a', call: { action: 'screenshot', tabId: own.tabId } })).image, /^data:image/);
  const script = calls.find((c) => c[0] === 'script')[1]; assert.equal(script.func.name, 'pageAction'); assert.equal(script.args[0].action, 'observe');
});
test('page observations omit password fields, reject stale refs and verify edits through a fresh observation', async () => {
  const { scope, pageAction } = worker();
  class El {
    constructor(tag, props = {}) { this.tagName = tag; this.isConnected = true; this.firstElementChild = null; this.nextElementSibling = null; this.childElementCount = 0; Object.assign(this, props); }
    getAttribute(name) { return name in this && this[name] != null ? this[name] : null; }
    hasAttribute(name) { return this[name] != null; }
    getRootNode() { return {}; }
    querySelector() { return null; }
    getBoundingClientRect() { return { x: 10, y: 10, top: 10, bottom: 35, left: 10, right: 180, width: 170, height: 25 }; }
    matches(sel) { return /password|hidden/.test(sel) ? (this.type === 'password' || this.type === 'hidden') : /\binput\b/.test(sel); }
    dispatchEvent() {}
  }
  class Input extends El {
    constructor(type, name) { super('INPUT', { type, name, autocomplete: '' }); this._value = ''; }
    get value() { return this._value; } set value(v) { this._value = v; }
  }
  const field = new Input('text', 'Search'), password = new Input('password', 'Password');
  field.nextElementSibling = password;
  Object.assign(scope, {
    document: { title: 'Fixture', readyState: 'complete', body: { firstElementChild: field }, documentElement: { scrollHeight: 800 } },
    location: { href: 'https://example.com' }, innerHeight: 800, innerWidth: 1200, scrollY: 0,
    getComputedStyle: () => ({ visibility: 'visible', display: 'block', cursor: 'auto' }),
    ShadowRoot: class {}, HTMLInputElement: Input, HTMLTextAreaElement: class {}, HTMLSelectElement: class {}, Event: class { constructor(type) { this.type = type; } }
  });
  const first = await pageAction({ action: 'observe' });
  assert.equal(first.elements.length, 1);              // the password field is withheld from the snapshot
  assert.equal(first.elements[0].name, 'Search');
  const changed = await pageAction({ action: 'type', ref: first.elements[0].ref, text: 'Pip query' });
  assert.equal(field.value, 'Pip query'); assert.equal(changed.characters, 9);
  assert.ok(changed.observation.elements.length >= 1); // the edit is verified through a fresh observation
  field.isConnected = false;                           // a removed element invalidates its ref
  assert.match((await pageAction({ action: 'type', ref: first.elements[0].ref, text: 'stale' })).error, /stale/);
});
