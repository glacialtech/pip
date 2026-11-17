'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const { NotchEventManager } = require('../src/main/notch-events');

test('NotchEventManager compiles and emits morning brief card', async () => {
  const events = [];
  const mockDb = {
    listTasks: () => [
      { id: 't1', status: 'running', details: { phase: 'working' } },
      { id: 't2', status: 'done', details: { phase: 'done' } }
    ]
  };
  const mockRoutines = {
    list: () => [
      { id: 'r1', enabled: true, name: 'Daily HN Summary' },
      { id: 'r2', enabled: false, name: 'Inactive' }
    ]
  };
  const fakeFetch = async () => ({
    ok: true,
    json: async () => ({ current: { temperature_2m: 19.4 } })
  });

  const manager = new NotchEventManager({
    db: mockDb,
    routines: mockRoutines,
    fetchImpl: fakeFetch,
    sendTo: (_tgt, channel, payload) => events.push(payload)
  });

  const brief = await manager.morningBrief(true);
  assert.equal(brief.weather, '19°C');
  assert.equal(brief.activeTasks, 1);
  assert.equal(brief.activeRoutines, 1);
  assert.match(brief.text, /19°C · 1 active task · 1 routine/);

  assert.equal(events.length, 1);
  assert.equal(events[0].type, 'morning');

  // Should not send again on same day unless forced
  const second = await manager.morningBrief(false);
  assert.equal(second, null);
});
