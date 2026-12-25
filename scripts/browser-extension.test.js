'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');
const http = require('node:http');
const { once } = require('node:events');
const { setTimeout: delay } = require('node:timers/promises');

const worker = fs.readFileSync(path.resolve(__dirname, '../browser-extension/worker.js'), 'utf8');
const token = '0123456789abcdef'.repeat(4);

function storage(data) {
  return {
    get: async (keys) => Object.fromEntries([].concat(keys).map(k => [k, structuredClone(data[k])])),
    set: async values => Object.assign(data, structuredClone(values)),
    remove: async key => { delete data[key]; },
  };
}

function runWorker(local = {}, overrides = {}) {
  const listeners = {};
  const on = name => ({ addListener(fn) { listeners[name] = fn; } });
  const chrome = {
    storage: { local: storage(local), session: storage({}) },
    runtime: { onMessage: on('message'), onStartup: on('startup'), onInstalled: on('install'), getPlatformInfo: async () => ({}) },
    alarms: { onAlarm: on('alarm'), get: async () => null, create: async () => {} },
  };
  const context = vm.createContext({
    chrome, URL, crypto: require('node:crypto').webcrypto, AbortController, AbortSignal,
    navigator: { userAgent: 'Edg/120' }, fetch, setTimeout, clearTimeout, ...overrides,
  });
  vm.runInContext(worker, context);
  const send = type => new Promise(resolve => listeners.message({ type }, {}, resolve));
  return { context, chrome, send, listeners };
}

async function until(condition) {
  for (let i = 0; i < 300; i++) {
    if (condition()) return;
    await delay(10);
  }
  assert.fail('Timed out waiting for extension state');
}

test('worker authenticates, polls, replies and disconnects during a pending poll', async t => {
  const requests = [];
  const server = http.createServer(async (req, res) => {
    let body = '';
    for await (const chunk of req) body += chunk;
    requests.push({ method: req.method, path: req.url, headers: req.headers, body: body && JSON.parse(body) });
    res.setHeader('Content-Type', 'application/json');
    if (req.url === '/poll') {
      if (requests.length > 2) return; // Hold the next poll until the client disconnects.
      res.end(JSON.stringify({ id: 'one', createdAt: Date.now(), taskId: 'job', call: { action: 'tabs' } }));
    } else res.end('{"ok":true}');
  });
  server.listen(0, '127.0.0.1');
  await once(server, 'listening');
  t.after(() => { server.close(); server.closeAllConnections(); });
  const local = { endpoint: 'http://127.0.0.1:' + server.address().port, token };
  const { chrome, send, listeners } = runWorker(local);
  chrome.tabs = { query: async () => [{ id: 8, url: 'https://example.test/' }, { id: 9, url: 'chrome://settings/' }] };
  await until(() => requests.length === 4);
  assert.equal(local.connectionStatus, 'Connected to Pip');
  assert.equal((await send('pip:disconnect')).message, 'Disconnected');
  await listeners.startup();
  assert.equal(local.token, undefined);
  assert.equal(local.connectionStatus, 'Disconnected');
  assert.deepEqual(requests.map(r => r.method + ' ' + r.path),
    ['POST /hello', 'GET /poll', 'POST /result', 'GET /poll', 'POST /disconnect']);
  assert.ok(local.clientId);
  for (const r of requests) {
    assert.equal(r.headers.authorization, 'Bearer ' + token);
    assert.equal(r.headers['x-pip-client'], local.clientId);
  }
  assert.deepEqual(requests[0].body, { clientId: local.clientId, browser: 'Edge', protocol: 2 });
  assert.equal(requests[2].body.id, 'one');
  assert.equal(requests[2].body.ok, true);
  assert.deepEqual(requests[2].body.result.tabs.map(tab => tab.tabId), [8]);
});

test('re-pairing cancels a pending hello and a rejected code never starts polling', async () => {
  const local = { token };
  const requests = [];
  const { send } = runWorker(local, { fetch: async (url, opts) => {
    requests.push({ url, ...opts });
    if (requests.length === 1) return new Promise((_, reject) => {
      opts.signal.addEventListener('abort', () => reject(opts.signal.reason));
    });
    return new Response('Unauthorized', { status: 401 });
  } });
  await until(() => requests.length === 1);
  local.token = 'b'.repeat(64);
  await send('pip:connect');
  await until(() => local.connectionStatus?.includes('Pairing rejected'));
  assert.equal(requests.length, 2);
  assert.equal(requests[0].signal.aborted, true);
  assert.equal(requests[1].headers.Authorization, 'Bearer ' + local.token);
  assert.ok(requests.every(r => r.url.endsWith('/hello')));
});

test('foreground opens are explicit, background tabs stay grouped and other tasks cannot change them', async () => {
  const { context, chrome } = runWorker();
  const tabs = [], groups = [], closed = [];
  chrome.tabs = {
    create: async opts => { const tab = { ...opts, id: tabs.length + 1, groupId: -1 }; tabs.push(tab); return tab; },
    group: async ({ tabIds, groupId }) => (tabs[tabIds - 1].groupId = groupId ?? tabIds),
    get: async id => tabs[id - 1],
    remove: async id => closed.push(id),
  };
  chrome.tabGroups = { update: async (id, opts) => groups.push([id, opts.collapsed]) };
  const open = { action: 'open', url: 'https://example.test/' };
  await context.perform({ taskId: 'job', call: open });
  await context.perform({ taskId: 'chat', call: { ...open, active: true } });
  await context.perform({ taskId: 'chat', call: open });
  assert.deepEqual(tabs.map(t => t.active), [false, true, false]);
  assert.deepEqual(groups, [[1, true], [2, false]]);
  assert.equal(tabs[2].groupId, 2);
  await assert.rejects(context.perform({ taskId: 'job', call: { action: 'close', tabId: 2 } }), /dedicated tab/);
  await context.perform({ taskId: 'chat', call: { action: 'keep', tabId: 2 } });
  await context.perform({ taskId: 'chat', call: { action: 'finish' } });
  assert.deepEqual(closed, [3]);
});

test('a covered target triggers neither the target nor an automatic consent click', async () => {
  let clicks = 0;
  const overlay = { tagName: 'BUTTON', innerText: 'Accept all', contains: () => false, click: () => clicks++ };
  const document = { elementFromPoint: () => overlay, querySelectorAll: () => [{ querySelectorAll: () => [overlay] }] };
  const node = {
    isConnected: true, tagName: 'BUTTON', getRootNode: () => document, getAttribute: () => null, matches: () => false,
    getBoundingClientRect: () => ({ width: 20, height: 10, left: 10, top: 10, right: 30, bottom: 20 }),
    contains: () => false, click: () => clicks++,
  };
  const { context } = runWorker({}, {
    document, innerWidth: 600, innerHeight: 400, getComputedStyle: () => ({ opacity: 1 }),
    __pipRefs: { nodes: new Map([['g1-1', node]]), targets: new Map([['g1-1', { role: 'button', name: 'button (unlabeled)', layer: '' }]]) },
  });
  const result = await context.pageAction({ action: 'click', ref: 'g1-1', dismiss: true });
  assert.equal(clicks, 0);
  assert.match(result.error, /covers this control/);
});

test('secure fields are protected and stale refs stop after the target changes', async () => {
  const secure = {
    isConnected: true, tagName: 'INPUT', type: 'password',
    matches: selector => selector.includes('password'),
    getAttribute: name => name === 'type' ? 'password' : null,
    querySelector: () => null,
  };
  const secureWorker = runWorker({}, { __pipRefs: { nodes: new Map([['g1-1', secure]]) } }).context;
  const blocked = await secureWorker.pageAction({ action: 'type', ref: 'g1-1', text: 'private' });
  assert.equal(blocked.code, 'PASSWORD_FIELD');
  assert.match(blocked.error, /enter passwords/);

  const target = {
    isConnected: true, tagName: 'BUTTON', type: '',
    matches: () => false, getAttribute: () => null, querySelector: () => null,
    getBoundingClientRect: () => ({ width: 40, height: 20, left: 10, top: 10, right: 50, bottom: 30 }),
  };
  const staleWorker = runWorker({}, {
    __pipRefs: { nodes: new Map([['g1-1', target]]), targets: new Map([['g1-1', { role: 'button', name: 'Continue', layer: '' }]]) },
    getComputedStyle: () => ({ display: 'block', visibility: 'visible', opacity: '1' }),
    innerWidth: 600, innerHeight: 400,
  }).context;
  target.getAttribute = name => name === 'aria-label' ? 'Delete account' : null;
  const stale = await staleWorker.pageAction({ action: 'click', ref: 'g1-1' });
  assert.equal(stale.code, 'stale_target');
  assert.match(stale.error, /Observe the page again/);
});

test('409 profile conflict pauses reconnect alarms until explicit connect, while 409 session reset re-hellos immediately', async t => {
  let mode = 'active', hellos = 0, polls = 0;
  const server = http.createServer(async (req, res) => {
    for await (const _ of req) {}
    res.setHeader('Content-Type', 'application/json');
    if (req.url === '/hello') {
      hellos++;
      res.end('{"ok":true,"connected":true}');
      return;
    }
    if (req.url === '/poll') {
      polls++;
      if (mode === 'reset') {
        mode = 'active';
        res.statusCode = 409;
        res.end('{"ok":false,"error":"Call /hello before polling."}');
        return;
      }
      if (mode === 'conflict') {
        res.statusCode = 409;
        res.end('{"ok":false,"error":"Another browser profile is connected. Call /hello to switch profiles."}');
        return;
      }
      res.statusCode = 204;
      res.end();
    }
  });
  server.listen(0, '127.0.0.1');
  await once(server, 'listening');
  t.after(() => { server.close(); server.closeAllConnections(); });

  const local = { endpoint: 'http://127.0.0.1:' + server.address().port, token };
  const { send, listeners } = runWorker(local);
  await until(() => polls >= 1);
  assert.equal(hellos, 1);

  // Simulate Pip desktop restarting (409 "Call /hello before polling.") -> immediate automatic /hello
  mode = 'reset';
  await until(() => hellos >= 2 && local.connectionStatus === 'Connected to Pip');

  // Simulate another browser profile taking over (409 "Another browser profile...") -> pause automatic reconnect
  mode = 'conflict';
  await until(() => local.pausedConflict === true && /Another browser profile/.test(local.connectionStatus || ''));
  const hellosAtConflict = hellos;
  await listeners.alarm({ name: 'pip-reconnect' });
  await listeners.startup();
  await delay(60);
  assert.equal(hellos, hellosAtConflict, 'paused profile must not steal session back on alarm or startup');

  // Explicit user Connect in popup clears pause and switches back
  mode = 'active';
  await send('pip:connect');
  await until(() => hellos === hellosAtConflict + 1 && local.connectionStatus === 'Connected to Pip');
  assert.equal(local.pausedConflict, undefined);
});

test('click that unloads document during navigation settles and observes the destination page', async () => {
  const { context, chrome } = runWorker();
  const tab = { id: 1, url: 'https://olx.ba/', title: 'OLX.ba', status: 'complete', windowId: 1, groupId: 5 };
  let scriptCalls = 0;
  chrome.tabs = {
    create: async () => tab,
    group: async () => 5,
    get: async () => tab,
    query: async () => [tab],
  };
  chrome.tabGroups = { update: async () => {} };
  chrome.scripting = {
    executeScript: async ({ args: [call] }) => {
      scriptCalls++;
      if (call.action === 'click') {
        tab.url = 'https://olx.ba/moje-olx/spaseni-oglasi';
        tab.title = 'Spašeni oglasi - OLX.ba';
        throw new Error('Frame with ID 0 was removed');
      }
      return [{ result: { title: tab.title, url: tab.url, elements: [{ ref: 'g1-1', role: 'link', name: 'Golf 7 2.0 TDI', href: '/artikal/123' }] } }];
    },
  };
  await context.perform({ taskId: 'chat', call: { action: 'open', url: 'https://olx.ba/', active: true } });
  const clicked = await context.perform({ taskId: 'chat', call: { action: 'click', tabId: 1, ref: 'g1-4' } });
  assert.equal(clicked.navigated, true);
  assert.equal(clicked.url, 'https://olx.ba/moje-olx/spaseni-oglasi');
  assert.equal(clicked.observation.elements[0].name, 'Golf 7 2.0 TDI');
  assert.equal(scriptCalls, 2);
});

// ---- a small page for pageAction ----
function fakePage(overrides = {}) {
  const document = { readyState: 'complete', title: 'Shop', activeElement: null, documentElement: {}, elementFromPoint: () => null, getElementById: () => null, querySelectorAll: () => [] };
  const element = ({ tag = 'BUTTON', attrs = {}, form = null, text = '', value = '' }) => {
    const node = {
      tagName: tag, isConnected: true, ownerDocument: document, form, innerText: text, value, readOnly: false, events: [], clicks: 0,
      getAttribute: (name) => attrs[name] ?? null,
      matches: (selector) => selector.includes('[type=password]') && attrs.type === 'password',
      closest: () => null, querySelector: () => null, contains: (other) => other === node,
      getRootNode: () => document,
      getBoundingClientRect: () => ({ width: 40, height: 20, left: 10, top: 10, right: 50, bottom: 30 }),
      dispatchEvent: (event) => { node.events.push(event.type); return true; },
      focus: () => { document.activeElement = node; },
      click: () => { node.clicks++; },
      setAttribute: (name, to) => { attrs[name] = to; },
    };
    return node;
  };
  class FakeEvent { constructor(type, init) { Object.assign(this, init, { type }); } }
  class FakeObserver { observe() {} disconnect() {} }
  const { context, chrome } = runWorker({}, {
    document, innerWidth: 600, innerHeight: 400, scrollY: 0, location: { href: 'https://shop.test/', origin: 'https://shop.test', pathname: '/', search: '' },
    getComputedStyle: () => ({ display: 'block', visibility: 'visible', opacity: '1' }),
    Event: FakeEvent, InputEvent: FakeEvent, KeyboardEvent: FakeEvent, PointerEvent: FakeEvent, MouseEvent: FakeEvent, MutationObserver: FakeObserver, ShadowRoot: class {},
    ...overrides,
  });
  // What observe leaves behind for these elements.
  const show = (nodes) => {
    context.__pipPage = 'p1';
    const seen = (node) => ({ role: { INPUT: 'textbox', TEXTAREA: 'textbox', SELECT: 'combobox', A: 'link' }[node.tagName] || 'button', name: node.getAttribute('aria-label'), layer: '' });
    context.__pipRefs = { version: 1, page: 'p1', nodes: new Map(Object.entries(nodes)), targets: new Map(Object.entries(nodes).map(([ref, node]) => [ref, seen(node)])) };
  };
  return { context, chrome, document, element, show };
}
const judged = (seen) => ({ page: seen.page, focus: seen.focus, role: seen.role, name: seen.name, submit: seen.form?.submit || '' });

test('the focused element is described with its form and without its value or new refs', async () => {
  const { context, document, element, show } = fakePage();
  const pay = element({ attrs: { 'aria-label': 'Place order' } });
  const form = { elements: [pay], getAttribute: () => '/order' };
  const field = element({ tag: 'INPUT', attrs: { 'aria-label': 'Card holder' }, form, value: 'Sam Private' });
  show({ 'g1-1': field });
  document.activeElement = field;
  const refs = context.__pipRefs;
  const seen = await context.pageAction({ action: 'focused' });
  assert.equal(seen.error, undefined);
  assert.deepEqual([seen.role, seen.name, seen.editable, seen.secure], ['textbox', 'Card holder', true, false]);
  assert.equal(seen.form.action, '/order');
  assert.equal(seen.form.submit, 'Place order');
  assert.deepEqual([seen.page, seen.version], ['p1', 1]);
  assert.ok(!JSON.stringify(seen).includes('Sam Private'));
  assert.equal(context.__pipRefs, refs);
  assert.deepEqual([field.events.length, pay.clicks], [0, 0]);
});

test('a key reaches only the control that was judged', async () => {
  const { context, document, element, show } = fakePage();
  const next = element({ attrs: { 'aria-label': 'Next' } }), send = element({ attrs: { 'aria-label': 'Send' } });
  show({ 'g1-1': next, 'g1-2': send });
  const press = (seen) => context.pageAction({ action: 'key', keys: 'enter', observe: false, expect: seen && judged(seen) });

  document.activeElement = next;
  const pressed = await press(await context.pageAction({ action: 'focused' }));
  assert.equal(pressed.error, undefined);
  assert.equal(next.clicks, 1);

  let seen = await context.pageAction({ action: 'focused' });
  document.activeElement = send;
  let moved = await press(seen);
  assert.equal(moved.code, 'focus_moved');
  assert.match(moved.error, /Observe the page again/);
  assert.equal(send.clicks, 0);

  // The same node with another label is another button.
  document.activeElement = next;
  seen = await context.pageAction({ action: 'focused' });
  next.setAttribute('aria-label', 'Delete account');
  moved = await press(seen);
  assert.equal(moved.code, 'focus_moved');

  assert.equal((await press(null)).code, 'unchecked');
  assert.equal(next.clicks, 1);
  assert.equal(send.events.length, 0);
});

test('a password field gets no value and no key that types', async () => {
  const { context, document, element, show } = fakePage();
  const secret = element({ tag: 'INPUT', attrs: { type: 'password', 'aria-label': 'Password' }, value: 'hunter2' });
  show({ 'g1-1': secret });
  document.activeElement = secret;
  const seen = await context.pageAction({ action: 'focused' });
  assert.deepEqual([seen.role, seen.secure], ['password', true]);
  assert.ok(!JSON.stringify(seen).includes('hunter2'));
  for (const keys of ['space', 'backspace', 'delete']) {
    assert.equal((await context.pageAction({ action: 'key', keys, observe: false, expect: judged(seen) })).code, 'PASSWORD_FIELD');
  }
  assert.equal((await context.pageAction({ action: 'type', ref: 'g1-1', text: 'x', observe: false })).code, 'PASSWORD_FIELD');
  assert.equal(secret.events.length, 0);
  assert.equal((await context.pageAction({ action: 'key', keys: 'tab', observe: false, expect: judged(seen) })).error, undefined);

  // Names of secret fields in other spellings, seen as plain text inputs.
  for (const attrs of [
    { name: 'newPassword' }, { id: 'card_number' }, { placeholder: 'Šifra' }, { autocomplete: 'one-time-code' },
    { placeholder: 'PIN' }, { placeholder: 'CVV2' }, { placeholder: 'Sigurnosni kod' },
    { placeholder: 'Broj platne kartice' }, { placeholder: 'Kartennummer' }, { placeholder: 'Numéro de carte' },
  ]) {
    const field = element({ tag: 'INPUT', attrs });
    document.activeElement = field;
    assert.equal((await context.pageAction({ action: 'focused' })).secure, true, JSON.stringify(attrs));
  }
  for (const attrs of [
    { placeholder: 'Šifra artikla' }, { name: 'sifra_proizvoda' }, { placeholder: 'Šifra robe' },
    { placeholder: 'Šifra usluge' }, { placeholder: 'Šifra kupca' }, { placeholder: 'Šifra dobavljača' },
    { placeholder: 'Šifra djelatnosti' }, { placeholder: 'Pin note' },
  ]) {
    const field = element({ tag: 'INPUT', attrs });
    document.activeElement = field;
    assert.equal((await context.pageAction({ action: 'focused' })).secure, false, JSON.stringify(attrs));
  }
});

test('visible text comes before icon alt or title and mismatched aria labels keep both', async () => {
  const { context, document, element } = fakePage();
  document.getElementById = (id) => (id === 'lbl' ? { innerText: 'Next' } : null);
  const nameOf = async (node) => {
    document.activeElement = node;
    return (await context.pageAction({ action: 'focused' })).name;
  };

  const payImg = element({ text: ' Pay now $25.00' });
  payImg.querySelector = (sel) => (sel === 'img[alt]' ? { getAttribute: () => 'PayPal' } : null);
  assert.equal(await nameOf(payImg), 'Pay now $25.00');

  const delSvg = element({ text: 'Delete account' });
  delSvg.querySelector = (sel) => (sel === 'svg title' ? { textContent: 'Trash icon' } : null);
  assert.equal(await nameOf(delSvg), 'Delete account');

  const iconOnly = element({ text: '' });
  iconOnly.querySelector = (sel) => (sel === 'img[alt]' ? { getAttribute: () => 'PayPal' } : null);
  assert.equal(await nameOf(iconOnly), 'PayPal');

  assert.equal(await nameOf(element({ attrs: { 'aria-label': 'Next' }, text: 'Buy now' })), 'Next (Buy now)');
  assert.equal(await nameOf(element({ attrs: { 'aria-labelledby': 'lbl' }, text: 'Buy now' })), 'Next (Buy now)');
  assert.equal(await nameOf(element({ attrs: { 'aria-label': 'Buy now' }, text: 'buy  now' })), 'Buy now');
  assert.equal(await nameOf(element({ attrs: { 'aria-label': 'Close dialog' }, text: 'Close' })), 'Close dialog');
  assert.equal(await nameOf(element({ attrs: { 'aria-label': 'Pay' }, text: 'Pay now $25' })), 'Pay now $25');

  const padded = await nameOf(element({ attrs: { 'aria-label': 'Continue '.repeat(10).trim() }, text: 'Buy now' }));
  assert.ok(padded.length <= 80, padded);
  assert.ok(padded.includes('(Buy now)'), padded);

  const editor = element({ tag: 'DIV', attrs: { 'aria-label': 'Message' }, text: 'hello world' });
  editor.isContentEditable = true;
  assert.equal(await nameOf(editor), 'Message');
});

test('typing with submit does not press Enter when the form got another button', async () => {
  const { context, element, show } = fakePage();
  const button = element({ attrs: { 'aria-label': 'Continue' } });
  const form = { elements: [button], getAttribute: () => null };
  const field = element({ tag: 'INPUT', attrs: { 'aria-label': 'Amount' }, form });
  show({ 'g1-1': field });
  const type = () => context.pageAction({ action: 'type', ref: 'g1-1', text: '5', submit: true, observe: false, expect: { page: 'p1', name: 'Amount', submit: 'Continue' } });
  assert.equal((await type()).submitted, true);
  assert.equal(button.clicks, 1);
  button.setAttribute('aria-label', 'Pay now');
  const held = await type();
  assert.equal(held.code, 'focus_moved');
  assert.match(held.error, /was typed, but Enter was not pressed/);
  assert.equal(button.clicks, 1);
});

test('refs from before a navigation are stale even when the new page uses the same numbers', async () => {
  const { context, element, show } = fakePage();
  const remove = element({ attrs: { 'aria-label': 'Next' } });
  show({ 'g1-1': remove });
  context.__pipRefs.page = context.__pipPage = 'p2';
  for (const action of ['click', 'type', 'select', 'focused']) {
    const stale = await context.pageAction({ action, ref: 'g1-1', text: 'x', value: 'x', expect: { page: 'p1', name: 'Next' } });
    assert.equal(stale.code, 'stale_target', action);
    assert.match(stale.error, /Observe the page again/);
  }
  assert.equal(remove.clicks, 0);
  assert.equal((await context.pageAction({ action: 'click', ref: 'g1-1', observe: false, expect: { page: 'p2', name: 'Pay' } })).code, 'stale_target');
  assert.equal((await context.pageAction({ action: 'click', ref: 'g1-1', observe: false, expiresAt: 1, expect: { page: 'p2', name: 'Next' } })).code, 'expired');
  assert.equal(remove.clicks, 0);
});

test('a covered field is neither typed in nor selected', async () => {
  const { context, document, element, show } = fakePage();
  const field = element({ tag: 'INPUT', attrs: { 'aria-label': 'City' } }), list = element({ tag: 'SELECT', attrs: { 'aria-label': 'Size' } });
  show({ 'g1-1': field, 'g1-2': list });
  document.elementFromPoint = () => ({ contains: () => false });
  for (const call of [{ action: 'type', ref: 'g1-1', text: 'x' }, { action: 'select', ref: 'g1-2', value: 'l' }]) {
    assert.equal((await context.pageAction({ ...call, observe: false })).code, 'covered');
  }
  assert.equal(field.events.length + list.events.length, 0);
});

test('a batch step keeps the refs and names the ones that no longer hold', async () => {
  const { context, element, show } = fakePage();
  const row = element({ attrs: { 'aria-label': 'Row' } }), swap = element({ attrs: { 'aria-label': 'Swap' } }), route = element({ attrs: { 'aria-label': 'Inbox' } });
  swap.click = () => { row.isConnected = false; };
  route.click = () => { context.location.href = 'https://shop.test/inbox'; };
  show({ 'g1-1': row, 'g1-2': swap, 'g1-3': route });
  const refs = context.__pipRefs;
  const did = await context.pageAction({ action: 'click', ref: 'g1-2', observe: false, expect: { page: 'p1', name: 'Swap' } });
  assert.equal(did.error, undefined);
  assert.equal(did.observation, undefined);
  assert.equal(context.__pipRefs, refs);
  assert.deepEqual([...did.stale], ['g1-1']);
  assert.equal(did.replaced, undefined);
  assert.equal((await context.pageAction({ action: 'click', ref: 'g1-1', observe: false })).code, 'stale_target');
  assert.equal((await context.pageAction({ action: 'click', ref: 'g1-3', observe: false })).replaced, true);
  // The steps themselves come one by one from Pip, which judges each of them.
  assert.match((await context.pageAction({ action: 'batch', steps: [{ action: 'click', ref: 'g1-2' }] })).error, /one at a time/);
});

test('a batch step that loads another page reports it without observing', async () => {
  const { context, chrome } = runWorker();
  const tab = { id: 1, url: 'https://shop.test/', title: 'Shop', status: 'complete', windowId: 1, groupId: 5 };
  const calls = [];
  chrome.tabs = { create: async () => tab, group: async () => 5, get: async () => tab, query: async () => [tab] };
  chrome.tabGroups = { update: async () => {} };
  chrome.scripting = { executeScript: async ({ args: [call] }) => {
    calls.push(call);
    if (call.ref === 'g1-2') { tab.url = 'https://shop.test/two'; throw new Error('Frame with ID 0 was removed'); }
    return [{ result: { clicked: call.ref, page: 'p1' } }];
  } };
  await context.perform({ taskId: 'chat', call: { action: 'open', url: tab.url } });
  let claims = 0;
  const claim = async () => { claims++; };
  const step = (ref) => context.perform({ taskId: 'chat', expiresAt: 99, call: { action: 'click', tabId: 1, ref, observe: false } }, undefined, claim);
  assert.equal((await step('g1-1')).navigated, undefined);
  const left = await step('g1-2');
  assert.deepEqual([left.navigated, left.url, left.observation], [true, 'https://shop.test/two', undefined]);
  assert.equal(claims, 2);
  assert.deepEqual(calls.map((call) => call.action), ['click', 'click']);
  assert.equal(calls[0].expiresAt, 99);

  // Pip gave up on the command while the page was loading.
  await assert.rejects(context.perform({ taskId: 'chat', call: { action: 'click', tabId: 1, ref: 'g1-1' } }, undefined, async () => { throw new Error('command expired'); }), /expired/);
  assert.equal(calls.length, 2);
  // Looking at the focus changes nothing, so it needs no claim.
  await context.perform({ taskId: 'chat', call: { action: 'focused', tabId: 1 } }, undefined, claim);
  assert.equal(claims, 2);
  await assert.rejects(context.perform({ taskId: 'job', call: { action: 'focused', tabId: 1 } }), /dedicated tab/);
});

test('the worker claims a command before the change and returns the code of an error', async t => {
  const seen = [];
  let polls = 0;
  const server = http.createServer(async (req, res) => {
    let body = '';
    for await (const chunk of req) body += chunk;
    res.setHeader('Content-Type', 'application/json');
    if (req.url === '/poll') {
      if (++polls > 1) return;
      return res.end(JSON.stringify({ id: 'one', createdAt: Date.now(), expiresAt: Date.now() + 5000, taskId: 'chat', call: { action: 'click', tabId: 1, ref: 'g1-1' } }));
    }
    seen.push([req.url, JSON.parse(body)]);
    res.end('{"ok":true,"protocol":2}');
  });
  server.listen(0, '127.0.0.1');
  await once(server, 'listening');
  t.after(() => { server.close(); server.closeAllConnections(); });
  const { chrome, send } = runWorker({ endpoint: 'http://127.0.0.1:' + server.address().port, token });
  const tab = { id: 1, url: 'https://shop.test/', status: 'complete' };
  chrome.storage.session = storage({ taskTabs: { chat: [1] } });
  chrome.tabs = { get: async () => tab, query: async () => [tab] };
  chrome.scripting = { executeScript: async () => { seen.push(['act']); return [{ result: { code: 'stale_target', error: 'gone' } }]; } };
  await until(() => seen.some(([route]) => route === '/result'));
  await send('pip:disconnect');
  assert.deepEqual(seen.slice(0, 4).map(([route]) => route), ['/hello', '/claim', 'act', '/result']);
  assert.deepEqual(seen[1][1], { id: 'one' });
  assert.deepEqual(seen[3][1], { id: 'one', ok: false, error: 'gone', code: 'stale_target' });
});
