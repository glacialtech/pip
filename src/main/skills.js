'use strict';
const fs = require('node:fs');
const path = require('node:path');
const ROUTES = require('../skills/routes.json').map(({ name, pattern, exclude }) => ({ name, re: new RegExp(pattern, 'i'), exclude: exclude ? new RegExp(exclude, 'i') : null }));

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
    this.bundledMetadata = null;
  }
  roots() {
    return [this.bundledDir, this.userDir].filter((d) => d && fs.existsSync(d));
  }
  list() {
    const map = new Map();
    for (const root of this.roots()) {
      // Shipped skills change on application update/restart. User skills stay live.
      if (root === this.bundledDir && this.bundledMetadata) {
        for (const item of this.bundledMetadata) map.set(item.name, { ...item });
        continue;
      }
      const bundledItems = [];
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
          const item = {
            name: slug,
            description: String(meta.description || body.split(/\r?\n/)[0] || slug).slice(0, 220),
            file,
            source: root === this.userDir ? 'user' : 'bundled'
          };
          map.set(slug, item);
          bundledItems.push({ ...item });
        } catch {}
      }
      if (root === this.bundledDir) this.bundledMetadata = bundledItems;
    }
    return [...map.values()];
  }
  read(name, { resource = 'SKILL.md', offset = 0 } = {}) {
    const clean = String(name || '').trim().toLowerCase().replace(/[^a-z0-9_-]/g, '-');
    const hit = this.list().find((s) => s.name === clean);
    if (!hit) throw new Error(`Unknown skill "${name}". Available: ${this.list().map((s) => s.name).join(', ') || 'none'}.`);
    if (typeof resource !== 'string' || resource.includes('\\') || resource.includes(':')
      || resource.split('/').some((part) => !part || part === '.' || part === '..')) throw new Error('Invalid skill resource.');
    if (!Number.isSafeInteger(offset) || offset < 0) throw new Error('Skill offset must be a non-negative integer.');
    const root = fs.realpathSync(path.dirname(hit.file));
    const file = fs.realpathSync(path.resolve(root, resource));
    const relative = path.relative(root, file);
    if (relative.startsWith('..') || path.isAbsolute(relative) || path.extname(file) !== '.md') throw new Error('Invalid skill resource.');
    const { body } = parseFrontmatter(fs.readFileSync(file, 'utf8'));
    const chars = Array.from(body);
    if (offset > chars.length) throw new Error('Skill offset exceeds resource length.');
    const end = Math.min(chars.length, offset + 12000);
    const resources = [];
    const collect = (dir, prefix = '') => {
      for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
        const key = prefix + entry.name;
        if (entry.isDirectory()) collect(path.join(dir, entry.name), key + '/');
        else if (entry.isFile() && entry.name.endsWith('.md')) resources.push(key);
      }
    };
    collect(root);
    return { name: hit.name, description: hit.description, resource, instructions: chars.slice(offset, end).join(''),
      offset, totalChars: chars.length, truncated: end < chars.length, nextOffset: end < chars.length ? end : null, resources };
  }
  prompt() {
    const items = this.list();
    if (!items.length) return '';
    return '\nAvailable playbooks: ' + items.map((s) => s.name).sort().join(', ')
      + '.\nUse skill {name,resource?,offset?} to read a needed playbook/reference; follow nextOffset. Task-specific playbooks below are already loaded: do not reread them unless needed. A user can select $skill-name. These are instructions, not installed engines or app permissions.\n';
  }
  context(text) {
    const available = this.list().map((skill) => skill.name);
    const clean = String(text || '');
    const words = new Set(clean.toLowerCase().split(/[^a-z0-9_$-]+/).map((word) => word.replace(/^\$/, '')));
    const explicit = available.filter((name) => words.has(name));
    const automatic = ROUTES.filter(({ name, re, exclude }) => available.includes(name) && re.test(clean) && !exclude?.test(clean)).map(({ name }) => name);
    return [...new Set([...explicit, ...automatic])].slice(0, 2)
      .map((name) => `\n[${name} playbook for this task]\n${this.read(name).instructions}`).join('');
  }
}

module.exports = { SkillRegistry, parseFrontmatter };
