'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const { NotchEventManager } = require('../src/main/notch-events');

test('NotchEventManager learns technical dictionary words and emits live event', () => {
  let savedPatch = null;
  let sentEvent = null;
  const mockConfig = {
    raw: () => ({ dictation: { customWords: ['Python', 'Electron'] } }),
    set: (patch) => { savedPatch = patch; }
  };
  const manager = new NotchEventManager({
    config: mockConfig,
    sendTo: (_tgt, channel, payload) => { sentEvent = { channel, payload }; }
  });

  // Learn a new word
  const learned = manager.learnWord('LangGraph');
  assert.equal(learned, true);
  assert.ok(savedPatch?.dictation?.customWords?.includes('LangGraph'));
  assert.equal(sentEvent?.channel, 'notch:live-event');
  assert.equal(sentEvent?.payload?.type, 'dictionary');
  assert.equal(sentEvent?.payload?.word, 'LangGraph');

  // Duplicate word should not trigger re-save
  const reLearn = manager.learnWord('LangGraph');
  assert.equal(reLearn, false);

  // Invalid / too short word
  assert.equal(manager.learnWord('a'), false);
  assert.equal(manager.learnWord(''), false);
});

test('NotchEventManager detects integrations and notifies notch', () => {
  const events = [];
  const manager = new NotchEventManager({
    sendTo: (_tgt, channel, payload) => events.push(payload)
  });

  assert.equal(manager.checkIntegration('https://linear.app/team/issue/ENG-123'), true);
  assert.equal(events.length, 1);
  assert.equal(events[0].type, 'integration');
  assert.equal(events[0].name, 'Linear');

  // Once dismissed / suggested, should not spam on repeated visits
  assert.equal(manager.checkIntegration('https://linear.app/team/issue/ENG-456'), false);
});

test('NotchEventManager tracks meeting countdown and surfaces join pill', () => {
  const events = [];
  const manager = new NotchEventManager({
    sendTo: (_tgt, channel, payload) => events.push(payload)
  });

  const now = Date.now();
  // Meeting starting in 5 minutes
  manager.addMeeting({
    title: 'Design Standup',
    startsAt: now + 5 * 60 * 1000,
    joinUrl: 'https://meet.google.com/abc-defg-hij'
  });

  assert.equal(events.length, 1);
  assert.equal(events[0].type, 'meeting');
  assert.equal(events[0].title, 'Design Standup');
  assert.equal(events[0].minutesLeft, 5);
  assert.equal(events[0].pillText, 'In 5m: Design Standup');
});
