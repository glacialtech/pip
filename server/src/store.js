'use strict';
// A tiny JSON-file store so the scaffold runs with zero native dependencies.
// It is fine for development and a small single-instance deployment. For a real
// multi-instance production service, swap this module for Postgres (Neon/Supabase)
// behind the same method names — nothing else in the server needs to change.
const fs = require('node:fs');
const path = require('node:path');

class Store {
  constructor(dir) {
    this.file = path.join(dir, 'db.json');
    fs.mkdirSync(dir, { recursive: true });
    this.data = { users: {}, subs: {}, usage: {}, oauth: {} };
    try {
      const d = JSON.parse(fs.readFileSync(this.file, 'utf8'));
      if (d && typeof d === 'object') this.data = { users: {}, subs: {}, usage: {}, oauth: {}, ...d };
    } catch { /* fresh db */ }
    this._timer = null;
  }

  _save() {
    clearTimeout(this._timer);
    this._timer = setTimeout(() => this.flush(), 60);
    this._timer.unref?.();
  }
  flush() {
    try {
      fs.mkdirSync(path.dirname(this.file), { recursive: true });
      fs.writeFileSync(this.file, JSON.stringify(this.data, null, 2), { mode: 0o600 });
    } catch (e) { console.error('[pipcloud] store write failed:', e.message); }
  }

  // Users are keyed by lowercased email.
  getUserByEmail(email) { return this.data.users[String(email || '').toLowerCase()] || null; }
  getUser(id) { return Object.values(this.data.users).find((u) => u.id === id) || null; }
  createUser(user) { this.data.users[user.email.toLowerCase()] = user; this._save(); return user; }

  // Subscriptions, keyed by user id.
  getSub(userId) { return this.data.subs[userId] || null; }
  setSub(userId, patch) { this.data.subs[userId] = { ...(this.data.subs[userId] || {}), ...patch }; this._save(); }
  findUserByCustomer(customer) {
    const uid = Object.keys(this.data.subs).find((id) => this.data.subs[id]?.stripeCustomer === customer);
    return uid ? this.getUser(uid) : null;
  }

  // Usage, keyed by userId:YYYY-MM-DD (UTC).
  getUsage(userId, day) { return this.data.usage[`${userId}:${day}`] || { input: 0, output: 0, requests: 0 }; }
  addUsage(userId, day, inputTokens, outputTokens) {
    const key = `${userId}:${day}`;
    const cur = this.data.usage[key] || { input: 0, output: 0, requests: 0 };
    cur.input += inputTokens || 0;
    cur.output += outputTokens || 0;
    cur.requests += 1;
    this.data.usage[key] = cur;
    this._save();
    return cur;
  }
}

module.exports = { Store };
