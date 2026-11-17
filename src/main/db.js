'use strict';
const fs = require('fs');
const path = require('path');
const initSqlJs = require('sql.js');

let cachedSQLPromise = null;
function getSqlEngine() {
  if (!cachedSQLPromise) {
    const wasmPath = path.join(require.resolve('sql.js'), '..', 'sql-wasm.wasm');
    cachedSQLPromise = initSqlJs({ locateFile: () => wasmPath });
  }
  return cachedSQLPromise;
}

const SCHEMA = `
CREATE TABLE IF NOT EXISTS threads (
  id          TEXT PRIMARY KEY,
  title       TEXT NOT NULL DEFAULT 'New conversation',
  created_at  INTEGER NOT NULL,
  updated_at  INTEGER NOT NULL,
  archived    INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE IF NOT EXISTS messages (
  id          TEXT PRIMARY KEY,
  thread_id   TEXT NOT NULL REFERENCES threads(id) ON DELETE CASCADE,
  role        TEXT NOT NULL CHECK (role IN ('user','assistant','system')),
  content     TEXT NOT NULL,
  created_at  INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_messages_thread ON messages(thread_id, created_at);
CREATE TABLE IF NOT EXISTS memories (
  id          TEXT PRIMARY KEY,
  kind        TEXT NOT NULL DEFAULT 'note',
  content     TEXT NOT NULL,
  created_at  INTEGER NOT NULL,
  updated_at  INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS tasks (
  id          TEXT PRIMARY KEY,
  thread_id   TEXT,
  prompt      TEXT NOT NULL,
  status      TEXT NOT NULL DEFAULT 'queued' CHECK (status IN ('queued','running','done','failed','stopped')),
  result      TEXT,
  created_at  INTEGER NOT NULL,
  updated_at  INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS projects (
  id TEXT PRIMARY KEY, name TEXT NOT NULL, description TEXT NOT NULL DEFAULT '', created_at INTEGER NOT NULL, updated_at INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS routines (
  id TEXT PRIMARY KEY, name TEXT NOT NULL, prompt TEXT NOT NULL, schedule_json TEXT NOT NULL,
  enabled INTEGER NOT NULL DEFAULT 1, next_run INTEGER, last_run INTEGER, project_id TEXT, task_id TEXT,
  created_at INTEGER NOT NULL, updated_at INTEGER NOT NULL
);
`;

const now = () => Date.now();
const uid = () => (Date.now().toString(36) + Math.random().toString(36).slice(2, 10));

class Database {
  constructor(userDataDir) {
    this.file = path.join(userDataDir, 'pip.db');
    this.db = null;
    this._saveTimer = null;
  }

  async open() {
    const SQL = await getSqlEngine();
    let bytes = null;
    try { bytes = fs.readFileSync(this.file); } catch {}
    this.db = bytes ? new SQL.Database(bytes) : new SQL.Database();
    this.db.run('PRAGMA foreign_keys = ON;');
    this.db.run(SCHEMA);
    let migrated = false;
    for (const [table, column, definition] of [
      ['threads', 'project_id', 'TEXT'], ['threads', 'summary', "TEXT NOT NULL DEFAULT ''"],
      ['memories', 'project_id', 'TEXT'], ['memories', 'tags', "TEXT NOT NULL DEFAULT '[]'"],
      ['tasks', 'details', "TEXT NOT NULL DEFAULT '{}'"],
    ]) {
      if (!this._rows('PRAGMA table_info(' + table + ')').some((c) => c.name === column)) {
        this.db.run(`ALTER TABLE ${table} ADD COLUMN ${column} ${definition}`);
        migrated = true;
      }
    }
    if (!bytes || migrated) this._save();
    return this;
  }

  _rows(sql, params = []) {
    const stmt = this.db.prepare(sql);
    stmt.bind(params);
    const out = [];
    while (stmt.step()) out.push(stmt.getAsObject());
    stmt.free();
    return out;
  }

  _run(sql, params = []) {
    this.db.run(sql, params);
    this._scheduleSave();
  }

  _scheduleSave() {
    clearTimeout(this._saveTimer);
    this._saveTimer = setTimeout(() => this._save(), 250);
  }

  _save() {
    try {
      fs.mkdirSync(path.dirname(this.file), { recursive: true });
      fs.writeFileSync(this.file, Buffer.from(this.db.export()));
    } catch (err) {
      console.error('[pip] db save failed:', err.message);
    }
  }

  close() {
    clearTimeout(this._saveTimer); this._saveTimer = null;
    if (this.db) { this._save(); this.db.close(); this.db = null; }
  }

  createThread(title, projectId = null) {
    const id = uid(); const t = now();
    this._run('INSERT INTO threads (id,title,created_at,updated_at,project_id) VALUES (?,?,?,?,?)',
      [id, (title && String(title).slice(0, 200)) || 'New conversation', t, t, projectId]);
    return this.getThread(id);
  }
  getThread(id) { return this._rows('SELECT * FROM threads WHERE id = ?', [String(id)])[0] || null; }
  listThreads() { return this._rows('SELECT * FROM threads WHERE archived = 0 ORDER BY updated_at DESC LIMIT 200'); }
  touchThread(id) { this._run('UPDATE threads SET updated_at = ? WHERE id = ?', [now(), String(id)]); }
  renameThread(id, title) { this._run('UPDATE threads SET title = ?, updated_at = ? WHERE id = ?', [String(title).slice(0, 200), now(), String(id)]); }
  assignThread(id, projectId) { this._run('UPDATE threads SET project_id = ?, updated_at = ? WHERE id = ?', [projectId || null, now(), String(id)]); return this.getThread(id); }
  summarizeThread(id, summary) { this._run('UPDATE threads SET summary = ? WHERE id = ?', [String(summary || '').slice(0, 6000), String(id)]); }
  deleteThread(id) {
    // explicit message delete too, in case FK cascade isn't active for this build
    this._run('DELETE FROM messages WHERE thread_id = ?', [String(id)]);
    this._run('DELETE FROM tasks WHERE thread_id = ?', [String(id)]);
    this._run('DELETE FROM threads WHERE id = ?', [String(id)]);
    return true;
  }

  addMessage(threadId, role, content) {
    if (!['user', 'assistant', 'system'].includes(role)) throw new Error('bad role');
    const id = uid();
    this._run('INSERT INTO messages (id,thread_id,role,content,created_at) VALUES (?,?,?,?,?)',
      [id, String(threadId), role, String(content ?? ''), now()]);
    this.touchThread(threadId);
    return { id, threadId, role, content, created_at: now() };
  }
  listMessages(threadId, limit = 100) {
    return this._rows('SELECT * FROM (SELECT rowid AS sequence, * FROM messages WHERE thread_id = ? ORDER BY created_at DESC, rowid DESC LIMIT ?) ORDER BY created_at ASC, sequence ASC',
      [String(threadId), Math.max(1, Math.min(500, limit | 0))]);
  }

  addMemory(content, kind = 'note', projectId = null, tags = []) {
    const id = uid(); const t = now();
    this._run('INSERT INTO memories (id,kind,content,created_at,updated_at,project_id,tags) VALUES (?,?,?,?,?,?,?)',
      [id, String(kind).slice(0, 40), String(content ?? '').slice(0, 4000), t, t, projectId, JSON.stringify(tags)]);
    return { id };
  }
  listMemories() { return this._rows('SELECT * FROM memories ORDER BY updated_at DESC LIMIT 200'); }
  updateMemory(id, { content, kind, projectId, tags } = {}) {
    const row = this._rows('SELECT * FROM memories WHERE id = ?', [String(id)])[0]; if (!row) throw new Error('Memory not found.');
    this._run('UPDATE memories SET content = ?, kind = ?, project_id = ?, tags = ?, updated_at = ? WHERE id = ?', [String(content ?? row.content).slice(0, 4000), String(kind ?? row.kind).slice(0, 40), projectId === undefined ? row.project_id : projectId || null, tags === undefined ? row.tags : JSON.stringify(tags), now(), String(id)]);
    return this._rows('SELECT * FROM memories WHERE id = ?', [String(id)])[0];
  }
  deleteMemory(id) { this._run('DELETE FROM memories WHERE id = ?', [String(id)]); return true; }
  clearMemories() { this._run('DELETE FROM memories'); return true; }

  createTask(prompt, threadId = null, details = {}) {
    const id = uid(); const t = now();
    this._run('INSERT INTO tasks (id,thread_id,prompt,status,created_at,updated_at,details) VALUES (?,?,?,?,?,?,?)',
      [id, threadId, String(prompt ?? ''), 'queued', t, t, JSON.stringify(details)]);
    return id;
  }
  updateTask(id, status, result) {
    this._run('UPDATE tasks SET status = ?, result = COALESCE(?, result), updated_at = ? WHERE id = ?',
      [status, result ?? null, now(), String(id)]);
  }
  taskRow(row) { if (!row) return null; try { return { ...row, details: JSON.parse(row.details || '{}') }; } catch { return { ...row, details: {} }; } }
  getTask(id) { return this.taskRow(this._rows('SELECT * FROM tasks WHERE id = ?', [String(id)])[0]); }
  listTasks() { return this._rows('SELECT * FROM tasks ORDER BY updated_at DESC LIMIT 100').map((r) => this.taskRow(r)); }
  deleteTask(id) { this._run('DELETE FROM tasks WHERE id = ?', [String(id)]); return true; }
  restoreTask(task) {
    if (!task || !task.id) return null;
    const t = now();
    this._run('INSERT OR REPLACE INTO tasks (id,thread_id,prompt,status,result,created_at,updated_at,details) VALUES (?,?,?,?,?,?,?,?)',
      [String(task.id), task.thread_id || null, String(task.prompt ?? ''), String(task.status || 'done'), task.result ?? null, task.created_at || t, t, JSON.stringify(task.details || {})]);
    return this.getTask(task.id);
  }
  patchTask(id, patch) { const row = this.getTask(id); if (!row) throw new Error('Task not found.'); this._run('UPDATE tasks SET details = ?, updated_at = ? WHERE id = ?', [JSON.stringify({ ...row.details, ...patch }), now(), String(id)]); return this.getTask(id); }
  markStaleJobs() { for (const task of this.listTasks().filter((t) => ['running', 'queued'].includes(t.status))) { this.updateTask(task.id, 'stopped'); this.patchTask(task.id, { phase: 'interrupted', message: 'Interrupted when Pip closed. Resume to continue.' }); } }

  createProject(name, description = '') { const id = uid(), t = now(); if (!String(name).trim()) throw new Error('Name your project.'); this._run('INSERT INTO projects VALUES (?,?,?,?,?)', [id, String(name).trim().slice(0, 120), String(description).slice(0, 2000), t, t]); return this.getProject(id); }
  getProject(id) { return this._rows('SELECT * FROM projects WHERE id = ?', [String(id)])[0] || null; }
  listProjects() { return this._rows('SELECT * FROM projects ORDER BY updated_at DESC'); }
  updateProject(id, { name, description } = {}) { const p = this.getProject(id); if (!p) throw new Error('Project not found.'); this._run('UPDATE projects SET name=?, description=?, updated_at=? WHERE id=?', [String(name ?? p.name).slice(0, 120), String(description ?? p.description).slice(0, 2000), now(), String(id)]); return this.getProject(id); }
  deleteProject(id) { this._run('UPDATE threads SET project_id=NULL WHERE project_id=?', [String(id)]); this._run('UPDATE memories SET project_id=NULL WHERE project_id=?', [String(id)]); this._run('UPDATE routines SET project_id=NULL WHERE project_id=?', [String(id)]); this._run('DELETE FROM projects WHERE id=?', [String(id)]); return true; }

  saveRoutine(value) {
    const id = value.id || uid(), previous = this.getRoutine(id), t = now();
    const v = { ...previous, ...value, id };
    this._run('INSERT OR REPLACE INTO routines VALUES (?,?,?,?,?,?,?,?,?,?,?)', [id, String(v.name || 'Routine').slice(0, 120), String(v.prompt || '').slice(0, 6000), JSON.stringify(v.schedule), v.enabled === false ? 0 : 1, v.next_run ?? null, v.last_run ?? null, v.project_id || null, v.task_id || null, previous?.created_at || t, t]);
    return this.getRoutine(id);
  }
  routineRow(row) { if (!row) return null; return { ...row, enabled: Boolean(row.enabled), schedule: JSON.parse(row.schedule_json) }; }
  getRoutine(id) { return this.routineRow(this._rows('SELECT * FROM routines WHERE id=?', [String(id)])[0]); }
  listRoutines() { return this._rows('SELECT * FROM routines ORDER BY created_at DESC').map((r) => this.routineRow(r)); }
  deleteRoutine(id) { this._run('DELETE FROM routines WHERE id=?', [String(id)]); return true; }
}

module.exports = { Database, uid };
