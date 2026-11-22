'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const { SkillRegistry, parseFrontmatter } = require('../src/main/skills');
const { Execution } = require('../src/main/execution');

test('REA knowledge is discoverable and loads only for relevant tasks', () => {
  const skills = new SkillRegistry();
  assert.ok(skills.list().find((skill) => skill.name === 'reverse-engineer-anything'));
  assert.match(skills.context('Reverse engineer an ASAR'), /SHA-256/);
  assert.match(skills.context('Decompile this DLL'), /inferences/);
  assert.equal(skills.context('Good morning'), '');
});

test('every REA resource can be reconstructed losslessly from bounded pages', () => {
  const skills = new SkillRegistry();
  const root = skills.read('reverse-engineer-anything');
  assert.equal(root.truncated, false);
  assert.equal(root.resources.length, 9);
  for (const resource of root.resources) {
    let offset = 0, actual = '';
    for (;;) {
      const page = skills.read(root.name, { resource, offset });
      assert.ok(Array.from(page.instructions).length <= 12000);
      actual += page.instructions;
      if (page.nextOffset === null) break;
      assert.ok(page.nextOffset > offset);
      offset = page.nextOffset;
    }
    const expected = parseFrontmatter(fs.readFileSync(path.resolve(__dirname, '../src/skills', root.name, resource), 'utf8')).body;
    assert.equal(actual, expected);
  }
  assert.throws(() => skills.read(root.name, { resource: '../../main/store.js' }), /Invalid/);
  assert.throws(() => skills.read(root.name, { resource: 'C:/secret.md' }), /Invalid/);
  assert.throws(() => skills.read(root.name, { offset: -1 }), /offset/);
  assert.throws(() => skills.read(root.name, { offset: 1.5 }), /offset/);
  assert.throws(() => skills.read(root.name, { offset: Number.MAX_SAFE_INTEGER }), /offset/);
});

test('shared executor forwards reference name and pagination to the skill reader', async () => {
  const execution = new Execution({ config: { raw: () => ({ computerAccess: { enabled: true } }) } });
  const call = { tool: 'skill', name: 'reverse-engineer-anything', resource: 'references/native-and-artifacts.md', offset: 12000 };
  const response = await execution.execute([call]);
  assert.equal(response.results[0].ok, true);
  assert.equal(response.results[0].result.offset, 12000);
  assert.equal(response.results[0].result.resource, call.resource);
  assert.ok(response.results[0].result.nextOffset > 12000);
});
