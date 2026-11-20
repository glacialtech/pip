'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const { CaptureProtection } = require('../src/main/capture-protection');
const { navigateTarget } = require('../src/main/tools');
const { openaiTools } = require('../src/main/tool-defs');
const { resolveCanonicalApp, candidateQueries } = require('../src/main/desktop');

test('capture protection leases never hide or focus windows and restore the preference', () => {
  let preferred = false;
  const changes = [];
  const windows = [
    { isDestroyed: () => false, setContentProtection: (value) => changes.push(value) },
    { isDestroyed: () => true, setContentProtection: () => assert.fail('destroyed window was touched') }
  ];
  const protection = new CaptureProtection({ windows: () => windows, preferred: () => preferred });
  assert.equal(protection.apply(), false);
  const releaseA = protection.acquire();
  const releaseB = protection.acquire();
  assert.equal(protection.active(), true);
  releaseA();
  assert.equal(protection.active(), true);
  releaseB();
  assert.equal(protection.active(), false);
  releaseB(); // idempotent
  preferred = true;
  assert.equal(protection.apply(), true);
  assert.deepEqual(changes, [false, true, true, true, false, true]);

  const main = fs.readFileSync(path.join(__dirname, '..', 'src', 'main', 'main.js'), 'utf8');
  assert.match(main, /setCaptureGuard\(async \(\) => captureProtection\.acquire\(\)\)/);
  const capture = main.slice(main.indexOf('async function captureScreen'), main.indexOf('// Ambient screen awareness'));
  assert.doesNotMatch(capture, /\.hide\(|showInactive|moveTop/);
});

function discordOps({ candidate = true, destination = true } = {}) {
  const events = [];
  let listCalls = 0;
  return {
    events,
    focus: async (app) => { events.push(['focus', app]); return 'focused Discord'; },
    press: async (keys) => { events.push(['press', keys]); return 'ok'; },
    type: async (text) => { events.push(['type', text]); return 'ok'; },
    wait: async (ms) => events.push(['wait', ms]),
    uiList: async (filter) => {
      events.push(['uiList', filter]);
      listCalls += 1;
      if (listCalls === 1) return candidate ? '[ListItem] rinfy @ (0.4, 0.3)' : 'Window: Discord - 0 elements';
      return destination ? '[Document] Direct Messages with rinfy' : 'Window: Discord - 0 elements';
    },
    screenText: async (filter) => {
      events.push(['screenText', filter]);
      return filter === 'Where would you like to go' ? '0 text lines on screen' : '0 text lines on screen';
    },
    uiClick: async () => 'ok', clickText: async () => 'ok'
  };
}

test('Discord navigation uses the quick switcher, verifies the user, and never types a message', async () => {
  const ops = discordOps();
  const result = await navigateTarget({ app: 'Discord', target: 'rinfy' }, ops);
  assert.match(result, /verified the name on screen/);
  assert.deepEqual(ops.events.filter(([kind]) => kind === 'press').map(([, value]) => value), ['ctrl+k', 'ctrl+a', 'enter']);
  assert.deepEqual(ops.events.filter(([kind]) => kind === 'type').map(([, value]) => value), ['@rinfy']);
  assert.equal(ops.events.some((event) => event.includes('message')), false);
});

test('Discord navigation backs out instead of opening an unverified search result', async () => {
  const ops = discordOps({ candidate: false });
  const result = await navigateTarget({ app: 'Discord', target: 'missing user' }, ops);
  assert.match(result, /^error: Discord's quick switcher did not show/);
  assert.equal(ops.events.some(([kind, value]) => kind === 'press' && value === 'enter'), false);
  assert.equal(ops.events.some(([kind, value]) => kind === 'press' && value === 'esc'), true);
});

test('native model tools advertise named in-app navigation', () => {
  const navigate = openaiTools().find((tool) => tool.function.name === 'navigate');
  assert.ok(navigate);
  assert.deepEqual(navigate.function.parameters.required, ['app', 'target']);
});

test('desktop resolver maps common web shortcuts, Windows tools, and stripped UI target queries', () => {
  assert.equal(resolveCanonicalApp('youtube')?.target, 'https://www.youtube.com');
  assert.equal(resolveCanonicalApp('snipping tool')?.target, 'snippingtool.exe');
  assert.equal(resolveCanonicalApp('storage settings')?.target, 'ms-settings:storagesense');
  const q = candidateQueries('click the Save button');
  assert.equal(q.includes('Save button'), true);
  assert.equal(q.includes('Save'), true);
});

test('whiteboard and companion renderers implement arc-length splines, overlap/border layout, and idle sleep', () => {
  const boardJs = fs.readFileSync(path.join(__dirname, '..', 'src', 'renderer', 'board', 'board.js'), 'utf8');
  assert.match(boardJs, /function buildPathGeo/);
  assert.match(boardJs, /quadraticCurveTo/);
  assert.match(boardJs, /drawArrowLabel/);
  assert.match(boardJs, /_boxLayout/);
  assert.match(boardJs, /holdTimer = setTimeout/);

  const companionJs = fs.readFileSync(path.join(__dirname, '..', 'src', 'renderer', 'companion', 'companion.js'), 'utf8');
  assert.match(companionJs, /function buildPathGeo/);
  assert.match(companionJs, /quadraticCurveTo/);
  assert.match(companionJs, /translate3d/);
});
