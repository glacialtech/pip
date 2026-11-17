'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const vm = require('node:vm');
const { randomUUID } = require('node:crypto');

const Cards = require('../src/renderer/shared/cards');
const { FullscreenGuard } = require('../src/main/presence');
const { SkillRegistry } = require('../src/main/skills');
const { AgentWorkspaces } = require('../src/main/workspaces');
const { Execution } = require('../src/main/execution');
const { AgentRunner } = require('../src/main/agent-runner');
const { Database } = require('../src/main/db');
const { Attachments } = require('../src/main/attachments');
const { BrowserBridge } = require('../src/main/browser-bridge');

const temp = () => fs.mkdtempSync(path.join(os.tmpdir(), 'pip-heyclicky-'));
const pause = (ms = 5) => new Promise((r) => setTimeout(r, ms));
async function settled(runner) {
  const deadline = Date.now() + 4000;
  while (runner.jobs.size && Date.now() < deadline) await pause();
  assert.equal(runner.jobs.size, 0);
}
const fakeAgents = () => ({ start: () => 'agent', update() {}, finish() {} });

test('PipCards parses ::link, ::clip, ::status safely, rejects non-http URLs and strips speech cleanly', () => {
  const sample = 'Check ::link[Release notes]{url="https://example.com/notes"} and ::status[Tests]{state=ok note="all green"}\n::clip[Ship local first.]{by="Pip" source="Spec"}';
  const tokens = Cards.parseTokens(sample);
  assert.equal(tokens.filter((t) => t.type === 'link')[0].url, 'https://example.com/notes');
  assert.equal(tokens.filter((t) => t.type === 'status')[0].state, 'ok');
  assert.equal(tokens.filter((t) => t.type === 'clip')[0].by, 'Pip');

  const unsafe = Cards.parseTokens('Bad ::link[Click]{url="javascript:alert(1)"} and ::link[File]{url="file:///C:/Windows"}');
  assert.equal(unsafe.some((t) => t.type === 'link'), false);
  assert.equal(Cards.safeHttpUrl('javascript:alert(1)'), null);
  assert.equal(Cards.safeHttpUrl('https://pip.local/path'), 'https://pip.local/path');

  const spoken = Cards.stripCards(sample);
  assert.doesNotMatch(spoken, /::link|::status|::clip|url=/);
  assert.match(spoken, /Release notes/);
  assert.match(spoken, /Ship local first/);

  // Verify safe DOM rendering via renderTokens(text, { doc, openUrl })
  let openedUrl = '';
  const makeNode = (tag) => ({
    tag, className: '', textContent: '', title: '', style: {}, children: [], listeners: {},
    setAttribute() {},
    appendChild(child) { this.children.push(child); return child; },
    append(...items) { this.children.push(...items); },
    addEventListener(ev, fn) { this.listeners[ev] = fn; }
  });
  const doc = {
    createElement: (tag) => makeNode(tag),
    createTextNode: (value) => ({ tag: '#text', textContent: value }),
    createDocumentFragment: () => makeNode('#fragment')
  };
  const frag = Cards.renderTokens(sample, { doc, openUrl: (u) => { openedUrl = u; } });
  const linkNode = frag.children.find((n) => /gcard-link/.test(n.className || ''));
  assert.ok(linkNode);
  linkNode.listeners.click({ preventDefault() {} });
  assert.equal(openedUrl, 'https://example.com/notes');
});

test('FullscreenGuard hides notch and companion in fullscreen, respects islandOpen and restores on setting toggle', () => {
  let guardOn = true, islandOpen = false;
  const makeWin = () => {
    let visible = true;
    return {
      calls: [],
      isDestroyed: () => false,
      isVisible: () => visible,
      hide() { visible = false; this.calls.push('hide'); },
      showInactive() { visible = true; this.calls.push('showInactive'); },
      moveTop() { this.calls.push('moveTop'); }
    };
  };
  const notch = makeWin(), companion = makeWin();
  const guard = new FullscreenGuard({
    config: { raw: () => ({ overlay: { enabled: true, fullscreenGuard: guardOn }, companion: { enabled: true } }) },
    win: { notch, companion },
    isIslandOpen: () => islandOpen
  });

  assert.equal(guard.update(true, 'valorant.exe'), true);
  assert.equal(notch.isVisible(), false);
  assert.equal(companion.isVisible(), false);

  islandOpen = true;
  assert.equal(guard.update(false), true);
  assert.equal(companion.isVisible(), true);
  assert.equal(notch.isVisible(), false); // island is open, so notch stays hidden

  islandOpen = false;
  guard.update(true, 'mpv.exe');
  assert.equal(notch.isVisible(), false);
  guardOn = false;
  guard.sync(); // user disabled fullscreenGuard while fullscreen was active
  assert.equal(guard.active, false);
  assert.equal(notch.isVisible(), true);
  assert.equal(companion.isVisible(), true);
});

test('SkillRegistry discovers bundled SKILL.md playbooks and allows user overrides without exposing paths', () => {
  const userDir = temp();
  try {
    const customSkillDir = path.join(userDir, 'skills', 'custom-check');
    fs.mkdirSync(customSkillDir, { recursive: true });
    fs.writeFileSync(path.join(customSkillDir, 'SKILL.md'), '---\nname: custom-check\ndescription: Custom verification checklist.\n---\n# Checklist\n1. Check outputs.\n');
    const registry = new SkillRegistry({ rootDir: path.resolve(__dirname, '..'), userDataDir: userDir });
    const names = registry.list().map((s) => s.name);
    assert.ok(names.includes('browser-research'));
    assert.ok(names.includes('desktop-step'));
    assert.ok(names.includes('deliverables'));
    assert.ok(names.includes('custom-check'));
    assert.match(registry.read('custom-check').instructions, /# Checklist/);
    assert.match(registry.prompt(), /browser-research/);
    assert.throws(() => registry.read('missing-skill'), /Unknown skill/);
  } finally {
    fs.rmSync(userDir, { recursive: true, force: true });
  }
});

test('AgentWorkspaces isolates output folders, checks containment and redacts secrets in AGENTS.md', () => {
  const userDir = temp();
  try {
    const ws = new AgentWorkspaces({ userDataDir: userDir });
    const info = ws.ensure('task-1', { name: 'Price Researcher' });
    assert.ok(fs.existsSync(info.outputDir));
    assert.ok(fs.existsSync(info.tmpDir));
    assert.equal(ws.contains(path.join(info.outputDir, 'report.md'), info.dir), true);
    assert.equal(ws.contains(path.join(userDir, 'outside.txt'), info.dir), false);

    ws.appendNote(info, 'Used Bearer secret-token-1234567890 and sk-abcdefghijklmnopqrstuvwxyz123456 and apiKey=my_super_secret_98765');
    const notes = fs.readFileSync(info.notesFile, 'utf8');
    assert.doesNotMatch(notes, /secret-token-1234567890|sk-abcdefgh|my_super_secret_98765/);
    assert.match(notes, /\[REDACTED\]/);

    fs.writeFileSync(path.join(info.outputDir, 'summary.md'), '# Done');
    assert.equal(ws.listOutputFiles(info).length, 1);
  } finally {
    fs.rmSync(userDir, { recursive: true, force: true });
  }
});

test('AgentRunner + Execution gate live desktop actions behind Notch approval, use native tools with NO_TOOLS fallback, auto-register workspace outputs, and finish browser tabs', async () => {
  const userDir = temp();
  const db = await new Database(userDir).open();
  const config = {
    raw: () => ({
      api: { provider: 'openai', openai: { model: 'gpt-4o', apiKey: 'test' } },
      computerAccess: { enabled: true },
      agents: { confirmDesktop: true }
    })
  };
  const workspaces = new AgentWorkspaces({ userDataDir: userDir });
  const skills = new SkillRegistry({ rootDir: path.resolve(__dirname, '..'), userDataDir: userDir });
  const attachments = new Attachments({ userDataDir: userDir });
  const browserCalls = [];
  const fakeBrowser = {
    status: () => ({ connected: true }),
    execute: async (call, opts) => { browserCalls.push({ call, opts }); return { ok: true, result: { closed: 1 } }; }
  };
  const events = [];
  const execution = new Execution({ config, userDataDir: userDir, browser: fakeBrowser, attachments, workspaces, skills });

  let nativeRound = 0;
  const runner = new AgentRunner({
    config, db, agents: fakeAgents(), workspaces, skills, attachments, browser: fakeBrowser,
    emit: (name, payload) => events.push({ name, payload }),
    execute: (calls, o) => execution.execute(calls, o),
    streamChat: async ({ messages }) => {
      if (/Return ONLY/.test(messages[0].content)) return '["Write report and run risky cleanup"]';
      return 'Completed report and skipped cleanup as requested.';
    },
    chatTools: async () => {
      nativeRound++;
      if (nativeRound === 1) {
        return {
          text: 'Saving deliverable in workspace output.',
          calls: [{ id: 'c1', name: 'write', args: { path: 'report.md', content: '# Quarterly Findings\nAll good.' } }]
        };
      }
      if (nativeRound === 2) {
        return {
          text: 'Running risky delete command that requires approval.',
          calls: [{ id: 'c2', name: 'run', args: { cmd: 'Remove-Item C:\\temp\\old.log' } }]
        };
      }
      return { text: 'Report saved to report.md; skipped deleting old.log.', calls: [] };
    }
  });
  execution.onApproval = (req, sig) => runner.requestApproval(req.taskId, req, sig);

  const { taskId } = runner.start('Write report and clean temp log', { name: 'Analyst' });
  const waitApproval = Date.now() + 3000;
  while (Date.now() < waitApproval && runner.get(taskId)?.details?.phase !== 'waiting_approval') await pause(10);
  assert.equal(runner.get(taskId).details.phase, 'waiting_approval');
  assert.ok(events.some((e) => e.name === 'job:approval'));

  // Deny the risky delete command; the workspace write succeeded without needing approval!
  assert.equal(runner.respondApproval(taskId, false), true);
  await settled(runner);

  const finished = runner.get(taskId);
  assert.equal(finished.status, 'done');
  assert.ok(finished.details.artifacts.some((a) => a.name === 'report.md' && a.id));
  assert.ok(browserCalls.some((b) => b.call.action === 'finish' && b.opts.taskId === taskId));

  // Also verify automatic NO_TOOLS fallback to fenced pip-pc blocks:
  let fallbackStep = 0;
  const runnerFallback = new AgentRunner({
    config, db, agents: fakeAgents(), workspaces, skills, attachments,
    execute: (calls, o) => execution.execute(calls, o),
    chatTools: async () => { const err = new Error('Model does not support tools'); err.code = 'NO_TOOLS'; throw err; },
    streamChat: async ({ messages }) => {
      if (/Return ONLY/.test(messages[0].content)) return '["Read skill"]';
      fallbackStep++;
      if (fallbackStep === 1) return 'Reading skill.\n```pip-pc\n[{"tool":"skill","name":"deliverables"}]\n```';
      return 'Loaded deliverables skill.';
    }
  });
  const fb = runnerFallback.start('Check deliverables playbook');
  await settled(runnerFallback);
  assert.equal(runnerFallback.get(fb.taskId).status, 'done');

  db.close();
  fs.rmSync(userDir, { recursive: true, force: true });
});

function loadExtensionWorker() {
  const local = {}, session = {}, tabData = new Map(), calls = [];
  let nextId = 1;
  const storage = (bag) => ({
    get: async (keys) => Object.fromEntries((Array.isArray(keys) ? keys : [keys]).map((k) => [k, bag[k]])),
    set: async (patch) => Object.assign(bag, patch)
  });
  const chrome = {
    storage: { local: storage(local), session: storage(session) },
    runtime: { onMessage: { addListener() {} }, onInstalled: { addListener() {} }, onStartup: { addListener() {} }, getPlatformInfo: async () => ({ os: 'win' }) },
    alarms: { onAlarm: { addListener() {} }, create() {} },
    tabs: {
      create: async (options) => { const tab = { id: nextId++, groupId: -1, windowId: 1, status: 'complete', ...options }; tabData.set(tab.id, tab); return { ...tab }; },
      get: async (id) => { if (!tabData.has(id)) throw new Error('No such tab'); return { ...tabData.get(id) }; },
      query: async (query) => [...tabData.values()].filter((tab) => !query.active || tab.active),
      group: async (options) => { tabData.get(options.tabIds).groupId = options.groupId ?? 9; return options.groupId ?? 9; },
      remove: async (id) => { tabData.delete(id); calls.push(['remove', id]); },
      captureVisibleTab: async () => 'data:image/png;base64,AAAA'
    },
    tabGroups: { update: async (id, options) => calls.push(['groupUpdate', id, options]) },
    scripting: { executeScript: async (options) => { calls.push(['script', options]); return [{ result: { ok: true } }]; } }
  };
  const scope = { chrome, crypto: { randomUUID }, navigator: { userAgent: 'Chrome Test' }, URL, AbortController, setTimeout, clearTimeout, console };
  vm.createContext(scope);
  vm.runInContext(fs.readFileSync(path.resolve(__dirname, '../browser-extension/worker.js'), 'utf8') + '\nglobalThis.testing = { perform, pageAction };', scope);
  return { scope, calls, tabData, ...scope.testing };
}

test('browser extension keeps result tabs, closes scratch tabs on finish, blocks OTP/CVV/SSN fields, marks added elements, and runs batch steps', async () => {
  const dir = temp();
  const bridge = new BrowserBridge({ userDataDir: dir, port: 0 });
  assert.equal(bridge.status().connected, false);
  fs.rmSync(dir, { recursive: true, force: true });

  const { scope, calls, tabData, perform, pageAction } = loadExtensionWorker();
  const t1 = await perform({ taskId: 'job-1', taskTitle: 'Flight check', call: { action: 'open', url: 'https://example.com/search' } });
  const t2 = await perform({ taskId: 'job-1', taskTitle: 'Flight check', call: { action: 'open', url: 'https://example.com/result' } });
  assert.ok(calls.some((c) => c[0] === 'groupUpdate' && /Pip · Flight check/.test(c[2].title)));

  await perform({ taskId: 'job-1', call: { action: 'keep', tabId: t2.tabId, why: 'result' } });
  const fin = await perform({ taskId: 'job-1', call: { action: 'finish' } });
  assert.equal(fin.closedCount, 1);
  assert.equal(fin.keptCount, 1);
  assert.equal(tabData.has(t1.tabId), false); // scratch tab closed
  assert.equal(tabData.has(t2.tabId), true);  // kept result tab preserved

  // Test sensitive fields (OTP, CVV, SSN), delta added markers, and batch execution inside pageAction
  class El {
    constructor(tag, props = {}) {
      this.tagName = tag; this.isConnected = true; this.firstElementChild = null;
      this.nextElementSibling = null; this.childElementCount = 0; Object.assign(this, props);
    }
    getAttribute(name) { return name in this && this[name] != null ? String(this[name]) : null; }
    hasAttribute(name) { return this[name] != null; }
    getRootNode() { return {}; }
    querySelector() { return null; }
    closest() { return null; }
    getBoundingClientRect() { return { x: 12, y: 12, top: 12, bottom: 40, left: 12, right: 160, width: 148, height: 28 }; }
    matches(sel) { return /password|hidden/.test(sel) ? (this.type === 'password' || this.type === 'hidden') : /\binput|button\b/.test(sel); }
    dispatchEvent() {}
    click() { this.clicked = (this.clicked || 0) + 1; }
  }
  class Input extends El {
    constructor(type, props) { super('INPUT', { type, autocomplete: '', ...props }); this._value = ''; }
    get value() { return this._value; } set value(v) { this._value = v; }
  }

  const queryInput = new Input('text', { name: 'q', placeholder: 'Search flights' });
  const otpInput = new Input('text', { name: 'otp_code', placeholder: '6-digit verification code' });
  const cvvInput = new Input('text', { name: 'cvc', autocomplete: 'cc-csc' });
  const ssnInput = new Input('text', { name: 'ssn', placeholder: 'Social Security Number' });
  queryInput.nextElementSibling = otpInput;
  otpInput.nextElementSibling = cvvInput;
  cvvInput.nextElementSibling = ssnInput;

  Object.assign(scope, {
    document: {
      title: 'Checkout', readyState: 'complete',
      body: { firstElementChild: queryInput },
      documentElement: { scrollHeight: 900, appendChild() {} },
      getElementById: () => null,
      querySelectorAll: () => []
    },
    location: { href: 'https://example.com/checkout' },
    innerHeight: 900, innerWidth: 1280, scrollY: 0,
    getComputedStyle: () => ({ visibility: 'visible', display: 'block', cursor: 'auto' }),
    ShadowRoot: class {}, HTMLInputElement: Input, HTMLTextAreaElement: class {}, HTMLSelectElement: class {},
    Event: class { constructor(type) { this.type = type; } }
  });

  const obs1 = await pageAction({ action: 'observe' });
  assert.equal(obs1.elements.length, 1); // OTP, CVV, and SSN inputs are all omitted!
  assert.equal(obs1.elements[0].name, 'Search flights');

  // Add a new button to the DOM and verify delta marker `added: true`
  const goBtn = new El('BUTTON', { innerText: 'Search now' });
  ssnInput.nextElementSibling = goBtn;
  const obs2 = await pageAction({ action: 'observe' });
  assert.equal(obs2.elements.length, 2);
  assert.equal(obs2.addedCount, 1);
  assert.equal(obs2.elements.find((e) => e.name === 'Search now').added, true);

  // Batch type + click
  const batchRes = await pageAction({
    action: 'batch',
    steps: [
      { action: 'type', ref: obs2.elements[0].ref, text: 'BUD to TYO' },
      { action: 'click', ref: obs2.elements[1].ref }
    ]
  });
  assert.equal(batchRes.completed, 2);
  assert.equal(queryInput.value, 'BUD to TYO');
  assert.equal(goBtn.clicked, 1);
});

test('canonical Windows app resolution, control query fallbacks, and native auto-job/guide tool definitions', () => {
  const desktop = require('../src/main/desktop');
  const { openaiTools, CAPABILITIES_PROMPT } = require('../src/main/tool-defs');

  assert.deepEqual(desktop.resolveCanonicalApp('Settings'), { target: 'ms-settings:', wait: 'Settings', label: 'Windows Settings' });
  assert.deepEqual(desktop.resolveCanonicalApp('Windows Settings'), { target: 'ms-settings:', wait: 'Settings', label: 'Windows Settings' });
  assert.deepEqual(desktop.resolveCanonicalApp('Display Settings'), { target: 'ms-settings:display', wait: 'Settings', label: 'Display Settings' });
  assert.deepEqual(desktop.resolveCanonicalApp('Notepad'), { target: 'notepad.exe', wait: 'Notepad', label: 'Notepad', freshExe: true });
  assert.deepEqual(desktop.candidateQueries('Search box'), ['Search box', 'Search']);
  assert.deepEqual(desktop.candidateQueries('File menu'), ['File menu', 'File']);

  const defs = openaiTools();
  const byName = Object.fromEntries(defs.map((d) => [d.function.name, d.function]));
  assert.ok(byName.guide, 'guide tool is advertised');
  assert.ok(byName.web_fetch, 'web_fetch tool is advertised');
  assert.ok(byName.point.parameters.properties.x && byName.point.parameters.properties.y, 'point supports vision fallback coordinates');
  assert.ok(byName.type.parameters.properties.app, 'type supports target app verification');
  assert.match(CAPABILITIES_PROMPT, /AUTOMATICALLY spawn background job/i);
});

test('desktop input guard auto-refocuses Notepad after approval, grants task-scoped desktop lease, and refuses wrong-app typing', async () => {
  const realDesktop = require('../src/main/desktop');
  let currentFg = { process: 'Pip', title: 'Pip', isPip: true };
  const typedInto = [];
  let approvalsAsked = 0;

  const mockDesktop = {
    resolveCanonicalApp: (t) => realDesktop.resolveCanonicalApp(t),
    foregroundWindow: async () => currentFg,
    focus: async (name) => {
      if (/notepad/i.test(name)) {
        currentFg = { process: 'Notepad', title: 'Untitled - Notepad', isPip: false };
        return 'focused Untitled - Notepad (Notepad)';
      }
      return `error: no open window matches '${name}'`;
    }
  };

  const execution = new Execution({
    config: { raw: () => ({ computerAccess: { enabled: true }, agents: { confirmDesktop: true } }) },
    desktop: mockDesktop,
    execPcImpl: async ([call]) => {
      if (call.tool === 'open') {
        currentFg = { process: 'Notepad', title: 'Untitled - Notepad', isPip: false };
        return "[1] open: launched Notepad - 'Untitled - Notepad' (Notepad) is now open in front";
      }
      if (call.tool === 'type') {
        typedInto.push({ app: currentFg.process, text: call.text });
        return `[1] type: typed ${call.text}`;
      }
      return 'ok';
    },
    onApproval: async () => {
      approvalsAsked++;
      // Clicking Allow on the Notch briefly puts Pip in focus!
      currentFg = { process: 'Pip', title: 'Pip Notch', isPip: true };
      return { approved: true };
    }
  });

  const r1 = await execution.execute([{ tool: 'open', target: 'Notepad' }], { taskId: 'notepad-task' });
  assert.equal(r1.results[0].ok, true);
  assert.equal(approvalsAsked, 1);

  // Simulate clicking Allow stole focus back to Pip before step 2 runs:
  currentFg = { process: 'Pip', title: 'Pip Notch', isPip: true };

  // Next step in the SAME task should NOT re-prompt approval and should auto-refocus Notepad away from Pip!
  const r2 = await execution.execute([{ tool: 'type', text: 'Hello from a background agent', app: 'Notepad' }], { taskId: 'notepad-task' });
  assert.equal(r2.results[0].ok, true);
  assert.equal(approvalsAsked, 1, 'task-scoped desktop lease prevented second focus-stealing approval');
  assert.deepEqual(typedInto, [{ app: 'Notepad', text: 'Hello from a background agent' }]);

  // Now simulate Calculator failing to focus while Discord is foregrounded — typing MUST be blocked!
  currentFg = { process: 'Discord', title: 'Discord', isPip: false };
  const r3 = await execution.execute([{ tool: 'type', text: 'Wrong spot!', app: 'Calculator' }], { taskId: 'notepad-task' });
  assert.equal(r3.results[0].ok, false);
  assert.match(r3.results[0].error, /Refused to type into "Discord"/);
  assert.equal(typedInto.length, 1, 'never typed into Discord');
});

test('unpaired browser jobs succeed via HTTP snapshot fallback, keep only result URLs, and save deliverables', async () => {
  const http = require('node:http');
  const server = http.createServer((req, res) => {
    res.setHeader('content-type', 'text/html; charset=utf-8');
    if (req.url === '/hn') {
      res.end('<html><head><title>Hacker News</title></head><body><h1>Hacker News</h1><a href="https://example.com/hn-top">1. Local AI Companions Reach 60 FPS</a></body></html>');
    } else {
      res.end('<html><head><title>Lobsters</title></head><body><h1>Lobsters</h1><a href="https://example.com/lob-top">1. Writing Clean CommonJS Without Bundlers</a></body></html>');
    }
  });
  await new Promise((r) => server.listen(0, '127.0.0.1', r));
  const base = `http://127.0.0.1:${server.address().port}`;
  const userDir = temp();
  const db = await new Database(userDir).open();
  const workspaces = new AgentWorkspaces({ userDataDir: userDir });
  const skills = new SkillRegistry({ rootDir: path.resolve(__dirname, '..'), userDataDir: userDir });
  const attachments = new Attachments({ userDataDir: userDir });
  const openedExternal = [];
  const disconnectedBrowser = { status: () => ({ connected: false }) };

  const execution = new Execution({
    config: { raw: () => ({ api: { provider: 'openai', openai: { model: 'gpt-4o', apiKey: 'test' } }, computerAccess: { enabled: true } }) },
    userDataDir: userDir,
    browser: disconnectedBrowser,
    attachments,
    workspaces,
    skills,
    openExternalUrl: (u) => openedExternal.push(u)
  });

  let step = 0;
  let hnTabId = null;
  const runner = new AgentRunner({
    config: { raw: () => ({ api: { provider: 'openai', openai: { model: 'gpt-4o', apiKey: 'test' } }, computerAccess: { enabled: true } }) },
    db, agents: fakeAgents(), workspaces, skills, attachments, browser: disconnectedBrowser,
    onTaskEnd: (id) => execution.clearTaskState(id),
    execute: (calls, o) => execution.execute(calls, o),
    streamChat: async ({ messages }) => (/Return ONLY/.test(messages[0].content) ? '["Compare stories and save stories.md"]' : 'Saved comparison.'),
    chatTools: async ({ messages }) => {
      step++;
      if (step === 1) {
        return {
          text: 'Opening both sites.',
          calls: [
            { id: 'b1', name: 'browser', args: { action: 'open', url: `${base}/hn` } },
            { id: 'b2', name: 'browser', args: { action: 'open', url: `${base}/lobsters` } }
          ]
        };
      }
      if (step === 2) {
        const toolMsg = messages.find((m) => m.role === 'tool' && /Hacker News/.test(m.content));
        hnTabId = JSON.parse(toolMsg.content).result.tabId;
        return {
          text: 'Keeping HN tab and writing stories.md.',
          calls: [
            { id: 'b3', name: 'browser', args: { action: 'keep', tabId: hnTabId, why: 'result' } },
            { id: 'w1', name: 'write', args: { path: 'stories.md', content: '# Top Stories\n- HN: Local AI Companions Reach 60 FPS\n- Lobsters: Writing Clean CommonJS Without Bundlers\n' } }
          ]
        };
      }
      return { text: 'Compared both sites and saved stories.md.', calls: [] };
    }
  });

  try {
    const { taskId } = runner.start('Compare HN and Lobsters and save stories.md');
    await settled(runner);
    const task = runner.get(taskId);
    assert.equal(task.status, 'done');
    assert.ok(task.details.artifacts.some((a) => a.name === 'stories.md'));
    assert.deepEqual(openedExternal, [`${base}/hn`], 'kept ONLY the Hacker News result tab');
  } finally {
    db.close();
    await new Promise((r) => server.close(r));
    fs.rmSync(userDir, { recursive: true, force: true });
  }
});

test('AgentRunner cycles red/yellow/green/orange job blobs and TaskCards renders the 4-blob stage', async () => {
  const TaskCards = require('../src/renderer/home/task-cards');
  const userDir = temp();
  const db = await new Database(userDir).open();
  let holdResolve;
  const hold = new Promise((r) => { holdResolve = r; });

  const runner = new AgentRunner({
    config: { raw: () => ({ api: { provider: 'local', local: { model: 'qwen2.5vl:7b' } } }) },
    db, agents: fakeAgents(),
    streamChat: async ({ messages }) => {
      if (/Return ONLY/.test(messages[0].content)) { await hold; return '["Answer"]'; }
      return 'Done.';
    }
  });

  const ids = [1, 2, 3, 4].map((n) => runner.start(`Job ${n}`, { requiresTools: false }).taskId);
  const colors = ids.map((id) => runner.get(id).details.blobColor);
  assert.deepEqual(colors.sort(), ['green', 'orange', 'red', 'yellow']);
  holdResolve();
  await settled(runner);

  // Verify DOM rendering of the 4-blob stage and colored task cards
  const makeNode = (tag) => ({
    tag, className: '', textContent: '', title: '', id: '', dataset: {},
    style: { props: {}, setProperty(k, v) { this.props[k] = v; } },
    children: [],
    setAttribute(k, v) { this[k] = v; },
    append(...items) { this.children.push(...items); }
  });
  const doc = { createElement: (tag) => makeNode(tag), getElementById: () => null };
  const tasks = ids.map((id) => runner.get(id));
  tasks[0].details.phase = 'working';
  const stage = TaskCards.blobStage(tasks, { doc });
  assert.equal(stage.children.length, 4);
  assert.deepEqual(stage.children.map((c) => c.className.match(/blob-(red|yellow|green|orange)/)[1]), ['red', 'yellow', 'green', 'orange']);

  const card = TaskCards.taskCard(tasks[0], { g: {}, openThread() {}, doc });
  assert.match(card.className, /blob-(red|yellow|green|orange)/);
  assert.equal(card.children[0].children[0].dataset.mood, 'working');

  db.close();
  fs.rmSync(userDir, { recursive: true, force: true });
});

test('Notch Quick Ask focuses window + webContents without setFocusable churn, streams replies, and spawns auto-jobs', async () => {
  const userDir = temp();
  const db = await new Database(userDir).open();
  const handlers = new Map(), sent = [], winCalls = [], spawned = [];
  let prepared = false;
  const fakeNotch = {
    isDestroyed: () => false,
    isVisible: () => true,
    isFocused: () => true,
    setIgnoreMouseEvents: (v) => winCalls.push(['ignoreMouse', v]),
    setFocusable: () => { throw new Error('must not mutate focusable style at runtime'); },
    moveTop: () => winCalls.push(['moveTop']),
    focus: () => winCalls.push(['focus']),
    blur: () => winCalls.push(['blur']),
    webContents: { focus: () => winCalls.push(['webContents.focus']) }
  };
  const fakeRequire = (name) => {
    if (name === 'electron') return {
      app: { focus: (opts) => winCalls.push(['app.focus', opts]) },
      ipcMain: { handle: (ch, fn) => handlers.set(ch, fn) },
      shell: { openExternal: async () => {} }
    };
    if (name === './llm') return {
      streamChat: async ({ onDelta }) => {
        const reply = 'Quick answer ready.\n```pip-job\n{"task":"Check HN","name":"HN Check","role":"yellow"}\n```';
        for (const chunk of ['Quick ', 'answer ready.']) onDelta(chunk);
        return reply;
      }
    };
    if (name === './sysinfo') return { promptBlock: () => '' };
    if (name === './tool-defs') return require('../src/main/tool-defs');
    if (name === '../renderer/shared/mascot') return require('../src/renderer/shared/mascot');
    throw new Error('Unexpected import ' + name);
  };
  const box = { module: { exports: {} }, require: fakeRequire, AbortController, URL };
  vm.runInNewContext(fs.readFileSync(path.join(__dirname, '..', 'src', 'main', 'presence.js'), 'utf8'), box);

  const pres = box.module.exports.registerPresence({
    config: { raw: () => ({ api: { provider: 'openai', openai: { model: 'gpt-4.1', apiKey: 'sk-test' } } }) },
    db,
    runner: { start: (task, opts) => { const j = { taskId: 't1', name: opts.name, blobColor: opts.role }; spawned.push({ task, ...j }); return j; } },
    win: { notch: fakeNotch },
    sendTo: (target, ch, payload) => sent.push({ target, ch, payload }),
    broadcast: (ch, payload) => sent.push({ target: '*', ch, payload }),
    onPrepareQuick: () => { prepared = true; }
  });

  assert.equal(pres.openQuickPrompt(), true);
  assert.equal(prepared, true);
  assert.ok(winCalls.some((c) => c[0] === 'app.focus' && c[1]?.steal === true));
  assert.ok(winCalls.some((c) => c[0] === 'webContents.focus'));
  assert.ok(sent.some((s) => s.ch === 'notch:quick-open'));

  const res = await handlers.get('notch:ask')({}, { text: 'Check HN quickly' });
  assert.equal(res.text, 'Quick answer ready.');
  assert.equal(spawned.length, 1);
  assert.equal(spawned[0].blobColor, 'yellow');
  assert.ok(sent.some((s) => s.ch === 'notch:quick-done' && s.payload.text === 'Quick answer ready.'));

  db.close();
  fs.rmSync(userDir, { recursive: true, force: true });
});
