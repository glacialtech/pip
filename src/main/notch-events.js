'use strict';

const INTEGRATIONS_MAP = [
  { match: /github\.com/i, id: 'github', name: 'GitHub' },
  { match: /linear\.app/i, id: 'linear', name: 'Linear' },
  { match: /atlassian\.net|jira/i, id: 'jira', name: 'Jira' },
  { match: /notion\.so/i, id: 'notion', name: 'Notion' },
  { match: /slack\.com/i, id: 'slack', name: 'Slack' }
];

class NotchEventManager {
  constructor({ config, db, routines, sendTo, broadcast, fetchImpl } = {}) {
    this.config = config;
    this.db = db;
    this.routines = routines;
    this.sendTo = sendTo || (() => {});
    this.broadcast = broadcast || (() => {});
    this.fetch = fetchImpl || (typeof fetch !== 'undefined' ? fetch : null);
    this.dismissed = new Set();
    this.learnedWords = new Set();
    this.meetings = [];
    this.lastMorningDate = null;
  }

  learnWord(rawWord) {
    const word = String(rawWord || '').trim();
    if (!word || word.length < 3 || word.length > 40 || !/^[A-Za-z0-9_.-]+$/.test(word)) return false;
    if (this.learnedWords.has(word.toLowerCase())) return false;
    this.learnedWords.add(word.toLowerCase());
    const cfg = this.config?.raw?.() || {};
    const existing = Array.isArray(cfg.dictation?.customWords) ? cfg.dictation.customWords : [];
    if (!existing.includes(word)) {
      const updated = [...existing, word].slice(-200);
      try { this.config?.set?.({ dictation: { ...(cfg.dictation || {}), customWords: updated } }); } catch {}
      this.sendTo('notch', 'notch:live-event', {
        type: 'dictionary',
        title: `Learned word: "${word}"`,
        word
      });
      return true;
    }
    return false;
  }

  checkIntegration(titleOrUrl) {
    const str = String(titleOrUrl || '');
    for (const item of INTEGRATIONS_MAP) {
      if (item.match.test(str)) {
        if (this.dismissed.has(`int:${item.id}`)) return false;
        this.dismissed.add(`int:${item.id}`);
        this.sendTo('notch', 'notch:live-event', {
          type: 'integration',
          integrationId: item.id,
          name: item.name,
          title: `Connect ${item.name}?`,
          subtitle: `Let Pip sync with your ${item.name} workflow`
        });
        return true;
      }
    }
    return false;
  }

  addMeeting({ title, startsAt, joinUrl }) {
    if (!title || !startsAt) return null;
    const meeting = { id: String(Date.now()), title, startsAt: Number(startsAt), joinUrl: String(joinUrl || '') };
    this.meetings.push(meeting);
    this.checkMeetings();
    return meeting;
  }

  checkMeetings(now = Date.now()) {
    for (const m of this.meetings) {
      const diffMs = m.startsAt - now;
      const mins = Math.round(diffMs / 60000);
      if (mins >= 0 && mins <= 10) {
        if (!this.dismissed.has(`meet:${m.id}:${mins}`)) {
          this.dismissed.add(`meet:${m.id}:${mins}`);
          this.sendTo('notch', 'notch:live-event', {
            type: 'meeting',
            id: m.id,
            title: m.title,
            joinUrl: m.joinUrl,
            minutesLeft: mins,
            pillText: mins === 0 ? `Now: ${m.title}` : `In ${mins}m: ${m.title}`
          });
        }
      }
    }
  }

  async morningBrief(force = false) {
    const now = new Date();
    const todayStr = now.toISOString().slice(0, 10);
    if (!force && this.lastMorningDate === todayStr) return null;
    if (!force && now.getHours() < 5) return null;
    this.lastMorningDate = todayStr;

    let weather = null;
    try {
      if (this.fetch) {
        const res = await this.fetch('https://api.open-meteo.com/v1/forecast?latitude=47.4979&longitude=19.0402&current=temperature_2m&timezone=auto', { signal: AbortSignal.timeout(3000) });
        if (res.ok) {
          const data = await res.json();
          if (data.current?.temperature_2m != null) {
            weather = `${Math.round(data.current.temperature_2m)}°C`;
          }
        }
      }
    } catch {}

    const tasks = this.db?.listTasks?.() || [];
    const activeTasks = tasks.filter((t) => !['done', 'failed', 'stopped'].includes(t.details?.phase || t.status)).length;
    const routines = this.routines?.list?.() || [];
    const activeRoutines = routines.filter((r) => r.enabled).length;

    const payload = {
      type: 'morning',
      title: 'Morning brief',
      weather: weather || 'Fair',
      activeTasks,
      activeRoutines,
      text: `${weather ? weather + ' · ' : ''}${activeTasks} active task${activeTasks === 1 ? '' : 's'} · ${activeRoutines} routine${activeRoutines === 1 ? '' : 's'}`
    };
    this.sendTo('notch', 'notch:live-event', payload);
    return payload;
  }
}

module.exports = { NotchEventManager, INTEGRATIONS_MAP };
