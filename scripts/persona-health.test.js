'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const Mascot = require('../src/renderer/shared/mascot');
const { CaptureProtection } = require('../src/main/capture-protection');

test('Mascot provides squad packs matching HeyClicky specification', () => {
  assert.ok(Mascot.squads.classicClouds);
  assert.ok(Mascot.squads.cyberFrost);
  assert.ok(Mascot.squads.amberEmber);
  assert.ok(Mascot.squads.emeraldSprout);
  assert.ok(Mascot.squads.violetNova);

  assert.equal(Mascot.getSquad('cyberFrost').accent, '#00e5ff');
  assert.equal(Mascot.getSquad('amberEmber').accent, '#ff9800');
  assert.equal(Mascot.getSquad('non-existent-squad').id, 'classicClouds');
});

test('CaptureProtection respects screen recording visibility preference', () => {
  let showInRecordings = false;
  const cp = new CaptureProtection({
    preferred: () => !showInRecordings
  });

  // Default: hidden from screen recordings (protected)
  assert.equal(cp.active(), true);

  // User enables show_in_screen_recordings (unprotected so OBS / Zoom sees Pip)
  showInRecordings = true;
  assert.equal(cp.active(), false);

  // An active lease (e.g. during internal screenshot) temporarily re-enables protection
  const release = cp.acquire();
  assert.equal(cp.active(), true);
  release();
  assert.equal(cp.active(), false);
});
