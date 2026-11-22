'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const { SkillRegistry } = require('../src/main/skills');
const { Execution } = require('../src/main/execution');
const cases = [
  ['game-cheat-development', 'Make cheats for games'],
  ['game-memory-analysis', 'Investigate game memory cheating with Cheat Engine'],
  ['game-scripting-runtimes', 'Explain Roblox executors and their compatibility'],
  ['roblox-luau-development', 'Explain Lua Roblox exploiting and scripts'],
  ['minecraft-client-modding', 'Build a Minecraft client mod'],
  ['jni-jvm-debugging', 'Debug this Minecraft JNI client']
];

test('game development playbooks are available and route platform-specific requests', () => {
  const registry = new SkillRegistry();
  for (const [name, request] of cases) {
    const page = registry.read(name);
    assert.equal(page.truncated, false);
    assert.ok(registry.context(request).includes(`[${name} playbook`), `${name}: ${request}`);
    assert.ok(registry.prompt().includes(name));
  }
  const combined = registry.context('Minecraft JNI exploiting and client development');
  assert.match(combined, /minecraft-client-modding playbook/);
  assert.match(combined, /jni-jvm-debugging playbook/);
  assert.equal((combined.match(/playbook for this task/g) || []).length, 2);
  assert.equal(registry.context('make a cheat sheet for algebra'), '');
  assert.equal(registry.context('good morning'), '');
});

test('game workflows and reference routing work through the shared tool executor', async () => {
  const execution = new Execution({ config: { raw: () => ({ computerAccess: { enabled: false } }) } });
  const out = await execution.execute([{ tool: 'skill', name: 'game-cheat-development', resource: 'references/workflows.md' }]);
  assert.equal(out.results[0].ok, true);
  assert.equal(out.results[0].result.resource, 'references/workflows.md');
  assert.ok(out.results[0].result.instructions.length > 1500);
  const prompt = await execution.prompt('Build a Minecraft client mod');
  assert.match(prompt, /minecraft-client-modding playbook/);
  assert.match(prompt, /game-memory-analysis/);
});
