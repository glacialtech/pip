'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const os = require('node:os');
const { SkillRegistry, parseFrontmatter } = require('../src/main/skills');
const pack = require('../src/skills/expansion-50.json');
const routes = require('../src/skills/routes.json');
const baseline = new Set(['browser-research', 'deliverables', 'desktop-step', 'design-system-patterns', 'frontend-design', 'game-understanding', 'interaction-design', 'reverse-engineer-anything', 'ui-ux-pro-max', 'web-design-guidelines']);

test('exactly 50 distinct new playbooks complement the ten existing skills', () => {
  const registry = new SkillRegistry();
  const available = registry.list();
  assert.equal(pack.length, 50);
  assert.equal(new Set(pack.map((s) => s.name)).size, 50);
  assert.ok(available.length >= baseline.size + pack.length);
  for (const name of baseline) assert.ok(available.some((s) => s.name === name));
  const bodies = new Set(), descriptions = new Set();
  for (const { name } of pack) {
    assert.equal(baseline.has(name), false, `existing skill reused: ${name}`);
    const raw = fs.readFileSync(path.resolve(__dirname, '../src/skills', name, 'SKILL.md'), 'utf8');
    const { meta, body } = parseFrontmatter(raw);
    assert.equal(meta.name, name);
    assert.match(name, /^[a-z0-9]+(?:-[a-z0-9]+)*$/);
    assert.ok(meta.description.length > 25 && meta.description.length < 220);
    assert.ok(body.length > 400 && body.length < 4000, name);
    assert.equal(registry.read(name).instructions, body);
    assert.equal(registry.read(name).truncated, false);
    bodies.add(body); descriptions.add(meta.description);
  }
  assert.equal(bodies.size, 50); assert.equal(descriptions.size, 50);
});

test('every new skill responds to a realistic task and stays out of unrelated chat', () => {
  const registry = new SkillRegistry();
  for (const { name, example } of pack) {
    const context = registry.context(example);
    assert.ok(context.includes(`[${name} playbook for this task]`), `${name}: ${example}`);
    assert.ok((context.match(/playbook for this task/g) || []).length <= 2);
  }
  for (const text of ['good morning', 'hello there', 'what is 1+1?', 'my favorite color is blue', '$code-reviewer']) assert.equal(registry.context(text), '', text);
  assert.equal(new Set(routes.map((route) => route.name)).size, routes.length);
  for (const route of routes) assert.ok(registry.list().some((s) => s.name === route.name));
});

test('explicit skill selection takes priority without duplicate context or a giant catalog', () => {
  const registry = new SkillRegistry();
  const context = registry.context('Use $git-workflows to review this API request and debug this code');
  assert.ok(context.startsWith('\n[git-workflows playbook'));
  assert.equal((context.match(/playbook for this task/g) || []).length, 2);
  assert.equal((registry.context('$regex-workbench regex').match(/regex-workbench playbook/g) || []).length, 1);
  assert.match(registry.context('$browser-research'), /browser-research playbook/);
  const catalog = registry.prompt();
  for (const { name } of pack) assert.ok(catalog.includes(name));
  assert.ok(catalog.length < 2500, `${catalog.length} catalog characters`);
  const large = registry.context('Debug this code, write an email, organize my files, fix this formula and plan my week');
  assert.ok((large.match(/playbook for this task/g) || []).length <= 2);
  assert.ok(large.length < 8000);
});

test('metadata lookups avoid rereading shipped skill bodies while user overrides remain live', () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'pip-skill-pack-'));
  const registry = new SkillRegistry({ userDataDir: dir });
  const originalRead = fs.readFileSync;
  let reads = 0;
  fs.readFileSync = (...args) => { if (String(args[0]).endsWith('SKILL.md')) reads++; return originalRead(...args); };
  try {
    const bundledCount = registry.list().length; assert.ok(reads >= 60);
    reads = 0;
    const result = registry.list(); result[0].name = 'modified-client-copy';
    assert.equal(registry.list().length, bundledCount);
    assert.ok(registry.list().every((s) => s.name !== 'modified-client-copy'));
    registry.prompt();
    assert.equal(reads, 0, 'catalog discovery should not reread all bundled bodies');
    assert.match(registry.context('Debug this function'), /code-debugging playbook/);
    assert.equal(reads, 1, 'only the selected body should load');
    const root = path.join(dir, 'skills', 'note-organization'); fs.mkdirSync(root, { recursive: true });
    const file = path.join(root, 'SKILL.md');
    const write = (description) => fs.writeFileSync(file, `---\nname: note-organization\ndescription: ${description}\n---\nUser-provided note workflow.\n`);
    write('First user override');
    assert.equal(registry.list().find((s) => s.name === 'note-organization').source, 'user');
    assert.match(registry.read('note-organization').instructions, /User-provided/);
    write('Changed without restarting');
    assert.equal(registry.list().find((s) => s.name === 'note-organization').description, 'Changed without restarting');
    fs.unlinkSync(file);
    assert.equal(registry.list().find((s) => s.name === 'note-organization').source, 'bundled');
  } finally {
    fs.readFileSync = originalRead;
    assert.ok(dir.startsWith(path.join(os.tmpdir(), 'pip-skill-pack-')));
    fs.rmSync(dir, { recursive: true, force: true });
  }
});
