'use strict';
const fs = require('node:fs');
const path = require('node:path');

function parseFrontmatter(raw) {
  const text = String(raw || '');
  const m = text.match(/^---\r?\n([\s\S]*?)\r?\n---\r?\n?([\s\S]*)$/);
  if (!m) return { meta: {}, body: text.trim() };
  const meta = {};
  for (const line of m[1].split(/\r?\n/)) {
    const kv = line.match(/^([a-zA-Z0-9_-]+)\s*:\s*(.+)$/);
    if (kv) meta[kv[1].trim()] = kv[2].trim().replace(/^['"]|['"]$/g, '');
  }
  return { meta, body: m[2].trim() };
}

class SkillRegistry {
  constructor({ userDataDir, bundledDir = path.resolve(__dirname, '../skills') } = {}) {
    this.bundledDir = bundledDir;
    this.userDir = userDataDir ? path.join(userDataDir, 'skills') : null;
  }
  roots() {
    return [this.bundledDir, this.userDir].filter((d) => d && fs.existsSync(d));
  }
  list() {
    const map = new Map();
    for (const root of this.roots()) {
      let entries = [];
      try { entries = fs.readdirSync(root, { withFileTypes: true }); } catch { continue; }
      for (const entry of entries) {
        if (!entry.isDirectory()) continue;
        const file = path.join(root, entry.name, 'SKILL.md');
        if (!fs.existsSync(file)) continue;
        try {
          const { meta, body } = parseFrontmatter(fs.readFileSync(file, 'utf8'));
          const slug = String(meta.name || entry.name).toLowerCase().replace(/[^a-z0-9_-]/g, '-').slice(0, 64);
          if (!slug) continue;
          map.set(slug, {
            name: slug,
            description: String(meta.description || body.split(/\r?\n/)[0] || slug).slice(0, 220),
            file,
            source: root === this.userDir ? 'user' : 'bundled'
          });
        } catch {}
      }
    }
    return [...map.values()];
  }
  read(name) {
    const clean = String(name || '').trim().toLowerCase().replace(/[^a-z0-9_-]/g, '-');
    const hit = this.list().find((s) => s.name === clean);
    if (!hit) throw new Error(`Unknown skill "${name}". Available: ${this.list().map((s) => s.name).join(', ') || 'none'}.`);
    const { body } = parseFrontmatter(fs.readFileSync(hit.file, 'utf8'));
    return { name: hit.name, description: hit.description, instructions: body.slice(0, 12000) };
  }
  prompt() {
    const items = this.list();
    if (!items.length) return '';
    return '\nPlaybook skills (call skill tool {"tool":"skill","name":"<name>"} before first use when relevant):\n'
      + items.map((s) => `- ${s.name}: ${s.description}`).join('\n');
  }
}

module.exports = { SkillRegistry, parseFrontmatter };
