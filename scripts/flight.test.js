'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const vm = require('node:vm');
const fs = require('node:fs');
const path = require('node:path');

const Flight = require('../frontend/renderer/companion/flight.js');

test('arcLift scales linearly by 0.22 and caps at 110 px', () => {
  assert.equal(Flight.arcLift(0), 0);
  assert.equal(Flight.arcLift(-50), 0);
  assert.equal(Flight.arcLift(NaN), 0);
  assert.ok(Math.abs(Flight.arcLift(100) - 22) < 1e-9);
  assert.ok(Math.abs(Flight.arcLift(500) - 110) < 1e-9);
  assert.equal(Flight.arcLift(2000), 110);
});

test('flightDuration clamps to [0.55, 1.2] s and respects speed factors', () => {
  assert.ok(Math.abs(Flight.flightDuration(0) - 0.55) < 1e-9);
  assert.ok(Math.abs(Flight.flightDuration(100) - 0.55) < 1e-9);
  assert.ok(Math.abs(Flight.flightDuration(900) - 1.0) < 1e-9);
  assert.ok(Math.abs(Flight.flightDuration(5000) - 1.2) < 1e-9);
  assert.ok(Math.abs(Flight.flightDuration(900, 'slow') - 1.0 / 0.65) < 1e-9);
  assert.ok(Math.abs(Flight.flightDuration(900, 'fast') - 1.0 / 1.6) < 1e-9);
});

test('flight always arcs upward (negative Y) in both left-to-right and right-to-left directions', () => {
  const s = { x: 100, y: 500 };
  const t = { x: 700, y: 500 };

  const ltr = Flight.planFlight(s, t, 0);
  assert.ok(ltr.control.y < 500, `expected control.y < 500, got ${ltr.control.y}`);
  assert.ok(Math.abs(ltr.control.y - (500 - 110)) < 1e-6);
  assert.ok(ltr.duration >= 0.55 && ltr.duration <= 1.2);

  const rtl = Flight.planFlight(t, s, 0);
  assert.ok(rtl.control.y < 500, `expected RTL control.y < 500, got ${rtl.control.y}`);
  assert.ok(Math.abs(rtl.control.y - ltr.control.y) < 1e-6);
});

test('pointAt, tiltAt, and scaleAt match Freefall Flight.swift math at start, mid, and end', () => {
  const s = { x: 100, y: 500 };
  const t = { x: 700, y: 500 };
  const f = Flight.planFlight(s, t, 10);

  const p0 = Flight.pointAt(f, 0);
  assert.deepEqual(p0, s);
  assert.equal(Flight.tiltAt(f, 0), 0);
  assert.equal(Flight.scaleAt(0), 1);

  const pMid = Flight.pointAt(f, 0.5);
  assert.ok(Math.abs(pMid.x - 400) < 1e-6);
  assert.ok(pMid.y < 500, `expected mid arc below y=500 (higher on screen), got ${pMid.y}`);
  assert.ok(Math.abs(pMid.y - 445) < 1e-6);
  assert.ok(Math.abs(Flight.scaleAt(0.5) - 1.12) < 1e-9);
  assert.ok(Math.abs(Flight.scaleAt(f, 0.5) - 1.12) < 1e-9);
  assert.ok(Math.abs(Flight.tiltAt(f, 0.5)) <= Flight.MAX_TILT);

  const pEnd = Flight.pointAt(f, 1);
  assert.ok(Math.abs(pEnd.x - 700) < 1e-6 && Math.abs(pEnd.y - 500) < 1e-6);
  assert.equal(Flight.tiltAt(f, 1), 0);
  assert.equal(Flight.scaleAt(1), 1);

  // Direct 4-argument form also works identically.
  const pDirect = Flight.pointAt(f.start, f.control, f.end, 0.5);
  assert.deepEqual(pDirect, pMid);
  assert.equal(Flight.tiltAt(f.start, f.control, f.end, 0.5), Flight.tiltAt(f, 0.5));
});

test('poseAt and trailAt match Freefall timeline semantics', () => {
  const f = Flight.planFlight([100, 500], [700, 500], 2.0);
  const midTime = f.startTime + f.duration * 0.5;
  const pose = Flight.poseAt(f, midTime);
  assert.ok(pose.point.y < 500);
  assert.ok(Math.abs(pose.scale - 1.12) < 1e-6);
  assert.ok(Math.abs(pose.tilt) <= Flight.MAX_TILT);

  const trail = Flight.trailAt(f, midTime);
  assert.ok(trail.length > 0 && trail.length <= Flight.TRAIL_SAMPLES);
  assert.ok(trail[0].size > trail[trail.length - 1].size || trail.length === 1);
  assert.equal(Flight.trailAt(f, f.startTime + f.duration + 0.05).length, 0);
});

test('tilt stays bounded and smoothly peaks mid-flight across diagonal paths', () => {
  const f = Flight.planFlight({ x: 800, y: 700 }, { x: 120, y: 180 }, 0);
  for (let i = 0; i <= 20; i++) {
    const u = i / 20;
    const tilt = Flight.tiltAt(f, u);
    const scale = Flight.scaleAt(u);
    assert.ok(Math.abs(tilt) <= Flight.MAX_TILT + 1e-9);
    assert.ok(scale >= 1 && scale <= 1.12 + 1e-9);
  }
});

test('flight.js exposes window.PipFlight when loaded in a browser global context', () => {
  const src = fs.readFileSync(path.resolve(__dirname, '../frontend/renderer/companion/flight.js'), 'utf8');
  const win = {};
  win.window = win;
  vm.runInNewContext(src, win);
  assert.equal(typeof win.PipFlight?.arcLift, 'function');
  assert.equal(typeof win.PipFlight?.flightDuration, 'function');
  assert.equal(typeof win.PipFlight?.pointAt, 'function');
  assert.equal(typeof win.PipFlight?.tiltAt, 'function');
  assert.equal(typeof win.PipFlight?.scaleAt, 'function');
});
