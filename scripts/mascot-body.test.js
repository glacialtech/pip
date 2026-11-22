'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const vm = require('node:vm');
const { EventEmitter } = require('node:events');
const M = require('../src/renderer/shared/mascot');
const { BodyController } = require('../src/main/body');
const { ConfigStore } = require('../src/main/store');

test('every named body expression and animation resolves to a real asset', () => {
  for (const expression of M.EXPRESSIONS) assert.ok(fs.existsSync(path.join(__dirname, '..', 'assets', 'mascot', 'expr', expression + '.svg')));
  for (const animation of M.ANIMATIONS) assert.ok(fs.existsSync(path.join(__dirname, '..', 'assets', 'mascot', 'anim', animation + '.gif')));
  assert.match(M.forBody({ expression: '../outside' }).src, /neutral\.svg$/);
});

test('body actions reject unknown assets and clamp finite durations', () => {
  assert.equal(M.validateAction({ expression: '../../secret' }), null);
  assert.equal(M.validateAction({ animation: 'not-an-animation' }), null);
  assert.equal(M.validateAction({ expression: 'curious', duration: -999 }).duration, 600);
  assert.equal(M.validateAction({ animation: 'thinking', duration: 999999 }).duration, 10000);
  assert.equal(M.validateAction({ expression: 'proud', duration: 'Infinity' }).duration, 8000);
  const parsed = M.parseBody('```pip-body\n{"expression":"proud"}\n```Done.');
  assert.equal(parsed.actions[0].expression, 'proud');
  assert.equal(parsed.clean, 'Done.');
});

test('internal directives never leak through any streaming chunk boundary', () => {
  const raw = 'Hello.\n```pip-body\n{"expression":"curious","duration":3000}\n```\n```pip-pc\n[{"tool":"screen"}]\n```\nA useful answer.';
  for (let width = 1; width <= raw.length; width++) {
    let input = '', output = '';
    for (let i = 0; i < raw.length; i += width) {
      input += raw.slice(i, i + width);
      const visible = M.visibleText(input);
      assert.ok(visible.startsWith(output), 'stream must only append');
      output = visible;
      assert.doesNotMatch(output, /pip-|expression|duration|tool|curious/);
    }
    assert.equal(M.visibleText(input, true), 'Hello.\n\n\nA useful answer.');
  }
  assert.equal(M.visibleText('A ```pip-body\n{"expression":', true), 'A ');
  assert.equal(M.visibleText('```js\nconst x = 1;\n```', true), '```js\nconst x = 1;\n```');
  assert.equal(M.visibleText('```json\n{"expression":"happy"}\n```', true), '```json\n{"expression":"happy"}\n```');
  assert.equal(M.visibleText('```python\nx = 1', true), '```python\nx = 1');
});

test('runtime body instructions name actual provider, model, and current expression', () => {
  const prompt = M.promptBlock({ api: { provider: 'local', local: { model: 'qwen2.5vl:7b' } }, systemPrompt: 'custom old prompt' }, { state: 'thinking', expression: 'curious' });
  assert.match(prompt, /qwen2\.5vl:7b through local Ollama/);
  assert.match(prompt, /mascot IS your body/);
  assert.match(prompt, /expression curious/);
  for (const expression of M.EXPRESSIONS) assert.ok(prompt.includes(expression));
});

test('model intent expires and cancellation or active tasks restore lifecycle assets', async () => {
  const events = [];
  const body = new BodyController((value) => events.push(value));
  body.lifecycle('thinking');
  assert.equal(body.get().animation, 'thinking');
  body.act({ expression: 'excited', duration: 600 });
  body.lifecycle('speaking');
  assert.equal(body.get().expression, 'excited');
  // The model's face is held for the whole spoken reply, even past its duration…
  await new Promise((resolve) => setTimeout(resolve, 650));
  assert.equal(body.get().source, 'model');
  assert.equal(body.get().expression, 'excited');
  // …and reverts shortly after speech ends.
  body.lifecycle('idle');
  assert.equal(body.get().expression, 'excited');
  assert.ok(body.get().expiresAt <= Date.now() + 2500);
  body.act({ animation: 'alert', duration: 10000 });
  body.lifecycle('idle', true);
  assert.equal(body.get().expression, 'neutral');
  assert.equal(body.get().expiresAt, null);
  body.act({ expression: 'happy' });
  body.lifecycle('working');
  assert.equal(body.get().animation, 'thinking-extra');
  body.notice('error', 10);
  assert.equal(body.get().state, 'error');
  await new Promise((resolve) => setTimeout(resolve, 25));
  assert.equal(body.get().state, 'idle');
  body.dispose();
  assert.ok(events.length >= 8);
});

function withConfig(value, check) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'pip-config-test-'));
  try {
    fs.writeFileSync(path.join(dir, 'config.json'), JSON.stringify(value));
    check(new ConfigStore(dir));
  } finally { fs.rmSync(dir, { recursive: true, force: true }); }
}

test('legacy local browser speech migrates once to Whisper and Kokoro', () => {
  withConfig({ stt: { mode: 'webspeech' }, tts: { mode: 'webspeech', baseUrl: 'http://127.0.0.1:8124', model: 'tts-1', voice: 'alloy' }, api: { local: { model: 'user-chosen', visionModel: 'user-vision' } } }, (store) => {
    assert.equal(store.raw().stt.mode, 'api');
    assert.equal(store.raw().tts.model, 'kokoro');
    assert.equal(store.raw().tts.voice, 'af_heart');
    assert.equal(store.raw().tts.format, 'wav');
    assert.equal(store.raw().api.local.model, 'user-chosen');
    store.set({ tts: { mode: 'webspeech' } });
    assert.equal(new ConfigStore(path.dirname(store.file)).raw().tts.mode, 'webspeech');
  });
});

test('migration preserves disabled transcription and custom remote speech settings', () => {
  withConfig({ stt: { mode: 'off' }, tts: { mode: 'api', baseUrl: 'https://voice.example.test', apiKey: 'test-key', model: 'custom', voice: 'custom' } }, (store) => {
    assert.equal(store.raw().stt.mode, 'off');
    assert.equal(store.raw().tts.baseUrl, 'https://voice.example.test');
    assert.equal(store.raw().tts.apiKey, 'test-key');
    assert.equal(store.raw().tts.voice, 'custom');
    assert.equal(store.get().tts.apiKey, undefined);
  });
});

function ipcFixture(streamChat, options = {}) {
  const handlers = new Map(), delivered = [], overlays = [], messages = [], prompts = [];
  let liveState = { state: 'idle' };
  const sender = { id: 1, isDestroyed: () => false, send: (channel, data) => delivered.push({ channel, data }) };
  const cfg = { systemPrompt: 'An existing custom persona.', assistantName: 'Pip', api: { provider: 'local', local: { model: 'qwen2.5vl:7b' } }, computerAccess: { enabled: !!options.computerAccess } };
  const agents = new EventEmitter();
  let agentList = [];
  Object.assign(agents, { start: () => 'agent-1', update: () => {}, finish: () => {}, list: () => agentList });
  const fakeRequire = (name) => {
    if (name === 'electron') return { ipcMain: { handle: (channel, fn) => handlers.set(channel, fn) }, BrowserWindow: { getAllWindows: () => [{ isDestroyed: () => false, webContents: { send: (channel, data) => delivered.push({ channel, data }) } }] } };
    if (name === './llm') return { streamChat: (options) => { prompts.push(options.messages[0].content); return streamChat(options); }, transcribe: async () => '', speak: async () => ({}) };
    if (name === './tools') return { PC_TOOLS_PROMPT: '', DESKTOP_TOOLS: [], parsePc: require('../src/main/tools').parsePc };
    if (name === './sysinfo') return { promptBlock: () => '' };
    if (name === './body') return { BodyController };
    if (name === '../renderer/shared/mascot') return M;
    if (name === './providers') return require('../src/main/providers');
    if (name === './voice-input') return require('../src/main/voice-input');
    if (name === './audio-catalog') return require('../src/main/audio-catalog');
    if (name === './vision') return require('../src/main/vision');
    if (name === './game-understanding') return require('../src/main/game-understanding');
    if (name === './llm-tools') return { ...require('../src/main/llm-tools'), ...(options.chatTools ? { chatTools: options.chatTools } : {}) };
    if (name === './tool-defs') return require('../src/main/tool-defs');
    throw new Error('Unexpected fixture import ' + name);
  };
  const box = { module: { exports: {} }, require: fakeRequire, AbortController, Buffer, console, setTimeout, clearTimeout };
  vm.runInNewContext(fs.readFileSync(path.join(__dirname, '..', 'src', 'main', 'ipc.js'), 'utf8'), box);
  box.module.exports.register({
    config: { raw: () => cfg, get: () => cfg },
    execute: options.execute, eyes: options.eyes,
    db: { getThread: () => ({ id: 'thread-1' }), addMessage: (_id, role, content) => messages.push({ role, content }), listMessages: () => messages, listMemories: () => [] },
    agents,
    runner: { start: () => {}, stop: () => {} },
    setState: (state) => { liveState = { state }; return liveState; }, getState: () => liveState,
    sendTo: (window, channel, data) => overlays.push({ window, channel, data }), focusHome: () => {}, openSettings: () => {}, setNotchInteractive: () => {}
  });
  return { invoke: (name, data) => handlers.get(name)({ sender }, data), delivered, overlays, messages, prompts, updateAgents: (list) => { agentList = list; agents.emit('changed', list); } };
}

test('native chat attaches all game frames after every tool receipt', async () => {
  const images = ['data:image/png;base64,first', 'data:image/png;base64,second', 'data:image/png;base64,third'];
  let rounds = 0;
  const fixture = ipcFixture(async () => { throw new Error('Unexpected fenced fallback'); }, {
    computerAccess: true,
    execute: async ([call]) => ({ results: [{ ok: true, tool: call.tool, result: { frames: 3 } }], artifacts: [], images: call.tool === 'game_observe' ? images : [] }),
    eyes: { route: () => ({ kind: 'direct', model: 'vision-test' }) },
    chatTools: async ({ messages, model, onDelta }) => {
      if (++rounds === 1) return { text: '', calls: [{ id: 'g1', name: 'game_observe', args: { frames: 3 } }, { id: 'w1', name: 'windows', args: {} }] };
      assert.equal(model, 'vision-test');
      const shotMessage = messages.find((m) => Array.isArray(m.content) && m.content.some((p) => p.type === 'image_url'));
      assert.deepEqual(Array.from(shotMessage.content.filter((p) => p.type === 'image_url'), (p) => p.image_url.url), images);
      const imageIndex = messages.indexOf(shotMessage);
      assert.ok(messages.findIndex((m) => m.role === 'tool' && m.tool_call_id === 'g1') < imageIndex);
      assert.ok(messages.findIndex((m) => m.role === 'tool' && m.tool_call_id === 'w1') < imageIndex);
      onDelta('Your health dropped between the frames.');
      return { text: 'Your health dropped between the frames.', calls: [] };
    }
  });
  const reply = await fixture.invoke('chat:send', { threadId: 'thread-1', text: 'Look at this game on my screen' });
  assert.equal(rounds, 2);
  assert.match(reply.text, /health dropped/);
});

test('fenced chat preserves game frames when native tool calling is unsupported', async () => {
  const images = ['data:image/png;base64,first', 'data:image/png;base64,second'];
  let turns = 0;
  const fixture = ipcFixture(async ({ messages, onDelta, model }) => {
    if (++turns === 1) {
      const text = '```pip-pc\n[{"tool":"game_observe","frames":2}]\n```';
      onDelta(text); return text;
    }
    assert.equal(model, 'vision-test');
    const parts = messages.at(-1).content;
    assert.deepEqual(Array.from(parts.filter((p) => p.type === 'image_url'), (p) => p.image_url.url), images);
    return 'The objective changed between frames.';
  }, {
    computerAccess: true,
    chatTools: async () => { const error = new Error('No native tools'); error.code = 'NO_TOOLS'; throw error; },
    execute: async () => ({ results: [{ ok: true, result: { frames: 2 } }], artifacts: [], images }),
    eyes: { route: () => ({ kind: 'direct', cfg: { api: { provider: 'local' } }, model: 'vision-test' }) }
  });
  const reply = await fixture.invoke('chat:send', { threadId: 'thread-1', text: 'Understand this game on my screen' });
  assert.equal(turns, 2);
  assert.match(reply.text, /objective changed/);
});

test('real chat IPC injects embodiment and keeps model actions out of persisted text and bubbles', async () => {
  const raw = '```pip-body\n{"expression":"excited","duration":2000}\n```That worked!';
  const fixture = ipcFixture(async ({ onDelta }) => { for (const char of raw) onDelta(char); return raw; });
  const reply = await fixture.invoke('chat:send', { threadId: 'thread-1', text: 'How are you?' });
  assert.equal(reply.text, 'That worked!');
  assert.match(fixture.prompts[0], /An existing custom persona\.[\s\S]*mascot IS your body/);
  assert.equal(fixture.messages.at(-1).content, 'That worked!');
  const stream = fixture.delivered.filter((item) => item.channel === 'chat:delta').map((item) => item.data.delta).join('');
  const bubble = fixture.overlays.filter((item) => item.channel === 'bubble:delta').map((item) => item.data.delta).join('');
  assert.equal(stream, 'That worked!');
  assert.equal(bubble, 'That worked!');
  assert.equal(fixture.invoke('body:get').expression, 'excited');
  assert.equal(fixture.invoke('body:get').source, 'model');
  fixture.invoke('state:set', { state: 'listening' });
  assert.equal(fixture.invoke('body:get').animation, 'wide-eyes');
  fixture.invoke('state:set', { state: 'idle' });
});

test('cancelling real chat IPC clears its active animation and bubble', async () => {
  const fixture = ipcFixture(({ signal }) => new Promise((_resolve, reject) => signal.addEventListener('abort', () => reject(new Error('aborted')), { once: true })));
  const pending = fixture.invoke('chat:send', { threadId: 'thread-1', text: 'Think about this.' });
  assert.equal(fixture.invoke('body:get').state, 'thinking');
  fixture.invoke('chat:cancel');
  await assert.rejects(pending, /Stopped/);
  assert.equal(fixture.invoke('body:get').state, 'idle');
  assert.equal(fixture.invoke('body:get').animation, null);
  assert.ok(fixture.overlays.some((item) => item.channel === 'bubble:cancel'));
});

test('chat errors show attention and subsequent listening interrupts that transient state', async () => {
  const fixture = ipcFixture(async () => { throw new Error('Model unavailable'); });
  await assert.rejects(fixture.invoke('chat:send', { threadId: 'thread-1', text: 'Hello.' }), /Model unavailable/);
  assert.equal(fixture.invoke('body:get').state, 'error');
  fixture.invoke('state:set', { state: 'listening' });
  assert.equal(fixture.invoke('body:get').state, 'listening');
  assert.equal(fixture.invoke('body:get').animation, 'wide-eyes');
  fixture.invoke('state:set', { state: 'idle' });
});

test('background work animates the body while foreground listening and speech take priority', () => {
  const fixture = ipcFixture(async () => '');
  fixture.updateAgents([{ id: 'job-1', state: 'working' }]);
  assert.equal(fixture.invoke('body:get').animation, 'thinking-extra');
  fixture.invoke('state:set', { state: 'listening' });
  fixture.updateAgents([{ id: 'job-1', state: 'working', say: 'step two' }]);
  assert.equal(fixture.invoke('body:get').animation, 'wide-eyes');
  fixture.invoke('state:set', { state: 'speaking' });
  fixture.updateAgents([{ id: 'job-1', state: 'working' }]);
  assert.equal(fixture.invoke('body:get').state, 'speaking');
  fixture.invoke('state:set', { state: 'idle' });
  assert.equal(fixture.invoke('body:get').state, 'working');
  fixture.updateAgents([{ id: 'job-1', state: 'done' }]);
  assert.equal(fixture.invoke('body:get').state, 'success');
  fixture.invoke('state:set', { state: 'idle' });
});
