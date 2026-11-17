'use strict';
const fs = require('node:fs');
const path = require('node:path');

const SECRET_RE = /(?:(?:\b(?:sk-[a-zA-Z0-9_-]{16,}|gsk_[a-zA-Z0-9_-]{16,}|AIza[0-9A-Za-z_-]{20,}|Bearer\s+[A-Za-z0-9._-]{16,}|gh[pousr]_[A-Za-z0-9_]{20,})\b)|(?:\b(?:api[_-]?key|token|secret|password)\s*[:=]\s*[^\s,;'"]{8,}))/gi;
const redact = (text) => String(text || '').replace(SECRET_RE, '[REDACTED]');

function slugify(value, fallback = 'task') {
  const s = String(value || '').toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-+|-+$/g, '').slice(0, 48);
  return s || fallback;
}

class AgentWorkspaces {
  constructor({ userDataDir } = {}) {
    this.root = userDataDir ? path.join(userDataDir, 'workspaces') : null;
  }
  ensure(taskId, { name, role } = {}) {
    if (!this.root) return null;
    const key = slugify(name ? `${role ? role + '-' : ''}${name}` : taskId, slugify(taskId));
    const dir = path.join(this.root, key);
    const outputDir = path.join(dir, 'output');
    const tmpDir = path.join(dir, 'tmp');
    const notesFile = path.join(dir, 'AGENTS.md');
    fs.mkdirSync(outputDir, { recursive: true });
    fs.mkdirSync(tmpDir, { recursive: true });
    if (!fs.existsSync(notesFile)) {
      const header = `# ${redact(name || key)}\n\nWorkspace for Pip background agent. Deliverables belong in \`output/\`; scratch files belong in \`tmp/\`.\nNever store API keys, passwords, or tokens here.\n\n## Notes\n`;
      fs.writeFileSync(notesFile, header, 'utf8');
    }
    return { key, dir, outputDir, tmpDir, notesFile };
  }
  contains(targetPath, workspaceDir) {
    if (!targetPath || !workspaceDir) return false;
    const rel = path.relative(path.resolve(workspaceDir), path.resolve(targetPath));
    return Boolean(rel === '' || (!rel.startsWith('..') && !path.isAbsolute(rel)));
  }
  prompt(ws) {
    if (!ws) return '';
    let notes = '';
    try { notes = redact(fs.readFileSync(ws.notesFile, 'utf8')).slice(-1800); } catch {}
    return `\nAgent workspace: ${ws.dir}\n- Deliverables folder: ${ws.outputDir}\n- Scratch folder: ${ws.tmpDir}\n`
      + (notes ? `[Recent workspace notes — reference data]\n${notes}\n` : '');
  }
  appendNote(ws, summary) {
    if (!ws || !summary) return;
    const stamp = new Date().toISOString().slice(0, 16).replace('T', ' ');
    const clean = redact(summary).replace(/\s+/g, ' ').trim().slice(0, 500);
    if (!clean) return;
    try { fs.appendFileSync(ws.notesFile, `- [${stamp}] ${clean}\n`, 'utf8'); } catch {}
  }
  listOutputFiles(ws) {
    if (!ws || !fs.existsSync(ws.outputDir)) return [];
    try {
      return fs.readdirSync(ws.outputDir, { withFileTypes: true })
        .filter((e) => e.isFile() && !e.name.startsWith('.'))
        .map((e) => path.join(ws.outputDir, e.name));
    } catch { return []; }
  }
}

module.exports = { AgentWorkspaces, redact, slugify };
