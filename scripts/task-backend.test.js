'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const http = require('node:http');
const { Database } = require('../src/main/db');
const { AgentRunner } = require('../src/main/agent-runner');
const { MemoryService } = require('../src/main/memory');
const { RoutineScheduler, parseSchedule, nextOccurrence, localParts } = require('../src/main/routines');
const { Integrations } = require('../src/main/integrations');
const temp = () => fs.mkdtempSync(path.join(os.tmpdir(), 'pip-backend-'));
const pause = (ms = 5) => new Promise((r) => setTimeout(r, ms));
async function settled(runner) { const deadline = Date.now() + 4000; while (runner.jobs.size && Date.now() < deadline) await pause(); assert.equal(runner.jobs.size, 0); }
const fakeAgents = () => ({ start: () => 'agent', update() {}, finish() {} });
const cfg = { raw: () => ({ api: { provider: 'local', local: { model: 'qwen2.5vl:7b' } }, computerAccess: { enabled: true } }) };

test('database upgrades old schemas, preserves messages and project/task checkpoints across reopen', async () => {
  const dir = temp(), db = await new Database(dir).open();
  const project = db.createProject('Pip'), thread = db.createThread('History', project.id);
  for (let i = 0; i < 6; i++) db.addMessage(thread.id, 'user', String(i));
  assert.deepEqual(db.listMessages(thread.id, 2).map((m) => m.content), ['4', '5']);
  const id = db.createTask('A saved task', thread.id, { step: 2, plan: ['a', 'b', 'c'] }); db.updateTask(id, 'running'); db.close();
  const restored = await new Database(dir).open(); restored.markStaleJobs();
  assert.equal(restored.getTask(id).status, 'stopped'); assert.equal(restored.getTask(id).details.phase, 'interrupted'); assert.equal(restored.getTask(id).details.step, 2);
  assert.equal(restored.getThread(thread.id).project_id, project.id); assert.equal(restored.listMessages(thread.id).length, 6);
  restored.deleteProject(project.id); assert.equal(restored.getThread(thread.id).project_id, null); restored.close();
});

test('memory retrieves relevant project facts, excludes other projects and summarizes inspectable history', async () => {
  const db = await new Database(temp()).open(), memory = new MemoryService({ db });
  const a = memory.createProject('Pip'), b = memory.createProject('Other');
  memory.add({ content: 'Use a natural voice and speak briefly.', kind: 'preference' });
  memory.add({ content: 'The Whisper transcription server runs on port 8123.', projectId: a.id, tags: ['speech'] });
  memory.add({ content: 'The transcription server is port 9999.', projectId: b.id });
  const hits = memory.search('transcription server', { projectId: a.id }); assert.equal(hits.length, 1); assert.match(hits[0].content, /8123/);
  assert.equal(memory.add({ content: hits[0].content, projectId: a.id }).id, hits[0].id);
  memory.update(hits[0].id, { content: 'Transcription uses Whisper locally.' });
  const thread = db.createThread('Audio', a.id); db.addMessage(thread.id, 'user', 'Fix transcription'); memory.rememberThread(thread.id);
  assert.match(memory.prompt('transcription', { threadId: thread.id }), /Current project: Pip/); assert.doesNotMatch(memory.prompt('transcription', { threadId: thread.id }), /9999/);
  assert.match(db.getThread(thread.id).summary, /Fix transcription/); db.close();
});

test('agent performs real tool actions, feeds receipts back, persists progress and actual output files', async () => {
  const dir = temp(), db = await new Database(dir).open(), target = path.join(dir, 'result.txt'); let call = 0; const receipts = [], events = [];
  const replies = ['["Write a result and verify it"]', 'Writing the file.\n```pip-pc\n[{"tool":"write","path":"result.txt","content":"verified output"}]\n```', 'Checking the file.\n```pip-pc\n[{"tool":"read","path":"result.txt"}]\n```', 'The file contains verified output.', 'Saved and verified result.txt.'];
  const runner = new AgentRunner({ config: cfg, db, agents: fakeAgents(), emit: (name) => events.push(name), streamChat: async ({ messages }) => { if (call > 1 && call < 4) receipts.push(messages.at(-1).content); return replies[call++]; }, execute: async (calls) => {
    const c = calls[0]; if (c.tool === 'write') { fs.writeFileSync(target, c.content); return { results: [{ tool: 'write', ok: true, verified: true }], artifacts: [{ path: target, name: 'result.txt' }] }; }
    return { results: [{ tool: 'read', ok: true, result: fs.readFileSync(target, 'utf8') }] };
  } });
  const { taskId } = runner.start('Create a file result.txt'); await settled(runner);
  const task = runner.get(taskId); assert.equal(task.status, 'done'); assert.equal(task.details.step, 1); assert.equal(task.details.completedToolCalls, 2); assert.equal(task.details.artifacts[0].path, target); assert.equal(fs.readFileSync(target, 'utf8'), 'verified output'); assert.ok(receipts.every((r) => /tool receipts/i.test(r))); assert.ok(events.includes('job:done')); db.close();
});

test('agent rejects hallucinated completion and failed tool receipts', async () => {
  for (const failTool of [false, true]) {
    const db = await new Database(temp()).open(); let call = 0;
    const replies = failTool ? ['["Create file"]', '```pip-pc\n[{"tool":"write"}]\n```', 'Done.'] : ['["Create file"]', 'Done, I saved it.'];
    const runner = new AgentRunner({ config: cfg, db, agents: fakeAgents(), streamChat: async () => replies[call++], execute: async () => ({ results: [{ ok: false, error: 'Permission denied' }] }) });
    const { taskId } = runner.start('Create file on the computer'); await settled(runner); assert.equal(runner.get(taskId).status, 'failed'); assert.notEqual(runner.get(taskId).details.phase, 'done'); db.close();
  }
});

test('pause and resume keep the completed step checkpoint and follow-up stays in the same thread', async () => {
  const db = await new Database(temp()).open(); let planning = 0, secondStarted = false, block = true;
  const runner = new AgentRunner({ config: cfg, db, agents: fakeAgents(), streamChat: async ({ messages, signal }) => {
    const sys = messages[0].content, user = messages.at(-1).content;
    if (/Return ONLY/.test(sys)) { planning++; return '["First idea","Second idea"]'; }
    if (/Current step: Second idea/.test(user) && block) { secondStarted = true; return new Promise((_resolve, reject) => signal.addEventListener('abort', () => reject(new Error('paused')), { once: true })); }
    return 'A concrete text result.';
  } });
  const { taskId, threadId } = runner.start('Brainstorm two names', { requiresTools: false });
  while (!secondStarted) await pause(); runner.pause(taskId); await settled(runner);
  assert.equal(runner.get(taskId).details.phase, 'paused'); assert.equal(runner.get(taskId).details.step, 1);
  block = false; runner.resume(taskId); await settled(runner); assert.equal(planning, 1); assert.equal(runner.get(taskId).status, 'done');
  runner.followup(taskId, 'Make them shorter'); await settled(runner); assert.equal(runner.get(taskId).thread_id, threadId); assert.ok(db.listMessages(threadId).some((m) => m.content === 'Make them shorter')); db.close();
});

test('routine parser, timezone boundaries, DST and missed occurrences run exactly once', async () => {
  const from = Date.parse('2026-10-26T12:00:00Z');
  const parsed = parseSchedule('every Friday at 5pm summarize my folder', { timezone: 'Europe/Budapest', now: from });
  assert.equal(parsed.prompt, 'summarize my folder'); assert.deepEqual(parsed.schedule.days, [5]);
  assert.equal(new Date(nextOccurrence(parsed.schedule, from)).toISOString(), '2026-10-30T16:00:00.000Z');
  const spring = nextOccurrence({ type: 'daily', hour: 9, minute: 0, timezone: 'Europe/Budapest' }, Date.parse('2026-03-28T20:00:00Z'));
  assert.equal(localParts(spring, 'Europe/Budapest').hour, 9); assert.equal(new Date(spring).toISOString(), '2026-03-29T07:00:00.000Z');
  const db = await new Database(temp()).open(), starts = []; let clock = from;
  const scheduler = new RoutineScheduler({ db, now: () => clock, runner: { start: (...args) => { starts.push(args); return { taskId: 'task' + starts.length }; }, get: () => null } });
  const routine = scheduler.create({ name: 'Check', prompt: 'Inspect a folder', schedule: 'every 30 minutes', timezone: 'UTC' });
  clock += 86400000; scheduler.start(); scheduler.tick(); assert.equal(starts.length, 1); assert.equal(scheduler.get(routine.id).next_run, clock + 1800000);
  scheduler.pause(routine.id); clock += 3600000; scheduler.tick(); assert.equal(starts.length, 1); scheduler.pause(routine.id, false); scheduler.runNow(routine.id); assert.equal(starts.length, 2); scheduler.stop(); db.close();
});

async function serve(handler) {
  const server = http.createServer(async (req, res) => { let body = ''; for await (const c of req) body += c; try { await handler(req, res, body ? JSON.parse(body) : null); } catch (error) { res.writeHead(500); res.end(JSON.stringify({ error: { message: error.message } })); } });
  await new Promise((r) => server.listen(0, '127.0.0.1', r)); return { server, url: `http://127.0.0.1:${server.address().port}/mcp` };
}
test('MCP legacy handshake/session, SSE tools, advertised schemas and credential redaction', async () => {
  const seen = [], { server, url } = await serve((req, res, body) => {
    seen.push({ headers: req.headers, body });
    const reply = (result) => { res.setHeader('content-type', 'application/json'); res.end(JSON.stringify({ jsonrpc: '2.0', id: body?.id, result })); };
    if (body.method === 'server/discover') { res.writeHead(400, { 'content-type': 'application/json' }); return res.end(JSON.stringify({ id: body.id, error: { code: -32601, message: 'Unknown method' } })); }
    if (body.method === 'initialize') { res.setHeader('mcp-session-id', 'saved-session'); return reply({ protocolVersion: '2025-11-25', capabilities: { tools: {} } }); }
    assert.equal(req.headers['mcp-session-id'], 'saved-session');
    if (body.method === 'notifications/initialized') { res.writeHead(202); return res.end(); }
    if (body.method === 'tools/list') { res.writeHead(200, { 'content-type': 'text/event-stream' }); return res.end('event: message\ndata: ' + JSON.stringify({ jsonrpc: '2.0', method: 'notifications/progress', params: {} }) + '\n\ndata: ' + JSON.stringify({ id: body.id, result: { tools: [{ name: 'notes', inputSchema: { type: 'object', properties: { query: { type: 'string' } }, required: ['query'] } }] } }) + '\n\n'); }
    return reply({ content: [{ type: 'text', text: 'Actual connected result: ' + body.params.arguments.query }] });
  });
  try {
    const manager = new Integrations({ userDataDir: temp() }); const item = manager.save({ name: 'Notes', url, token: 'example-secret' });
    assert.equal(item.hasToken, true); assert.equal(item.token, undefined);
    await manager.connect(item.id); const result = await manager.call(item.id, 'notes', { query: 'Pip' }); assert.match(result.content[0].text, /Pip/);
    await assert.rejects(manager.call(item.id, 'notes', {}), /required/); await assert.rejects(manager.call(item.id, 'unlisted', {}), /not advertised/);
    assert.ok(seen.every((r) => r.headers.authorization === 'Bearer example-secret')); assert.doesNotMatch(manager.prompt(), /example-secret/);
  } finally { await new Promise((r) => server.close(r)); }
});

test('MCP modern requests carry metadata and tool name; authorization errors never downgrade', async () => {
  let modernCalls = 0;
  const { server, url } = await serve((req, res, body) => {
    assert.equal(req.headers['mcp-protocol-version'], '2026-07-28'); assert.equal(body.params._meta['io.modelcontextprotocol/protocolVersion'], '2026-07-28');
    assert.equal(req.headers['mcp-method'], body.method); modernCalls++;
    if (req.headers.authorization === 'Bearer wrong') { res.writeHead(401, { 'content-type': 'application/json' }); return res.end(JSON.stringify({ error: { message: 'Unauthorized' } })); }
    const result = body.method === 'tools/list' ? { tools: [{ name: 'ping', inputSchema: { type: 'object' } }] } : body.method === 'tools/call' ? { content: [{ type: 'text', text: 'pong' }] } : { protocolVersions: ['2026-07-28'], capabilities: { tools: {} } };
    if (body.method === 'tools/call') assert.equal(req.headers['mcp-name'], 'ping');
    res.writeHead(200, { 'content-type': 'application/json' }); res.end(JSON.stringify({ id: body.id, result: { resultType: 'complete', ...result } }));
  });
  try { const manager = new Integrations({ userDataDir: temp() }); const a = manager.save({ name: 'Modern', url }); await manager.connect(a.id); assert.equal((await manager.call(a.id, 'ping')).content[0].text, 'pong'); const before = modernCalls; const b = manager.save({ name: 'Bad auth', url, token: 'wrong' }); await assert.rejects(manager.connect(b.id), /authorization/); assert.equal(modernCalls, before + 1); } finally { await new Promise((r) => server.close(r)); }
});
