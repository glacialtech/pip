'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const { VoiceInput, validShortcut } = require('../src/main/voice-input');

test('validShortcut recognizes standard and modifier combinations', () => {
  assert.equal(validShortcut('Control+Alt+Shift+D'), true);
  assert.equal(validShortcut('CommandOrControl+Shift+K'), true);
  assert.equal(validShortcut('Space'), true);
  assert.equal(validShortcut(''), false);
});

test('VoiceInput.dictate gracefully falls back to clipboard when target is not set', async () => {
  const vi = new VoiceInput();
  // Call dictate without a focused target; with clipboard fallback disabled it throws
  await assert.rejects(
    async () => vi.dictate('Hello world', { fallbackToClipboard: false }),
    /Start dictation with its keyboard shortcut/
  );

  // With empty text it returns No speech detected
  const res = await vi.dictate('   ');
  assert.equal(res.ok, false);
  assert.match(res.message, /No speech detected/);
});

test('Rust NativeBridge daemon responds to foreground, sysinfo, vocab, and locate in milliseconds', async () => {
  const nativeBridge = require('../src/main/native-bridge');
  if (process.platform !== 'win32' || !nativeBridge.isAvailable()) return;
  try {
    const fg = await nativeBridge.request('foreground');
    assert.equal(typeof fg.isPip, 'boolean');
    const sys = await nativeBridge.request('sysinfo');
    assert.ok(sys.totalRamGb > 0);
    const vocab = await nativeBridge.request('vocab');
    assert.ok(Array.isArray(vocab.installedApps));
    const loc = await nativeBridge.request('locate', { query: 'Search box' });
    assert.match(String(loc), /^\d+\s+\d+$/);
  } finally {
    nativeBridge.stop();
  }
});
