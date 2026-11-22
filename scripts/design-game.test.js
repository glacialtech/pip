'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const { SkillRegistry } = require('../src/main/skills');
const { Execution } = require('../src/main/execution');
const { options, observeGame, frameContent, describeFrames } = require('../src/main/game-understanding');
const { openaiTools, openaiAgentTools, anthropicTools } = require('../src/main/tool-defs');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const { Database } = require('../src/main/db');
const { AgentRunner } = require('../src/main/agent-runner');

test('five design skills and the game method are discoverable, routed and bounded', () => {
  const skills = new SkillRegistry();
  const cases = [
    ['frontend-design', 'redesign this landing page'],
    ['web-design-guidelines', 'audit my UI for accessibility'],
    ['ui-ux-pro-max', 'improve the user experience'],
    ['interaction-design', 'smooth out transitions'],
    ['design-system-patterns', 'add design tokens'],
    ['game-understanding', 'what should I do in this game?']
  ];
  for (const [name, prompt] of cases) {
    assert.ok(skills.list().some((s) => s.name === name), name);
    assert.match(skills.context(prompt), new RegExp(`\\[${name} playbook`));
    assert.equal(skills.read(name).truncated, false);
  }
  assert.equal(skills.context('good morning'), '');
  const mixed = skills.context('redesign the UI design system with animation and accessibility');
  assert.equal((mixed.match(/playbook for this task/g) || []).length, 2);
  assert.ok(mixed.length < 6000);
  assert.match(skills.read('ui-ux-pro-max').instructions, /not the Python search engine/);
  assert.match(skills.read('ui-ux-pro-max', { resource: 'references/quick-reference.md' }).instructions, /Accessibility/);
  assert.match(skills.read('game-understanding').instructions, /observed.*inferred.*unknown/);
});

test('game observation enforces a small capture budget and ordered metadata without input actions', async () => {
  let count = 0, time = 1000;
  const captures = [];
  const observation = await observeGame({ frames: 3, intervalMs: 500 }, {
    captureScreen: async () => { const image = `data:image/png;base64,frame${++count}`; captures.push(image); return image; },
    foreground: async () => ({ pid: 3, title: 'A game', process: 'game.exe' }),
    wait: async (ms) => { time += ms; }, now: () => time
  });
  assert.deepEqual(observation.images, captures);
  assert.deepEqual(observation.result.frames.map((f) => [f.frame, f.elapsedMs, f.timestampMs]), [[1, 0, 1000], [2, 500, 1500], [3, 1000, 2000]]);
  assert.equal(observation.result.continuousRecording, false);
  assert.deepEqual(frameContent(captures).filter((p) => p.type === 'image_url').map((p) => p.image_url.url), captures);
  assert.match(frameContent(captures)[3].text, /Frame 2/);
  for (const args of [{ frames: 0 }, { frames: 4 }, { frames: 1.5 }, { frames: '2' }, { frames: null }, { intervalMs: 249 }, { intervalMs: 1501 }, { intervalMs: NaN }]) {
    assert.throws(() => options(args), /1–3 frames/);
  }
});

test('a foreground switch, failed capture or cancellation never yields a partial sequence', async () => {
  let foregroundCall = 0;
  await assert.rejects(observeGame({ frames: 1 }, {
    captureScreen: async () => 'data:image/png;base64,frame', foreground: async () => ({ pid: ++foregroundCall })
  }), /Foreground window changed/);
  await assert.rejects(observeGame({ frames: 1 }, { captureScreen: async () => null }), /no usable image/);
  await assert.rejects(observeGame({ frames: 1 }, { captureScreen: async () => { throw new Error('GPU capture failed'); } }), /GPU capture failed/);
  const ctrl = new AbortController(); let count = 0;
  await assert.rejects(observeGame({ frames: 2 }, {
    captureScreen: async () => { count++; return 'data:image/png;base64,frame'; },
    signal: ctrl.signal, wait: async () => ctrl.abort()
  }), { name: 'AbortError' });
  assert.equal(count, 1);
});

test('executor returns complete game frames and respects computer-access settings', async () => {
  let captures = 0;
  const execution = new Execution({ config: { raw: () => ({ computerAccess: { enabled: true } }) },
    captureScreen: async () => { captures++; return 'data:image/png;base64,one'; },
    desktop: { foregroundWindow: async () => ({ title: 'Game', process: 'game.exe', pid: 4 }) }
  });
  const out = await execution.execute([{ tool: 'game_observe', frames: 1 }]);
  assert.equal(out.results[0].ok, true);
  assert.equal(out.results[0].result.frames.length, 1);
  assert.equal(out.images.length, 1);
  execution.config = { raw: () => ({ computerAccess: { enabled: false } }) };
  const denied = await execution.execute([{ tool: 'game_observe', frames: 1 }]);
  assert.equal(denied.results[0].ok, false);
  assert.equal(captures, 1);
  for (const tools of [openaiTools(), openaiAgentTools()]) assert.ok(tools.some((t) => t.function.name === 'game_observe'));
  assert.ok(anthropicTools().some((t) => t.name === 'game_observe'));
});

test('local vision receives every frame in order, not just the first screenshot', async () => {
  const calls = [], images = ['data:image/png;base64,one', 'data:image/png;base64,two', 'data:image/png;base64,three'];
  const notes = await describeFrames({ describe: async (args) => { calls.push(args); return `visible health ${100 - calls.length * 10}`; } }, {}, images, 'what changed?', new AbortController().signal);
  assert.deepEqual(calls.map((c) => c.image), images);
  assert.match(calls[2].question, /Frame 3\/3/);
  assert.match(notes, /Frame 1: visible health 90/);
  assert.match(notes, /Frame 3: visible health 70/);
});

test('background agents receive ordered game frames and release previous image payloads', async () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'pip-game-'));
  const db = await new Database(dir).open();
  let rounds = 0, captures = 0, verified = false;
  const runner = new AgentRunner({
    config: { raw: () => ({ api: { provider: 'openai', openai: { model: 'gpt-4o', apiKey: 'test' } }, computerAccess: { enabled: true } }) },
    db, agents: { start: () => 'game-agent', update() {}, finish() {} },
    streamChat: async ({ messages }) => /Return ONLY/.test(messages[0].content) ? '["Observe the game objective"]' : 'Objective observed.',
    execute: async () => ({ results: [{ tool: 'game_observe', ok: true, result: { frames: [1, 2, 3] } }], artifacts: [],
      images: Array.from({ length: 3 }, () => `data:image/png;base64,frame${++captures}`) }),
    chatTools: async ({ messages }) => {
      rounds++;
      if (rounds > 1) {
        const imageParts = messages.flatMap((m) => Array.isArray(m.content) ? m.content.filter((p) => p.type === 'image_url') : []);
        assert.equal(imageParts.length, 3, 'old image payloads must be removed');
        assert.deepEqual(imageParts.map((p) => p.image_url.url), [captures - 2, captures - 1, captures].map((n) => `data:image/png;base64,frame${n}`));
      }
      if (rounds <= 2) return { text: '', calls: [{ id: `observe-${rounds}`, name: 'game_observe', args: { frames: 3 } }] };
      verified = true; return { text: 'Objective observed.', calls: [] };
    }
  });
  try {
    const { taskId } = runner.start('Look at this game screen and explain its objective');
    const deadline = Date.now() + 4000;
    while (runner.jobs.size && Date.now() < deadline) await new Promise((resolve) => setTimeout(resolve, 5));
    assert.equal(runner.jobs.size, 0);
    assert.equal(runner.get(taskId).status, 'done');
    assert.equal(verified, true);
    assert.equal(rounds, 3);
  } finally {
    db.close();
    assert.ok(dir.startsWith(path.join(os.tmpdir(), 'pip-game-')));
    fs.rmSync(dir, { recursive: true, force: true });
  }
});
