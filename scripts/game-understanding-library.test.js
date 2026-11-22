'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const { lookup, hints } = require('../src/main/game-knowledge');
const { observeGame } = require('../src/main/game-understanding');
const { SkillRegistry } = require('../src/main/skills');
const { Execution } = require('../src/main/execution');
const { openaiTools, openaiAgentTools, anthropicTools } = require('../src/main/tool-defs');
const catalog = require('../src/skills/pc-game-understanding/profiles.json');

test('50 distinct game profiles resolve by title and aliases without loading all profiles', () => {
  assert.equal(catalog.profiles.length, 50);
  assert.equal(new Set(catalog.profiles.map((p) => p.id)).size, 50);
  const list = lookup('list');
  assert.equal(list.total, 50);
  assert.equal(list.games[0].hud, undefined, 'catalog should contain names rather than all detailed profiles');
  for (const profile of catalog.profiles) {
    assert.match(profile.source, /^https:\/\//);
    for (const alias of [profile.id, profile.title, ...profile.aliases]) {
      const result = lookup(alias);
      assert.equal(result.status, 'matched', `${profile.id}: ${alias}`);
      assert.equal(result.profiles.length, 1, alias);
      assert.equal(result.profiles[0].id, profile.id, alias);
    }
  }
  assert.equal(lookup('Path of Exile 2').profiles[0].id, 'path-of-exile-2');
  assert.equal(lookup('Minecraft versus Roblox').status, 'ambiguous');
  assert.equal(lookup('unknown game xyz').status, 'unknown');
  assert.equal(lookup('rustc.exe').status, 'unknown');
  assert.equal(lookup('notminecraft').status, 'unknown');
  for (const query of ['', ' '.repeat(5), 'x'.repeat(257), 7, null]) assert.throws(() => lookup(query));
});

test('gameplay and development routes select the intended Roblox and Minecraft methods', () => {
  const registry = new SkillRegistry();
  for (const [request, expected] of [
    ['What should I do in Roblox?', 'roblox-game-understanding'],
    ['Explain this Minecraft screen', 'minecraft-game-understanding'],
    ['Help me play Apex Legends', 'pc-game-understanding'],
    ['Fix this Roblox Luau script', 'roblox-luau-development'],
    ['Debug this Minecraft JNI client', 'jni-jvm-debugging']
  ]) assert.ok(registry.context(request).includes(`[${expected} playbook`), request);
  assert.ok(!registry.context('Fix this Roblox Luau script').includes('[roblox-game-understanding playbook'));
  assert.ok(!registry.context('Debug this Minecraft JNI client').includes('[minecraft-game-understanding playbook'));
  assert.equal(registry.context('Explain Rust borrow checker'), '');
  assert.equal(registry.context('good morning'), '');
  assert.ok(registry.read('roblox-luau-development', { resource: 'references/engineering.md' }).instructions.length > 2000);
  assert.ok(registry.prompt().length < 2500);
});

test('observations attach bounded window-text candidates without claiming visual identification', async () => {
  const result = await observeGame({ frames: 1 }, {
    captureScreen: async () => 'data:image/png;base64,one',
    foreground: async () => ({ title: 'Minecraft 1.21', process: 'javaw' })
  });
  assert.equal(result.result.knowledgeHints.confirmedIdentity, false);
  assert.equal(result.result.knowledgeHints.profiles[0].id, 'minecraft');
  assert.equal(result.images.length, 1);
  assert.equal(hints({ title: 'Nothing identified' }).profiles.length, 0);
});

test('knowledge is read-only and accessible without capture permission in chat and agent schemas', async () => {
  let captureCalls = 0;
  const execution = new Execution({ config: { raw: () => ({ computerAccess: { enabled: false } }) },
    captureScreen: async () => { captureCalls++; throw new Error('Unexpected capture'); } });
  const out = await execution.execute([{ tool: 'game_knowledge', query: 'CS2' }]);
  assert.equal(out.results[0].ok, true);
  assert.equal(out.results[0].result.profiles[0].id, 'counter-strike-2');
  assert.equal(captureCalls, 0);
  assert.deepEqual(out.images, []);
  const invalid = await execution.execute([{ tool: 'game_knowledge', query: 7 }]);
  assert.equal(invalid.results[0].ok, false);
  for (const tools of [openaiTools(), openaiAgentTools()]) assert.ok(tools.some((t) => t.function.name === 'game_knowledge'));
  assert.ok(anthropicTools().some((t) => t.name === 'game_knowledge'));
});
