// Ported from Freefall (MIT, Copyright (c) 2026 Freefall contributors): UI/Flight.swift + UI/Theme.swift.
(function (root, factory) {
  const api = factory();
  if (typeof module === 'object' && module.exports) module.exports = api;
  else root.PipFlight = api;
})(typeof window !== 'undefined' ? window : globalThis, function () {
  'use strict';

  const MAX_TILT = 40;
  const TRAIL_SAMPLES = 12;
  const TRAIL_STEP = 0.022;
  const REST_ANGLE_DEG = 135;
  const SPEED_FACTORS = Object.freeze({ slow: 0.65, normal: 1, fast: 1.6 });

  function clamp01(value) {
    if (!Number.isFinite(value)) return 0;
    return value <= 0 ? 0 : value >= 1 ? 1 : value;
  }

  function toPoint(pt) {
    if (Array.isArray(pt)) {
      return { x: Number(pt[0]) || 0, y: Number(pt[1]) || 0 };
    }
    if (pt && typeof pt === 'object') {
      return { x: Number(pt.x) || 0, y: Number(pt.y) || 0 };
    }
    return { x: 0, y: 0 };
  }

  function speedFactor(speed) {
    if (typeof speed === 'number') {
      return Number.isFinite(speed) && speed > 0 ? speed : 1;
    }
    if (typeof speed === 'string' && Object.prototype.hasOwnProperty.call(SPEED_FACTORS, speed)) {
      return SPEED_FACTORS[speed];
    }
    return 1;
  }

  function arcLift(distance) {
    const d = Number.isFinite(distance) && distance > 0 ? distance : 0;
    return Math.min(d * 0.22, 110);
  }

  function flightDuration(distance, speed = 'normal') {
    const d = Number.isFinite(distance) && distance > 0 ? distance : 0;
    const base = Math.min(Math.max(d / 900, 0.55), 1.2);
    return base / speedFactor(speed);
  }

  function easeInOutCubic(u) {
    const x = clamp01(u);
    return x < 0.5 ? 4 * x * x * x : 1 - Math.pow(-2 * x + 2, 3) / 2;
  }

  function controlPoint(start, end) {
    const s = toPoint(start);
    const t = toPoint(end);
    const dx = t.x - s.x;
    const dy = t.y - s.y;
    const d = Math.max(0.001, Math.hypot(dx, dy));
    const midX = (s.x + t.x) * 0.5;
    const midY = (s.y + t.y) * 0.5;
    // Two unit normals of S->T; pick the one pointing up the screen (negative Y in top-down coords).
    let nx = -dy / d;
    let ny = dx / d;
    if (ny > 0 || (ny === 0 && nx > 0)) {
      nx = -nx;
      ny = -ny;
    }
    const lift = arcLift(d);
    return { x: midX + nx * lift, y: midY + ny * lift };
  }

  function planFlight(start, end, startTime = 0, speed = 'normal') {
    const s = toPoint(start);
    const t = toPoint(end);
    const d = Math.max(0.001, Math.hypot(t.x - s.x, t.y - s.y));
    return {
      start: s,
      control: controlPoint(s, t),
      end: t,
      duration: flightDuration(d, speed),
      startTime: Number.isFinite(startTime) ? startTime : 0,
    };
  }

  function resolveTriplet(flightOrStart, maybeControlOrU, maybeEnd, maybeU) {
    if (maybeEnd !== undefined) {
      return {
        s: toPoint(flightOrStart),
        c: toPoint(maybeControlOrU),
        t: toPoint(maybeEnd),
        u: clamp01(maybeU),
      };
    }
    const f = flightOrStart || {};
    const s = toPoint(f.start);
    const t = toPoint(f.end);
    const c = f.control ? toPoint(f.control) : controlPoint(s, t);
    return { s, c, t, u: clamp01(maybeControlOrU) };
  }

  function bezierPoint(start, control, end, e) {
    const s = toPoint(start);
    const c = toPoint(control);
    const t = toPoint(end);
    const k = clamp01(e);
    const a = (1 - k) * (1 - k);
    const b = 2 * (1 - k) * k;
    const d = k * k;
    return {
      x: a * s.x + b * c.x + d * t.x,
      y: a * s.y + b * c.y + d * t.y,
    };
  }

  function bezierTangent(start, control, end, e) {
    const s = toPoint(start);
    const c = toPoint(control);
    const t = toPoint(end);
    const k = clamp01(e);
    const m0 = 2 * (1 - k);
    const m1 = 2 * k;
    return {
      x: m0 * (c.x - s.x) + m1 * (t.x - c.x),
      y: m0 * (c.y - s.y) + m1 * (t.y - c.y),
    };
  }

  function pointAt(flightOrStart, uOrControl, maybeEnd, maybeU) {
    const { s, c, t, u } = resolveTriplet(flightOrStart, uOrControl, maybeEnd, maybeU);
    return bezierPoint(s, c, t, easeInOutCubic(u));
  }

  function tiltAt(flightOrStart, uOrControl, maybeEnd, maybeU, restAngleDeg = REST_ANGLE_DEG, maxTilt = MAX_TILT) {
    const { s, c, t, u } = resolveTriplet(flightOrStart, uOrControl, maybeEnd, maybeU);
    if (u <= 0 || u >= 1) return 0;
    const e = easeInOutCubic(u);
    const tan = bezierTangent(s, c, t, e);
    if (tan.x === 0 && tan.y === 0) return 0;
    let angle = Math.atan2(tan.y, tan.x) * (180 / Math.PI) + restAngleDeg;
    while (angle > 180) angle -= 360;
    while (angle < -180) angle += 360;
    const w = Math.sin(Math.PI * u);
    const cap = Number.isFinite(maxTilt) && maxTilt >= 0 ? maxTilt : MAX_TILT;
    return Math.max(-cap, Math.min(cap, angle * w));
  }

  function scaleAt(uOrFlight, maybeU) {
    const raw = (uOrFlight && typeof uOrFlight === 'object') ? maybeU : uOrFlight;
    const u = clamp01(raw);
    if (u <= 0 || u >= 1) return 1;
    return 1 + 0.12 * Math.sin(Math.PI * u);
  }

  function progressAt(flight, time) {
    if (!flight || !Number.isFinite(flight.duration) || flight.duration <= 0) return 1;
    const start = Number.isFinite(flight.startTime) ? flight.startTime : 0;
    return clamp01((time - start) / flight.duration);
  }

  function finishedAt(flight, time) {
    if (!flight) return true;
    const start = Number.isFinite(flight.startTime) ? flight.startTime : 0;
    const dur = Number.isFinite(flight.duration) ? flight.duration : 0;
    return time >= start + dur;
  }

  function poseAt(flight, time) {
    const u = progressAt(flight, time);
    return {
      point: pointAt(flight, u),
      tilt: tiltAt(flight, u),
      scale: scaleAt(u),
    };
  }

  function trailAt(flight, time) {
    if (finishedAt(flight, time)) return [];
    const start = Number.isFinite(flight.startTime) ? flight.startTime : 0;
    const out = [];
    for (let i = 1; i <= TRAIL_SAMPLES; i++) {
      const sampleTime = time - i * TRAIL_STEP;
      if (sampleTime <= start) break;
      const k = (i - 1) / (TRAIL_SAMPLES - 1);
      out.push({
        point: pointAt(flight, progressAt(flight, sampleTime)),
        size: 7 - 6 * k,
        alpha: 0.45 * (1 - k),
      });
    }
    return out;
  }

  return {
    MAX_TILT,
    TRAIL_SAMPLES,
    TRAIL_STEP,
    SPEED_FACTORS,
    arcLift,
    flightDuration,
    easeInOutCubic,
    controlPoint,
    planFlight,
    plan: planFlight,
    bezierPoint,
    bezierTangent,
    pointAt,
    tiltAt,
    scaleAt,
    progressAt,
    finishedAt,
    poseAt,
    trailAt,
  };
});
