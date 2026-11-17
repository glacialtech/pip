'use strict';
const DAYS = { monday: 1, tuesday: 2, wednesday: 3, thursday: 4, friday: 5, saturday: 6, sunday: 7 };
const DEFAULT_ZONE = () => Intl.DateTimeFormat().resolvedOptions().timeZone || 'UTC';
function validZone(zone) { try { new Intl.DateTimeFormat('en', { timeZone: zone }).format(); return zone; } catch { throw new Error('Choose a valid time zone, such as Europe/Budapest.'); } }
function localParts(time, timezone) {
  const p = Object.fromEntries(new Intl.DateTimeFormat('en-GB', { timeZone: timezone, year: 'numeric', month: '2-digit', day: '2-digit', hour: '2-digit', minute: '2-digit', hourCycle: 'h23' }).formatToParts(time).map((v) => [v.type, v.value]));
  return { year: +p.year, month: +p.month, day: +p.day, hour: +p.hour, minute: +p.minute };
}
function zonedTime(parts, timezone) {
  const nominal = Date.UTC(parts.year, parts.month - 1, parts.day, parts.hour, parts.minute);
  let time = nominal;
  for (let i = 0; i < 3; i++) { const local = localParts(time, timezone); const offset = Date.UTC(local.year, local.month - 1, local.day, local.hour, local.minute) - nominal; time -= offset; if (!offset) break; }
  return time;
}
function normalizeSchedule(value, timezone = DEFAULT_ZONE()) {
  if (!value || typeof value !== 'object') throw new Error('Choose when this routine should run.');
  const type = value.type, zone = validZone(value.timezone || timezone);
  if (type === 'interval') { const minutes = Number(value.minutes); if (!Number.isFinite(minutes) || minutes < 1 || minutes > 525600) throw new Error('An interval must be between 1 minute and a year.'); return { type, minutes, timezone: zone }; }
  if (type === 'once') { const at = typeof value.at === 'number' ? value.at : Date.parse(value.at); if (!Number.isFinite(at)) throw new Error('Choose a valid date and time.'); return { type, at, timezone: zone }; }
  if (!['daily', 'weekly'].includes(type)) throw new Error('Supported schedules: daily, weekly, interval, and once.');
  const hour = Number(value.hour ?? 9), minute = Number(value.minute ?? 0);
  if (!Number.isInteger(hour) || hour < 0 || hour > 23 || !Number.isInteger(minute) || minute < 0 || minute > 59) throw new Error('Use a valid time from 00:00 to 23:59.');
  const days = type === 'weekly' ? [...new Set(value.days || [])].map(Number).sort() : undefined;
  if (days && (!days.length || days.some((d) => !Number.isInteger(d) || d < 1 || d > 7))) throw new Error('Choose at least one day of the week.');
  return { type, hour, minute, timezone: zone, ...(days ? { days } : {}) };
}
function nextOccurrence(schedule, after = Date.now()) {
  const s = normalizeSchedule(schedule);
  if (s.type === 'once') return s.at > after ? s.at : null;
  if (s.type === 'interval') return after + s.minutes * 60000;
  const local = localParts(after, s.timezone);
  for (let add = 0; add <= 8; add++) {
    const day = new Date(Date.UTC(local.year, local.month - 1, local.day + add));
    const week = day.getUTCDay() || 7; if (s.days && !s.days.includes(week)) continue;
    const parts = { year: day.getUTCFullYear(), month: day.getUTCMonth() + 1, day: day.getUTCDate(), hour: s.hour, minute: s.minute };
    const at = zonedTime(parts, s.timezone), check = localParts(at, s.timezone);
    if (at > after && check.hour === s.hour && check.minute === s.minute && check.day === parts.day) return at;
  }
  throw new Error('Could not resolve the next occurrence in this time zone.');
}
function parseSchedule(text, { timezone = DEFAULT_ZONE(), now = Date.now() } = {}) {
  const source = String(text || '').trim(); let rest = source, schedule;
  const interval = source.match(/^every\s+(?:(\d+)\s+)?(minutes?|hours?)\b\s*[,.:—-]?\s*/i);
  const delay = source.match(/^in\s+(\d+)\s+(minutes?|hours?|days?)\b\s*[,.:—-]?\s*/i);
  if (interval) { schedule = { type: 'interval', minutes: Number(interval[1] || 1) * (/hour/i.test(interval[2]) ? 60 : 1), timezone }; rest = source.slice(interval[0].length); }
  else if (delay) { schedule = { type: 'once', at: now + Number(delay[1]) * (/day/i.test(delay[2]) ? 86400000 : /hour/i.test(delay[2]) ? 3600000 : 60000), timezone }; rest = source.slice(delay[0].length); }
  else {
    const weekly = source.match(/^every\s+(weekday|weekend|monday|tuesday|wednesday|thursday|friday|saturday|sunday)s?\b\s*/i);
    const daily = source.match(/^(?:every\s+day|daily)\b\s*/i);
    if (!weekly && !daily) throw new Error('Try “every Friday at 5pm …”, “daily at 09:00 …”, or “every 30 minutes …”.');
    rest = source.slice((weekly || daily)[0].length);
    schedule = weekly ? { type: 'weekly', days: weekly[1].toLowerCase() === 'weekday' ? [1, 2, 3, 4, 5] : weekly[1].toLowerCase() === 'weekend' ? [6, 7] : [DAYS[weekly[1].toLowerCase()]], hour: 9, minute: 0, timezone } : { type: 'daily', hour: 9, minute: 0, timezone };
    const clock = rest.match(/^(?:at\s+)(\d{1,2})(?::(\d{2}))?\s*(am|pm)?\b\s*[,.:—-]?\s*/i);
    if (clock) { let hour = Number(clock[1]); if (clock[3]) { if (hour < 1 || hour > 12) throw new Error('Use 1–12 with am or pm.'); hour = hour % 12 + (/pm/i.test(clock[3]) ? 12 : 0); } schedule.hour = hour; schedule.minute = Number(clock[2] || 0); rest = rest.slice(clock[0].length); }
  }
  return { schedule: normalizeSchedule(schedule, timezone), prompt: rest.trim() };
}
class RoutineScheduler {
  constructor({ db, runner, emit, now = () => Date.now() }) { Object.assign(this, { db, runner, now }); this.emit = emit || (() => {}); this.timer = null; this.active = false; this.running = new Set(); }
  list() { return this.db.listRoutines(); }
  get(id) { const routine = this.db.getRoutine(id); if (!routine) throw new Error('Routine not found.'); return routine; }
  create(input) {
    const parsed = typeof input.schedule === 'string' ? parseSchedule(input.schedule, { timezone: input.timezone, now: this.now() }) : { schedule: normalizeSchedule(input.schedule, input.timezone), prompt: '' };
    const prompt = String(input.prompt || input.task || parsed.prompt).trim(); if (!prompt) throw new Error('What should this routine do?');
    const schedule = parsed.schedule;
    const value = this.db.saveRoutine({ name: input.name || prompt.slice(0, 60), prompt, schedule, enabled: input.enabled !== false, next_run: schedule.type === 'once' ? schedule.at : nextOccurrence(schedule, this.now()), project_id: input.projectId || null });
    this.changed(); return value;
  }
  update(id, patch) {
    const previous = this.get(id), value = { ...previous, ...patch };
    if (patch.schedule) { value.schedule = typeof patch.schedule === 'string' ? parseSchedule(patch.schedule, { timezone: patch.timezone || previous.schedule.timezone, now: this.now() }).schedule : normalizeSchedule(patch.schedule); value.next_run = value.schedule.type === 'once' ? value.schedule.at : nextOccurrence(value.schedule, this.now()); }
    if (patch.projectId !== undefined) value.project_id = patch.projectId || null;
    const result = this.db.saveRoutine(value); this.changed(); return result;
  }
  pause(id, paused = true) { const routine = this.get(id); const result = this.db.saveRoutine({ ...routine, enabled: !paused, next_run: !paused && (!routine.next_run || routine.next_run < this.now()) ? nextOccurrence(routine.schedule, this.now()) : routine.next_run }); this.changed(); return result; }
  remove(id) { this.db.deleteRoutine(id); this.changed(); return true; }
  runNow(id) {
    const routine = this.get(id), task = routine.task_id && this.runner.get(routine.task_id);
    if (this.running.has(id) || task && ['running', 'queued'].includes(task.status)) throw new Error('This routine already has a task running.');
    this.running.add(id);
    try {
      const started = this.runner.start(routine.prompt, { name: routine.name, projectId: routine.project_id, context: 'This task was started by a user-configured local routine.' });
      const at = this.now(); this.db.saveRoutine({ ...routine, task_id: started.taskId, last_run: at, next_run: nextOccurrence(routine.schedule, at), enabled: routine.schedule.type === 'once' ? false : routine.enabled });
      this.emit('routine:ran', { routineId: id, ...started }); this.changed(); return started;
    } finally { this.running.delete(id); }
  }
  changed() { this.emit('routines:changed', this.list()); this.arm(); }
  start() { this.active = true; this.tick(); }
  stop() { this.active = false; clearTimeout(this.timer); this.timer = null; }
  tick() {
    if (!this.active) return;
    const now = this.now();
    for (const routine of this.list()) if (routine.enabled && routine.next_run != null && routine.next_run <= now) {
      try { this.runNow(routine.id); }
      catch (error) { this.db.saveRoutine({ ...routine, next_run: nextOccurrence(routine.schedule, now), enabled: routine.schedule.type === 'once' ? false : routine.enabled }); this.emit('routine:error', { routineId: routine.id, error: error.message }); }
    }
    this.arm();
  }
  arm() {
    clearTimeout(this.timer); this.timer = null; if (!this.active) return;
    const due = this.list().filter((r) => r.enabled && r.next_run != null).map((r) => r.next_run);
    if (!due.length) return;
    this.timer = setTimeout(() => this.tick(), Math.max(50, Math.min(60000, Math.min(...due) - this.now()))); this.timer.unref?.();
  }
}
module.exports = { RoutineScheduler, parseSchedule, normalizeSchedule, nextOccurrence, localParts };
