'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const path = require('node:path');
const fs = require('node:fs');
const os = require('node:os');
const { Execution } = require('../src/main/execution');
const { AgentRunner } = require('../src/main/agent-runner');
const { AgentWorkspaces } = require('../src/main/workspaces');

test('Execution dispatches handoff tool call to runner', async () => {
  let spawnedWith = null;
  const mockRunner = {
    start: (task, opts) => {
      spawnedWith = { task, opts };
      return { taskId: 'task-456', blobColor: 'green', name: opts.name };
    }
  };
  const exec = new Execution({ runner: mockRunner });
  const { results } = await exec.execute([{ tool: 'handoff', task: 'Analyze findings', name: 'Analysis', role: 'green' }], { taskId: 'task-123', taskTitle: 'Research' });
  assert.equal(results.length, 1);
  assert.equal(results[0].ok, true);
  assert.equal(results[0].result.handedOff, true);
  assert.equal(results[0].result.nextTaskId, 'task-456');
  assert.equal(results[0].result.role, 'green');
  assert.equal(spawnedWith.task, 'Analyze findings');
  assert.equal(spawnedWith.opts.name, 'Analysis');
});

test('AgentWorkspaces creates output, tmp and AGENTS.md with secret redaction', () => {
  const tmpDir = fs.mkdtempSync(path.join(os.tmpdir(), 'pip-ws-test-'));
  try {
    const ws = new AgentWorkspaces({ userDataDir: tmpDir });
    const instance = ws.ensure('task-test-1', { name: 'Deep Research sk-1234567890123456', role: 'red' });
    assert.ok(fs.existsSync(instance.outputDir));
    assert.ok(fs.existsSync(instance.tmpDir));
    assert.ok(fs.existsSync(instance.notesFile));
    const content = fs.readFileSync(instance.notesFile, 'utf8');
    assert.ok(!content.includes('sk-1234567890123456'));
    assert.ok(content.includes('[REDACTED]'));

    ws.appendNote(instance, 'Found bearer Bearer secret-token-12345678');
    const updated = fs.readFileSync(instance.notesFile, 'utf8');
    assert.ok(!updated.includes('secret-token-12345678'));
    assert.ok(updated.includes('[REDACTED]'));
  } finally {
    fs.rmSync(tmpDir, { recursive: true, force: true });
  }
});

test('5 concurrent background tasks get 5 distinct colored assets/mascot avatars and support instant Pause/Unpause/Play/Stop/Remove', async () => {
  const { Database } = require('../src/main/db');
  const TaskCards = require('../src/renderer/home/task-cards');
  const tmpDir = fs.mkdtempSync(path.join(os.tmpdir(), 'pip-5mascot-test-'));
  const db = await new Database(tmpDir).open();
  let holdResolve;
  const hold = new Promise((r) => { holdResolve = r; });

  const fakeAgents = {
    start: () => 'a1',
    update: () => {},
    finish: () => {},
    fail: () => {},
    remove: () => {}
  };

  const runner = new AgentRunner({
    config: { raw: () => ({ api: { provider: 'local', local: { model: 'qwen2.5vl:7b' } } }) },
    db,
    agents: fakeAgents,
    streamChat: async ({ messages, signal }) => {
      if (signal?.aborted) { const e = new Error('aborted'); e.name = 'AbortError'; throw e; }
      if (/Return ONLY/.test(messages[0].content)) {
        await hold;
        if (signal?.aborted) { const e = new Error('aborted'); e.name = 'AbortError'; throw e; }
        return '["Step 1", "Step 2"]';
      }
      return 'Task complete.';
    }
  });

  try {
    // 1. Start 5 background tasks and verify all 5 have distinct colors
    const ids = [1, 2, 3, 4, 5].map((n) => runner.start(`Background Task ${n}`, { requiresTools: false }).taskId);
    const colors = ids.map((id) => runner.get(id).details.blobColor);
    assert.equal(new Set(colors).size, 5, 'All 5 concurrent tasks must have distinct colors');
    assert.deepEqual(colors, ['red', 'yellow', 'green', 'orange', 'purple']);

    // 2. Verify DOM rendering uses assets/mascot and renders 5 distinct colored mascot slots
    const makeNode = (tag) => ({
      tag, className: '', textContent: '', title: '', id: '', src: '', alt: '', dataset: {},
      style: { props: {}, setProperty(k, v) { this.props[k] = v; } },
      children: [],
      setAttribute(k, v) { this[k] = v; },
      append(...items) { this.children.push(...items); }
    });
    const doc = { createElement: (tag) => makeNode(tag), getElementById: () => null };
    const tasks = ids.map((id) => runner.get(id));
    const stage = TaskCards.blobStage(tasks, { doc });
    assert.equal(stage.children.length, 5, 'Stage expands to 5 slots for 5 tasks');
    const stageColors = stage.children.map((slot) => slot.children[0].children[0].dataset.color);
    assert.equal(new Set(stageColors).size, 5, 'All 5 stage mascots have distinct colors');
    const firstMascotImg = stage.children[0].children[0].children[0].children[0].children[0];
    assert.equal(firstMascotImg.tag, 'img');
    assert.match(firstMascotImg.src, /assets\/mascot\/(anim|expr)\//);

    // 2b. Verify single morphing SVG transport icon button changes into pause, stop, or run depending on circumstances
    assert.equal(TaskCards.transportState({ status: 'running', details: { phase: 'executing' } }, false), 'pause');
    assert.equal(TaskCards.transportState({ status: 'running', details: { phase: 'executing' } }, true), 'stop');
    assert.equal(TaskCards.transportState({ status: 'queued', details: { phase: 'queued' } }, false), 'stop');
    assert.equal(TaskCards.transportState({ status: 'stopped', details: { phase: 'paused' } }, false), 'run');
    assert.equal(TaskCards.transportState({ status: 'done', details: { phase: 'done' } }, false), 'run');
    const btn = TaskCards.createTransportButton({ id: ids[0], status: 'running', details: { phase: 'executing' } }, { g: {}, doc });
    assert.equal(btn.dataset.mode, 'pause');
    assert.match(btn.innerHTML, /^<svg viewBox="0 0 24 24"/);
    assert.equal(btn.textContent, '', 'Transport button is an icon-only SVG button with no text or emoji');
    btn.onmousemove({ shiftKey: true });
    assert.equal(btn.dataset.mode, 'stop');
    assert.match(btn.innerHTML, /<rect x="6" y="6" width="12" height="12"/);

    // 3. Verify instant Pause -> Unpause (Resume) -> Stop -> Play -> Remove transitions
    const t1 = ids[0];
    const pausedRes = runner.pause(t1);
    assert.equal(pausedRes.details.phase, 'paused');
    assert.equal(runner.get(t1).details.phase, 'paused');

    // Immediate Unpause/Resume without waiting for holdResolve must succeed (no "Wait for the task to finish pausing")
    const resumedRes = runner.resume(t1);
    assert.equal(resumedRes.id, t1);
    assert.ok(['queued', 'running'].includes(runner.get(t1).status));

    // Immediate Stop
    const stoppedRes = runner.stop(t1);
    assert.equal(stoppedRes.details.phase, 'stopped');
    assert.equal(runner.get(t1).details.phase, 'stopped');

    // Immediate Play from stopped state
    const playedRes = runner.resume(t1);
    assert.equal(playedRes.id, t1);
    assert.ok(['queued', 'running'].includes(runner.get(t1).status));

    // Release LLM hold and wait for tasks to finish
    holdResolve();
    for (let i = 0; i < 60 && runner.jobs.size > 0; i++) await new Promise((r) => setTimeout(r, 20));

    assert.equal(runner.get(t1).status, 'done');

    // Delete / Remove task
    const delRes = runner.delete(t1);
    assert.equal(delRes, true);
    assert.equal(runner.get(t1), null);
  } finally {
    holdResolve();
    db.close();
    fs.rmSync(tmpDir, { recursive: true, force: true });
  }
});

test('Extensive task prompts "Do you want me to use more of your AIs to finish this task?" and dispatches multi-AI swarm with moving screen agents', async () => {
  const { Database } = require('../src/main/db');
  const { configuredProviders } = require('../src/main/providers');
  const tmpDir = fs.mkdtempSync(path.join(os.tmpdir(), 'pip-multiai-test-'));
  const db = await new Database(tmpDir).open();

  const rawCfg = {
    api: {
      provider: 'openai',
      openai: { apiKey: 'sk-openai-test-key', model: 'gpt-5.4-mini' },
      anthropic: { apiKey: 'sk-ant-test-key', model: 'claude-sonnet-4-6' },
      gemini: { apiKey: 'AIza-gemini-test-key', model: 'gemini-3-flash-preview' },
      groq: { apiKey: 'gsk-groq-test-key', model: 'llama-3.3-70b-versatile' }
    }
  };

  const detected = configuredProviders(rawCfg);
  assert.equal(detected.length, 4, 'Detects all 4 AI providers with API keys configured');
  assert.deepEqual(detected.map((p) => p.id), ['openai', 'anthropic', 'gemini', 'groq']);

  const startedAgents = [];
  const agentStepEvents = [];
  const calledProviders = [];
  let seq = 0;
  const fakeAgents = {
    start: (name, meta) => {
      const id = 'ag' + (++seq);
      startedAgents.push({ id, name, ...meta });
      return id;
    },
    update: () => {},
    finish: () => {}
  };

  let approvalEvent = null;
  const runner = new AgentRunner({
    config: { raw: () => rawCfg },
    db,
    agents: fakeAgents,
    emit: (name, payload) => {
      if (name === 'job:approval') approvalEvent = payload;
      if (name === 'agent:step') agentStepEvents.push(payload);
    },
    streamChat: async ({ messages, provider }) => {
      calledProviders.push(provider || 'openai');
      if (/Return ONLY/.test(messages[0].content)) {
        return '["Research architecture", "Compare benchmarks", "Synthesize report"]';
      }
      return `Verified output from ${provider || 'openai'}`;
    }
  });

  try {
    const { taskId } = runner.start('Run an extensive deep benchmark and comparison of all modules', { requiresTools: false });

    // Wait until waiting_approval for multi_ai
    for (let i = 0; i < 40 && !approvalEvent; i++) await new Promise((r) => setTimeout(r, 15));
    assert.ok(approvalEvent, 'Should ask for multi-AI approval on extensive task');
    assert.equal(approvalEvent.kind, 'multi_ai');
    assert.equal(approvalEvent.label, 'Do you want me to use more of your AIs to finish this task?');
    assert.equal(approvalEvent.providers.length, 3);

    const waitingTask = runner.get(taskId);
    assert.equal(waitingTask.details.phase, 'waiting_approval');
    assert.equal(waitingTask.details.pendingApproval.label, 'Do you want me to use more of your AIs to finish this task?');

    // Approve using more AIs
    runner.respondApproval(taskId, true);

    // Wait for completion
    for (let i = 0; i < 60 && runner.jobs.size > 0; i++) await new Promise((r) => setTimeout(r, 20));

    const doneTask = runner.get(taskId);
    assert.equal(doneTask.status, 'done');
    assert.equal(doneTask.details.multiAiChoice, 'approved');
    assert.ok(calledProviders.includes('openai'), 'Used primary OpenAI provider');
    assert.ok(calledProviders.includes('anthropic'), 'Used Claude (Anthropic) provider');
    assert.ok(calledProviders.includes('gemini'), 'Used Google Gemini provider');
    assert.ok(calledProviders.includes('groq'), 'Used Groq provider');

    // Verify multiple colored companion agents were spawned with screen coordinates
    assert.ok(startedAgents.length >= 4, 'Spawned primary + 3 companion AI agents');
    const agentColors = startedAgents.map((a) => a.blobColor);
    assert.equal(new Set(agentColors).size, startedAgents.length, 'Every involved agent on screen has a distinct mascot color');
    assert.ok(agentStepEvents.length >= 4, 'Emitted live agent:step screen movement events for involved agents');
    assert.ok(agentStepEvents.every((e) => typeof e.x === 'number' && typeof e.y === 'number'), 'Every agent step includes screen coordinates');
    assert.ok(agentStepEvents.every((e) => e.usingComputer === false), 'Non-computer steps keep usingComputer: false so mascots stay in the side dropdown');
  } finally {
    db.close();
    fs.rmSync(tmpDir, { recursive: true, force: true });
  }
});

test('styleJobMascot populates valid mascot src, background tasks continue in the same thread, and only desktop tools emit usingComputer: true', async () => {
  const { Database } = require('../src/main/db');
  const M = require('../src/renderer/shared/mascot');
  const tmpDir = fs.mkdtempSync(path.join(os.tmpdir(), 'pip-notchrom-test-'));
  const db = await new Database(tmpDir).open();

  try {
    // 1. styleJobMascot sets valid mascot asset src, Nordic name, and color filter (no broken-image white box)
    const fakeImg = { src: '', dataset: {}, style: { props: {}, setProperty(k, v) { this.props[k] = v; } } };
    const info = M.styleJobMascot(fakeImg, 'purple', 'working');
    assert.equal(info.key, 'purple');
    assert.equal(info.name, 'Skadi');
    assert.equal(M.resolveJobColor('red').name, 'Fenrir');
    assert.equal(M.resolveJobColor('yellow').name, 'Baldr');
    assert.equal(M.resolveJobColor('green').name, 'Freya');
    assert.equal(M.resolveJobColor('orange').name, 'Heimdall');
    assert.match(fakeImg.src, /assets\/mascot\/(anim|expr)\//);
    assert.match(fakeImg.style.filter, /hue-rotate/);

    // 2. Starting a background task reuses the active chat thread instead of opening a new one
    const chatThread = db.createThread('My main chat');
    db.addMessage(chatThread.id, 'user', 'Run a background check on the project');
    const threadsBefore = db.listThreads().length;

    const runner = new AgentRunner({
      config: { raw: () => ({ api: { provider: 'local', local: { model: 'qwen2.5vl:7b' } } }) },
      db,
      agents: { start: () => 'a1', update: () => {}, finish: () => {}, fail: () => {} },
      streamChat: async ({ messages }) => (/Return ONLY/.test(messages[0].content) ? '["Summarize"]' : 'Done in same chat.')
    });

    const started = runner.start('Run a background check on the project', { threadId: chatThread.id, fromChat: true, requiresTools: false });
    assert.equal(started.threadId, chatThread.id, 'Continues in the requested chat thread');
    assert.equal(db.listThreads().length, threadsBefore, 'Does not open a new chat thread');

    for (let i = 0; i < 40 && runner.jobs.size > 0; i++) await new Promise((r) => setTimeout(r, 15));
    const msgs = db.listMessages(chatThread.id);
    assert.ok(msgs.some((m) => m.role === 'assistant' && m.content.includes('Done in same chat.')), 'Background task reply is posted into the same chat thread');

    // 3. Execution.onDesktop only triggers with usingComputer: true for desktop computer-control tools
    const desktopEvents = [];
    const exec = new Execution({
      userDataDir: tmpDir,
      onDesktop: (label, meta) => desktopEvents.push({ label, ...meta })
    });
    await exec.execute([{ tool: 'write', path: 'notes.txt', content: 'hello' }], { taskId: started.taskId });
    assert.equal(desktopEvents.length, 0, 'Non-desktop file tool does not move mascots onto the screen');
  } finally {
    db.close();
    fs.rmSync(tmpDir, { recursive: true, force: true });
  }
});

test('smart AI routing evaluates task difficulty (easy vs hard), supports Dynamic vs Single AI mode, and fails over across 8 configured AIs', async () => {
  const { Database } = require('../src/main/db');
  const { evaluateTaskComplexity, selectProviderForTask, clearProviderError } = require('../src/main/providers');
  const tmpDir = fs.mkdtempSync(path.join(os.tmpdir(), 'pip-smart-routing-test-'));
  const db = await new Database(tmpDir).open();

  const eightAiCfg = {
    api: {
      provider: 'anthropic',
      routingMode: 'dynamic',
      anthropic: { apiKey: 'sk-ant-test-key', model: 'claude-sonnet-5-5' },
      openai: { apiKey: 'sk-proj-test-key', model: 'gpt-4.1' },
      deepseek: { apiKey: 'sk-ds-test-key', model: 'deepseek-v4-pro' },
      gemini: { apiKey: 'AIza-test-key', model: 'gemini-3.5-flash' },
      xai: { apiKey: 'xai-test-key', model: 'grok-4.7' },
      groq: { apiKey: 'gsk-test-key', model: 'openai/gpt-oss-120b' },
      openrouter: { apiKey: 'sk-or-test-key', model: 'openrouter/free' },
      kimi: { apiKey: 'sk-kimi-test-key', model: 'kimi-k3.1-pro' }
    }
  };

  try {
    for (const id of Object.keys(eightAiCfg.api)) clearProviderError(id);

    // 1. Easy tasks (statistics.txt, Man Utd predictions.md) -> tier 'easy' -> routes to cheap/fast AI
    const statsEval = evaluateTaskComplexity('make a statistics.txt file with basic numbers');
    const manUtdEval = evaluateTaskComplexity('make a md file showing man utd predictions for this weekend');
    assert.equal(statsEval.tier, 'easy');
    assert.equal(manUtdEval.tier, 'easy');

    const statsRoute = selectProviderForTask(eightAiCfg, 'make a statistics.txt file with basic numbers');
    const manUtdRoute = selectProviderForTask(eightAiCfg, 'make a md file showing man utd predictions');
    assert.equal(statsRoute.dynamic, true);
    assert.equal(statsRoute.tier, 'easy');
    assert.ok(['openrouter', 'groq', 'gemini'].includes(statsRoute.id), `Expected cheap AI for statistics.txt, got ${statsRoute.id}`);
    assert.ok(['openrouter', 'groq', 'gemini'].includes(manUtdRoute.id), `Expected cheap AI for man utd predictions.md, got ${manUtdRoute.id}`);

    // 2. Hard tasks (video game, website) -> tier 'hard' -> routes to frontier expensive AI
    const gameEval = evaluateTaskComplexity('make a playable 2D platformer video game with physics and levels');
    const siteEval = evaluateTaskComplexity('build a full responsive e-commerce website with React and checkout');
    assert.equal(gameEval.tier, 'hard');
    assert.equal(siteEval.tier, 'hard');

    const gameRoute = selectProviderForTask(eightAiCfg, 'make a playable 2D platformer video game');
    const siteRoute = selectProviderForTask(eightAiCfg, 'build a full responsive e-commerce website');
    assert.equal(gameRoute.tier, 'hard');
    assert.ok(['anthropic', 'openai', 'xai', 'deepseek'].includes(gameRoute.id), `Expected frontier AI for video game, got ${gameRoute.id}`);
    assert.ok(['anthropic', 'openai', 'xai', 'deepseek'].includes(siteRoute.id), `Expected frontier AI for website, got ${siteRoute.id}`);

    // 3. Single AI mode uses the chosen provider for chat, while background tasks still use smart dynamic routing + failover
    const singleModeCfg = { ...eightAiCfg, api: { ...eightAiCfg.api, routingMode: 'single', provider: 'openai' } };
    const chatSingleRoute = selectProviderForTask(singleModeCfg, 'make a statistics.txt file');
    assert.equal(chatSingleRoute.dynamic, false);
    assert.equal(chatSingleRoute.id, 'openai', 'Single AI mode uses the user-selected provider in chat');

    // Background task still dynamically selects by complexity and fails over if a provider errors (e.g. Kimi out of credits)
    const triedProviders = [];
    const runner = new AgentRunner({
      config: { raw: () => singleModeCfg },
      db,
      agents: { start: () => 'a1', update: () => {}, finish: () => {}, fail: () => {} },
      streamChat: async ({ provider, messages }) => {
        triedProviders.push(provider);
        if (provider === 'kimi') throw new Error('Your Kimi account is out of credits.');
        if (/Return ONLY/.test(messages[0].content)) return '["Write Man Utd predictions markdown"]';
        return 'Man Utd 2 - 1 Arsenal prediction written.';
      }
    });

    const bgJob = runner.start('make a md file showing man utd predictions', { requiresTools: false });
    assert.equal(bgJob.difficultyTier, 'easy', 'Background task evaluates difficulty tier even when chat is in single-AI mode');
    assert.ok(['openrouter', 'groq', 'gemini'].includes(bgJob.providerId), `Background task dynamically picked cheap AI (${bgJob.providerId})`);

    // Also verify automatic failover when starting on a provider that throws out-of-credits (kimi)
    const failoverJob = runner.start('summarize notes', { providerId: 'kimi', requiresTools: false });
    for (let i = 0; i < 50 && runner.jobs.size > 0; i++) await new Promise((r) => setTimeout(r, 15));
    assert.equal(runner.get(failoverJob.taskId).status, 'done', 'Task succeeded by failing over from Kimi to a healthy configured AI');
    assert.ok(triedProviders.includes('kimi') && triedProviders.some((p) => p !== 'kimi'), 'Retried with healthy fallback provider after Kimi error');
    assert.equal(runner.list().some((t) => t.id === failoverJob.taskId), false, 'Done task is automatically deleted from active task list');
    assert.equal(db.listTasks().some((t) => t.id === failoverJob.taskId), false, 'Done task is automatically deleted from SQLite tasks table');
  } finally {
    db.close();
    fs.rmSync(tmpDir, { recursive: true, force: true });
  }
});

test('Completed background tasks are auto-deleted and active tasks can be controlled or stopped in the chat thread they ran in', async () => {
  const { Database } = require('../src/main/db');
  const tmpDir = fs.mkdtempSync(path.join(os.tmpdir(), 'pip-chat-job-ctl-'));
  const db = await new Database(tmpDir).open();
  let holdResolve;
  const hold = new Promise((r) => { holdResolve = r; });

  const runner = new AgentRunner({
    config: { raw: () => ({ api: { provider: 'local', local: { model: 'qwen2.5vl:7b' } } }) },
    db,
    agents: { start: () => 'a1', update: () => {}, finish: () => {}, fail: () => {} },
    streamChat: async ({ messages }) => {
      if (/Return ONLY/.test(messages[0].content)) {
        await hold;
        return '["Step 1"]';
      }
      return 'Completed result.';
    }
  });

  try {
    const thread = db.createThread('Chat with background task');
    const started = runner.start('Write a report', { threadId: thread.id, fromChat: true, requiresTools: false });
    assert.equal(started.threadId, thread.id, 'Background task runs in the chat thread it was started in');
    assert.equal(runner.list().length, 1);

    // Steering/following up while the task is actively running in the chat interrupts & updates it without throwing
    const steered = runner.followup(started.taskId, 'Actually make it a bulleted summary', { fromChat: true });
    assert.equal(steered.id, started.taskId);
    assert.equal(steered.thread_id, thread.id);

    // Stopping the task from the chat stops it immediately
    runner.stop(started.taskId);
    assert.equal(runner.get(started.taskId).status, 'stopped');

    // Resuming and letting it finish auto-deletes it from the task list & database
    holdResolve();
    runner.resume(started.taskId);
    for (let i = 0; i < 60 && runner.jobs.size > 0; i++) await new Promise((r) => setTimeout(r, 15));

    assert.equal(runner.get(started.taskId).status, 'done');
    assert.equal(runner.list().length, 0, 'Completed background task is deleted from runner.list()');
    assert.equal(db.listTasks().length, 0, 'Completed background task is deleted from db.listTasks()');
  } finally {
    holdResolve();
    db.close();
    fs.rmSync(tmpDir, { recursive: true, force: true });
  }
});

test('AI usage tracking records requests and tokens across providers and persists to disk', async () => {
  const { initUsageStore, recordProviderUsage, getProviderUsage, resetProviderUsage } = require('../src/main/providers');
  const tmpDir = fs.mkdtempSync(path.join(os.tmpdir(), 'pip-usage-'));
  try {
    initUsageStore(tmpDir);
    await resetProviderUsage();

    recordProviderUsage('openai', { model: 'gpt-4.1-mini', inputTokens: 250, outputTokens: 150 });
    recordProviderUsage('groq', { model: 'llama-3.3-70b-versatile', inputChars: 800, outputChars: 400 });
    recordProviderUsage('anthropic', { model: 'claude-sonnet-4-6', inputTokens: 500, outputTokens: 300 });

    const snap = getProviderUsage();
    assert.equal(snap.totals.requests, 3);
    assert.equal(snap.providers.openai.requests, 1);
    assert.equal(snap.providers.openai.totalTokens, 400);
    assert.equal(snap.providers.groq.requests, 1);
    assert.ok(snap.providers.groq.totalTokens >= 200);
    assert.equal(snap.providers.anthropic.totalTokens, 800);

    const afterReset = resetProviderUsage();
    assert.equal(afterReset.totals.requests, 0);
    assert.equal(afterReset.totals.totalTokens, 0);
  } finally {
    fs.rmSync(tmpDir, { recursive: true, force: true });
  }
});

test('Execution saves unspecified standalone files to Downloads and project files to Documents', async () => {
  const { Execution } = require('../src/main/execution');
  const { Database } = require('../src/main/db');
  const tmpDir = fs.mkdtempSync(path.join(os.tmpdir(), 'pip-paths-'));
  const downloadsDir = path.join(tmpDir, 'Downloads');
  const documentsDir = path.join(tmpDir, 'Documents');
  const db = await new Database(tmpDir).open();
  const exec = new Execution({
    userDataDir: tmpDir,
    downloadsDir,
    documentsDir,
    memory: { db },
    attachments: { registerOutput: async (f) => ({ id: 'art-1', name: path.basename(f), path: f }) },
    config: { raw: () => ({ computerAccess: { enabled: true, allowDangerous: false } }) }
  });

  try {
    // 1. Standalone file without specified folder -> Downloads
    const standaloneOut = await exec.execute([{ tool: 'write', path: 'man-utd-predictions.md', content: '# Predictions\n2-1 win' }], { taskTitle: 'Make a predictions markdown file' });
    const standaloneRes = standaloneOut.results[0];
    assert.equal(standaloneRes.ok, true);
    assert.ok(standaloneRes.result.path.startsWith(downloadsDir), `Expected standalone file in Downloads, got ${standaloneRes.result.path}`);
    assert.equal(fs.existsSync(path.join(downloadsDir, 'man-utd-predictions.md')), true);

    // 2. Project file (website / game / code or explicit project) -> Documents/<Project>
    const webOut = await exec.execute([{ tool: 'write', path: 'index.html', content: '<!doctype html><h1>Hello</h1>' }], { taskTitle: 'Build a portfolio website' });
    const webRes = webOut.results[0];
    assert.equal(webRes.ok, true);
    assert.ok(webRes.result.path.startsWith(documentsDir), `Expected project file in Documents, got ${webRes.result.path}`);
    assert.equal(fs.existsSync(webRes.result.path), true);

    // 3. Explicit project via DB projectId -> Documents/<ProjectName>
    const proj = db.createProject('Space Shooter Game');
    const gameOut = await exec.execute([{ tool: 'write', path: 'README.md', content: '# Space Shooter' }], { projectId: proj.id, taskTitle: 'Write readme' });
    const gameRes = gameOut.results[0];
    assert.equal(gameRes.ok, true);
    assert.ok(gameRes.result.path.startsWith(path.join(documentsDir, 'Space Shooter Game')), `Expected project file in Documents/Space Shooter Game, got ${gameRes.result.path}`);
  } finally {
    db.close();
    fs.rmSync(tmpDir, { recursive: true, force: true });
  }
});
