(function (root, factory) {
  const api = factory();
  if (typeof module === 'object' && module.exports) module.exports = api;
  else root.PipBlob = api;
})(typeof window !== 'undefined' ? window : globalThis, function () {
  'use strict';

  const TAU = Math.PI * 2;
  const SAMPLES = 64;
  const lerp = (a, b, t) => a + (b - a) * t;
  const clamp = (v, lo = 0, hi = 1) => (v < lo ? lo : v > hi ? hi : v);
  const r2 = (v) => Math.round(v * 100) / 100;
  const hexToRgb = (h) => { h = String(h).replace('#', ''); if (h.length === 3) h = h.split('').map((c) => c + c).join(''); const n = parseInt(h, 16); return [(n >> 16) & 255, (n >> 8) & 255, n & 255]; };
  const luminance = (hex) => {
    const c = hexToRgb(hex).map((v) => { v /= 255; return v <= 0.03928 ? v / 12.92 : Math.pow((v + 0.055) / 1.055, 2.4); });
    return 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
  };
  // Light eyes on dark ink, dark eyes once the ink is too light to reach 3:1 against them.
  const eyeFor = (ink) => {
    const a = luminance(ink);
    const b = luminance('#f9f9f9');
    return (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05) >= 3 ? '#f9f9f9' : '#0a0b10';
  };
  const easeInOut = (t) => (t < 0.5 ? 4 * t * t * t : 1 - Math.pow(-2 * t + 2, 3) / 2);

  const ANGLES = Array.from({ length: SAMPLES }, (_, i) => (i / SAMPLES) * TAU);
  const COS = ANGLES.map(Math.cos);
  const SIN = ANGLES.map(Math.sin);

  function loopNoise(t, period, seed) {
    const p = (t / period) * TAU;
    return 0.55 * Math.sin(p + seed) + 0.3 * Math.sin(2 * p + seed * 1.7 + 1.1) + 0.15 * Math.sin(3 * p + seed * 2.3 + 2.4);
  }
  function createRng(seed) {
    let a = seed >>> 0;
    return () => {
      a = (a + 0x6d2b79f5) >>> 0;
      let t = Math.imul(a ^ (a >>> 15), 1 | a);
      t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
      return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
    };
  }

  function normalize(radii, max) {
    const peak = Math.max.apply(null, radii);
    if (peak <= 0) return radii;
    const k = max / peak;
    return radii.map((r) => r * k);
  }

  function superellipseProfile(n, sx = 1, sy = 1) {
    return ANGLES.map((_, i) => {
      const c = Math.pow(Math.abs(COS[i] / sx), n);
      const s = Math.pow(Math.abs(SIN[i] / sy), n);
      return Math.pow(c + s, -1 / n);
    });
  }

  function profileFromPolygon(poly, cx, cy) {
    const radii = new Array(SAMPLES).fill(0);
    const n = poly.length;
    for (let k = 0; k < SAMPLES; k++) {
      const dx = COS[k];
      const dy = SIN[k];
      let best = 0;
      for (let i = 0; i < n; i++) {
        const a = poly[i];
        const b = poly[(i + 1) % n];
        const ex = b.x - a.x;
        const ey = b.y - a.y;
        const den = dx * ey - dy * ex;
        if (Math.abs(den) < 1e-9) continue;
        const px = a.x - cx;
        const py = a.y - cy;
        const t = (px * ey - py * ex) / den;
        const u = (px * dy - py * dx) / den;
        if (t > best && u >= 0 && u <= 1) best = t;
      }
      radii[k] = best;
    }
    return radii;
  }

  function hullOfCircles(x1, y1, r1, x2, y2, r2v, steps = 96) {
    const dx = x2 - x1;
    const dy = y2 - y1;
    const dist = Math.hypot(dx, dy) || 1e-6;
    const base = Math.atan2(dy, dx);
    const spread = Math.acos(Math.max(-1, Math.min(1, (r1 - r2v) / dist)));
    const pts = [];
    for (let i = 0; i <= steps / 2; i++) {
      const a = base + spread + ((TAU - 2 * spread) * i) / (steps / 2);
      pts.push({ x: x1 + Math.cos(a) * r1, y: y1 + Math.sin(a) * r1 });
    }
    for (let i = 0; i <= steps / 2; i++) {
      const a = base - spread + (2 * spread * i) / (steps / 2);
      pts.push({ x: x2 + Math.cos(a) * r2v, y: y2 + Math.sin(a) * r2v });
    }
    return pts;
  }

  function roundedPolygon(verts, rc, arcSteps = 10) {
    const n = verts.length;
    const out = [];
    const normal = (a, b) => {
      const dx = b.x - a.x;
      const dy = b.y - a.y;
      const len = Math.hypot(dx, dy) || 1;
      return Math.atan2(-dx / len, dy / len);
    };
    for (let i = 0; i < n; i++) {
      const prev = verts[(i - 1 + n) % n];
      const cur = verts[i];
      const next = verts[(i + 1) % n];
      const a0 = normal(prev, cur);
      const a1 = normal(cur, next);
      let d = a1 - a0;
      while (d > Math.PI) d -= TAU;
      while (d < -Math.PI) d += TAU;
      for (let k = 0; k <= arcSteps; k++) {
        const a = a0 + (d * k) / arcSteps;
        out.push({ x: cur.x + Math.cos(a) * rc, y: cur.y + Math.sin(a) * rc });
      }
    }
    return out;
  }

  function regularPolygonProfile(sides, radius, rc, rotationDeg = 0) {
    const rot = (rotationDeg * Math.PI) / 180;
    const verts = Array.from({ length: sides }, (_, i) => {
      const a = rot + (i / sides) * TAU;
      return { x: Math.cos(a) * (radius - rc), y: Math.sin(a) * (radius - rc) };
    });
    return profileFromPolygon(roundedPolygon(verts, rc), 0, 0);
  }

  function unionOfCirclesProfile(circles) {
    const out = new Array(SAMPLES).fill(0);
    for (let i = 0; i < SAMPLES; i++) {
      const dx = COS[i];
      const dy = SIN[i];
      let best = 0;
      for (const c of circles) {
        const b = dx * c.x + dy * c.y;
        const disc = b * b - (c.x * c.x + c.y * c.y - c.r * c.r);
        if (disc < 0) continue;
        const t = b + Math.sqrt(disc);
        if (t > best) best = t;
      }
      out[i] = best;
    }
    return out;
  }

  function radiusAtAngle(radii, angle) {
    const n = radii.length;
    const t = ((((angle / TAU) % 1) + 1) % 1) * n;
    const i = Math.floor(t);
    return lerp(radii[i % n], radii[(i + 1) % n], t - i);
  }

  function capsulePath(w, h) {
    const hw = Math.max(w, 0.01) / 2;
    const hh = Math.max(h, 0.01) / 2;
    const r = Math.min(hw, hh);
    return (
      `M${r2(-hw)} ${r2(-hh + r)}` +
      `A${r2(r)} ${r2(r)} 0 0 1 ${r2(-hw + r)} ${r2(-hh)}` +
      `L${r2(hw - r)} ${r2(-hh)}` +
      `A${r2(r)} ${r2(r)} 0 0 1 ${r2(hw)} ${r2(-hh + r)}` +
      `L${r2(hw)} ${r2(hh - r)}` +
      `A${r2(r)} ${r2(r)} 0 0 1 ${r2(hw - r)} ${r2(hh)}` +
      `L${r2(-hw + r)} ${r2(hh)}` +
      `A${r2(r)} ${r2(r)} 0 0 1 ${r2(-hw)} ${r2(hh - r)}Z`
    );
  }

  function closedPath(pts, tension = 1 / 6) {
    const n = pts.length;
    if (n < 3) return '';
    let d = `M${r2(pts[0].x)} ${r2(pts[0].y)}`;
    for (let i = 0; i < n; i++) {
      const p0 = pts[(i - 1 + n) % n];
      const p1 = pts[i];
      const p2 = pts[(i + 1) % n];
      const p3 = pts[(i + 2) % n];
      const c1x = p1.x + (p2.x - p0.x) * tension;
      const c1y = p1.y + (p2.y - p0.y) * tension;
      const c2x = p2.x - (p3.x - p1.x) * tension;
      const c2y = p2.y - (p3.y - p1.y) * tension;
      d += `C${r2(c1x)} ${r2(c1y)} ${r2(c2x)} ${r2(c2y)} ${r2(p2.x)} ${r2(p2.y)}`;
    }
    return d + 'Z';
  }

  function toPoints(radii, scale) {
    const out = new Array(SAMPLES);
    for (let i = 0; i < SAMPLES; i++) {
      out[i] = { x: radii[i] * COS[i] * scale, y: radii[i] * SIN[i] * scale };
    }
    return out;
  }

  const pebble = normalize(ANGLES.map((a) => 1 + 0.075 * Math.cos(2 * a + 0.5) + 0.035 * Math.cos(3 * a + 2.1)), 1.02);
  const cloud = normalize(
    unionOfCirclesProfile([
      { x: -0.44, y: 0.2, r: 0.54 },
      { x: 0.46, y: 0.2, r: 0.5 },
      { x: 0.02, y: 0.3, r: 0.6 },
      { x: -0.24, y: -0.3, r: 0.48 },
      { x: 0.3, y: -0.24, r: 0.44 }
    ]),
    1.02
  );
  const droplet = normalize(profileFromPolygon(hullOfCircles(0, 0.28, 0.66, 0, -0.96, 0.05), 0, 0), 1.04);
  const capsule = profileFromPolygon(hullOfCircles(-0.42, 0, 0.62, 0.42, 0, 0.62), 0, 0);

  const SHAPES = [
    { id: 'circle', radii: new Array(SAMPLES).fill(1) },
    { id: 'pebble', radii: pebble },
    { id: 'squircle', radii: normalize(superellipseProfile(4.2), 1.15) },
    { id: 'capsule', radii: capsule },
    { id: 'triangle', radii: regularPolygonProfile(3, 1.12, 0.34, -90) },
    { id: 'hexagon', radii: regularPolygonProfile(6, 1.04, 0.26, 0) },
    { id: 'cloud', radii: cloud },
    { id: 'droplet', radii: droplet }
  ];
  const SHAPE_BY_ID = new Map(SHAPES.map((s) => [s.id, s]));

  const EYE_SPLIT = 15.46;
  const EYE_W = 0.186;
  const EYE_H = 0.412;
  const REST_GAZE = { yaw: 28.49, pitch: 28.62, roll: -13 };
  const deg = (d) => (d * Math.PI) / 180;

  function spin(u, v, angle) {
    const c = Math.cos(angle);
    const s = Math.sin(angle);
    return [
      [u[0] * c + v[0] * s, u[1] * c + v[1] * s, u[2] * c + v[2] * s],
      [v[0] * c - u[0] * s, v[1] * c - u[1] * s, v[2] * c - u[2] * s]
    ];
  }

  function eyePoses(gaze, scale, split) {
    let f = [0, 0, 1];
    let right = [1, 0, 0];
    let down = [0, 1, 0];
    [f, right] = spin(f, right, deg(gaze.yaw));
    [down, f] = spin(down, f, deg(gaze.pitch));
    [right, down] = spin(right, down, deg(gaze.roll));
    const build = (side) => {
      const [ef, er] = spin(f, right, deg(split * side));
      return { x: ef[0] * scale, y: ef[1] * scale, a: er[0], b: er[1], c: down[0], d: down[1], depth: ef[2] };
    };
    return [build(-1), build(1)];
  }

  const blinkScale = (lid) => 0.06 + 0.94 * clamp(lid);

  const BLINK_RNG = createRng(0x5eed);
  const BLINKS = (() => {
    const out = [];
    let t = 1.4;
    while (t < 900) {
      out.push(t);
      t += 1.9 + BLINK_RNG() * 2.7;
      if (BLINK_RNG() < 0.18) {
        out.push(t);
        t += 0.24;
      }
    }
    return out;
  })();

  function blinkLid(t) {
    for (let i = 0; i < BLINKS.length; i++) {
      const start = BLINKS[i];
      if (t < start) break;
      const k = (t - start) / 0.18;
      if (k >= 0 && k <= 1) return k < 0.45 ? 1 - k / 0.45 : (k - 0.45) / 0.55;
    }
    return 1;
  }

  function liveliness(t) {
    return {
      dYaw: loopNoise(t, 11.3, 0.4) * 5.5 + loopNoise(t, 3.7, 2.1) * 1.6,
      dPitch: loopNoise(t, 9.1, 1.3) * 4.2 + loopNoise(t, 4.3, 0.7) * 1.3,
      dRoll: loopNoise(t, 13.7, 3.2) * 2.2,
      lid: blinkLid(t),
      driftX: loopNoise(t, 7.9, 1.9) * 0.006,
      driftY: loopNoise(t, 5.3, 0.3) * 0.007,
      breath: 1 + Math.sin((t / 3.4) * TAU) * 0.005
    };
  }

  const eye = (w, h, tilt = 0, open = 1) => ({ w, h, tilt, open });
  const pair = (w, h, tilt = 0, open = 1) => [eye(w, h, tilt, open), eye(w, h, -tilt, open)];

  const EXPRESSIONS = {
    neutral: { gaze: { ...REST_GAZE }, split: EYE_SPLIT, eyes: [eye(EYE_W, EYE_H), eye(EYE_W, EYE_H)] },
    attentive: { gaze: { yaw: 4, pitch: 5, roll: -4 }, split: 16, eyes: pair(0.21, 0.44) },
    surprised: { gaze: { yaw: 3, pitch: -3, roll: 0 }, split: 19, eyes: pair(0.45, 0.47) },
    excited: { gaze: { yaw: 6, pitch: -14, roll: 0 }, split: 19.5, eyes: pair(0.4, 0.56, -10) },
    happy: { gaze: { yaw: 5, pitch: 9, roll: 0 }, split: 17, eyes: pair(0.27, 0.17, 14) },
    laughing: { gaze: { yaw: 4, pitch: 14, roll: 0 }, split: 18, eyes: pair(0.34, 0.13, 20) },
    angry: { gaze: { yaw: 3, pitch: 7, roll: 0 }, split: 17, eyes: pair(0.34, 0.15, 30) },
    sad: { gaze: { yaw: 3, pitch: -13, roll: 0 }, split: 16, eyes: pair(0.22, 0.4, -28) },
    frightened: { gaze: { yaw: 2, pitch: -20, roll: 0 }, split: 20.5, eyes: pair(0.4, 0.6) },
    suspicious: { gaze: { yaw: 12, pitch: 6, roll: -6 }, split: 16, eyes: [eye(0.21, 0.4), eye(0.22, 0.15)] },
    confused: { gaze: { yaw: -14, pitch: 3, roll: 8 }, split: 16.5, eyes: [eye(0.2, 0.44, -18), eye(0.28, 0.17, 14)] },
    curious: { gaze: { yaw: 16, pitch: -9, roll: -15 }, split: 16.5, eyes: [eye(0.24, 0.46, -8), eye(0.2, 0.38, -8)] },
    proud: { gaze: { yaw: 5, pitch: 17, roll: 0 }, split: 17, eyes: pair(0.3, 0.15, 18) },
    shy: { gaze: { yaw: -19, pitch: -14, roll: -7 }, split: 14, eyes: pair(0.17, 0.3) },
    sleepy: { gaze: { yaw: 6, pitch: -9, roll: -3 }, split: 16, eyes: pair(0.2, 0.42, 0, 0.42) },
    blaze: { gaze: { yaw: 6, pitch: -12, roll: 0 }, split: 18.5, eyes: pair(0.36, 0.5, -12) }
  };
  const EXPRESSION_NAMES = Object.keys(EXPRESSIONS);

  function blendGaze(a, b, t) {
    return { yaw: lerp(a.yaw, b.yaw, t), pitch: lerp(a.pitch, b.pitch, t), roll: lerp(a.roll, b.roll, t) };
  }
  function blendEye(a, b, t) {
    return { w: lerp(a.w, b.w, t), h: lerp(a.h, b.h, t), tilt: lerp(a.tilt, b.tilt, t), open: lerp(a.open, b.open, t) };
  }
  function blendExpression(a, b, t) {
    return {
      gaze: blendGaze(a.gaze, b.gaze, t),
      split: lerp(a.split, b.split, t),
      eyes: [blendEye(a.eyes[0], b.eyes[0], t), blendEye(a.eyes[1], b.eyes[1], t)]
    };
  }

  const R = 100;
  const VB = 118;
  const SVGNS = 'http://www.w3.org/2000/svg';

  function el(name, attrs) {
    const node = document.createElementNS(SVGNS, name);
    for (const k in attrs) node.setAttribute(k, attrs[k]);
    return node;
  }

  function createBlob(container, opts = {}) {
    const motionPreference = window.matchMedia?.('(prefers-reduced-motion: reduce)') || { matches: false, addEventListener() {} };
    let ink = opts.ink || '#4c8dff';
    const fixedPaper = Boolean(opts.paper);
    const paper = opts.paper || eyeFor(ink);
    const size = opts.size || 220;
    const shapeHold = opts.shapeHoldMs != null ? opts.shapeHoldMs / 1000 : 2.6;
    const morphTime = opts.morphMs != null ? opts.morphMs / 1000 : 1.1;
    const exprTime = opts.exprMs != null ? opts.exprMs / 1000 : 0.35;
    const autoShapes = opts.autoShapes !== false;
    const follow = Boolean(opts.follow);

    const uid = 'pb' + Math.random().toString(36).slice(2, 8);
    const svgAttrs = { width: size, height: size, viewBox: `${-VB} ${-VB} ${VB * 2} ${VB * 2}`, 'aria-hidden': 'true', focusable: 'false' };
    if (opts.ariaLabel) { svgAttrs.role = 'img'; svgAttrs['aria-label'] = opts.ariaLabel; delete svgAttrs['aria-hidden']; }
    const svg = el('svg', svgAttrs);
    svg.style.overflow = 'visible';
    const defs = el('defs', {});
    const clip = el('clipPath', { id: uid, clipPathUnits: 'userSpaceOnUse' });
    const clipPathEl = el('path', {});
    clip.appendChild(clipPathEl);
    defs.appendChild(clip);
    const body = el('path', { fill: ink });
    const eyeGroup = el('g', { 'clip-path': `url(#${uid})`, fill: paper });
    const eyeEls = [el('path', {}), el('path', {})];
    eyeEls.forEach((e) => eyeGroup.appendChild(e));
    svg.appendChild(defs);
    svg.appendChild(body);
    svg.appendChild(eyeGroup);
    container.appendChild(svg);

    let fromShape = SHAPE_BY_ID.get(opts.shape) || SHAPES[0];
    let toShape = fromShape;
    let shapeIndex = SHAPES.indexOf(fromShape);
    let morphStart = -morphTime;
    let holdUntil = shapeHold;

    let exprFrom = EXPRESSIONS[opts.expression] || EXPRESSIONS.neutral;
    let exprTo = exprFrom;
    let exprStart = -exprTime;

    const curRadii = fromShape.radii.slice();
    let pointer = null;
    let clock = 0;
    let last = 0;
    let raf = 0;
    let running = opts.running !== false;
    const looping = () => running && !motionPreference.matches;

    function setExpression(name) {
      const next = EXPRESSIONS[name];
      if (!next || next === exprTo) return;
      exprFrom = sampleExpression();
      exprTo = next;
      exprStart = clock;
      if (motionPreference.matches) frame();
    }
    function sampleExpression() {
      if (motionPreference.matches) return exprTo;
      const t = clamp((clock - exprStart) / exprTime);
      return blendExpression(exprFrom, exprTo, easeInOut(t));
    }
    function setShape(id) {
      const s = SHAPE_BY_ID.get(id);
      if (!s || s === toShape) return;
      fromShape = { radii: curRadii.slice() };
      toShape = s;
      shapeIndex = SHAPES.indexOf(s);
      morphStart = clock;
      holdUntil = Infinity;
      if (motionPreference.matches) { curRadii.splice(0, curRadii.length, ...s.radii); frame(); }
    }

    function frame() {
      const mt = motionPreference.matches ? 1 : clamp((clock - morphStart) / morphTime);
      const me = easeInOut(mt);
      for (let i = 0; i < SAMPLES; i++) curRadii[i] = lerp(fromShape.radii[i], toShape.radii[i], me);

      if (autoShapes && !motionPreference.matches && mt >= 1 && clock >= holdUntil) {
        fromShape = { radii: curRadii.slice() };
        shapeIndex = (shapeIndex + 1) % SHAPES.length;
        toShape = SHAPES[shapeIndex];
        morphStart = clock;
        holdUntil = Infinity;
      } else if (autoShapes && !motionPreference.matches && mt >= 1 && holdUntil === Infinity) {
        holdUntil = clock + shapeHold;
      }

      const life = motionPreference.matches
        ? { dYaw: 0, dPitch: 0, dRoll: 0, lid: 1, driftX: 0, driftY: 0, breath: 1 }
        : liveliness(clock);
      const exprNow = sampleExpression();
      const gaze = {
        yaw: exprNow.gaze.yaw + life.dYaw,
        pitch: exprNow.gaze.pitch + life.dPitch,
        roll: exprNow.gaze.roll + life.dRoll
      };
      if (follow && pointer) {
        gaze.yaw += pointer.x * 22;
        gaze.pitch += -pointer.y * 18;
      }

      const offX = life.driftX;
      const offY = life.driftY;
      const pts = toPoints(curRadii, R);
      for (let i = 0; i < SAMPLES; i++) {
        pts[i].x += offX * R;
        pts[i].y = pts[i].y * life.breath + offY * R;
      }
      const bodyPath = closedPath(pts);
      body.setAttribute('d', bodyPath);
      clipPathEl.setAttribute('d', bodyPath);
      body.setAttribute('fill', ink);

      const poses = eyePoses(gaze, R, exprNow.split);
      for (let i = 0; i < 2; i++) {
        const e = poses[i];
        const node = eyeEls[i];
        if (e.depth <= 0.02) {
          node.setAttribute('opacity', '0');
          continue;
        }
        const cfg = exprNow.eyes[i];
        const fit = radiusAtAngle(curRadii, Math.atan2(e.y, e.x));
        const phi = deg(cfg.tilt || 0);
        const cp = Math.cos(phi);
        const sp = Math.sin(phi);
        const ax = e.a * cp + e.c * sp;
        const ay = e.b * cp + e.d * sp;
        const cx2 = -e.a * sp + e.c * cp;
        const cy2 = -e.b * sp + e.d * cp;
        const k = blinkScale(Math.min(life.lid, cfg.open));
        node.setAttribute('d', capsulePath(cfg.w * R, cfg.h * R));
        node.setAttribute('transform', `matrix(${r2(ax)},${r2(ay * k)},${r2(cx2)},${r2(cy2 * k)},${r2(e.x * fit + offX * R)},${r2(e.y * fit + offY * R)})`);
        node.setAttribute('opacity', r2(clamp(e.depth / 0.12)));
      }
    }

    function tick(ms) {
      if (looping()) raf = requestAnimationFrame(tick);
      const dt = last ? Math.min((ms - last) / 1000, 0.064) : 0;
      last = ms;
      clock += dt;
      frame();
    }

    function onMove(ev) {
      const box = svg.getBoundingClientRect();
      if (!box.width) return;
      pointer = {
        x: clamp((ev.clientX - (box.left + box.width / 2)) / (window.innerWidth / 2), -1, 1),
        y: clamp((ev.clientY - (box.top + box.height / 2)) / (window.innerHeight / 2), -1, 1)
      };
    }
    if (follow) window.addEventListener('pointermove', onMove);

    function restart() {
      cancelAnimationFrame(raf);
      raf = 0;
      last = 0;
      if (looping()) raf = requestAnimationFrame(tick);
      else frame();
    }

    frame();
    if (looping()) raf = requestAnimationFrame(tick);
    motionPreference.addEventListener?.('change', restart);

    return {
      svg,
      setExpression,
      setShape,
      shapes: SHAPES.map((s) => s.id),
      expressions: EXPRESSION_NAMES,
      setColors(nextInk, nextPaper) {
        if (nextInk) {
          ink = nextInk;
          body.setAttribute('fill', ink);
          if (!nextPaper && !fixedPaper) eyeGroup.setAttribute('fill', eyeFor(ink));
        }
        if (nextPaper) eyeGroup.setAttribute('fill', nextPaper);
      },
      setRunning(on) {
        if (running === Boolean(on)) return;
        running = Boolean(on);
        restart();
      },
      destroy() {
        running = false;
        motionPreference.removeEventListener?.('change', restart);
        cancelAnimationFrame(raf);
        if (follow) window.removeEventListener('pointermove', onMove);
        if (svg.parentNode) svg.parentNode.removeChild(svg);
      }
    };
  }

  function mountMascot(imgEl, opts = {}) {
    if (!imgEl || !imgEl.parentNode) return null;
    const size = opts.size || imgEl.clientWidth || parseInt(imgEl.getAttribute('width') || '', 10) ||
      Math.round(parseFloat((imgEl.ownerDocument.defaultView || window).getComputedStyle(imgEl).width) || 0) || 46;
    const blob = createBlob(imgEl.parentNode, {
      size,
      ink: opts.ink,
      paper: opts.paper,
      autoShapes: opts.autoShapes !== false,
      expression: opts.expression,
      shapeHoldMs: opts.shapeHoldMs,
      morphMs: opts.morphMs,
      follow: opts.follow,
      running: false
    });
    const svg = blob.svg;
    svg.style.width = size + 'px';
    svg.style.height = size + 'px';
    svg.style.flex = '0 0 auto';
    svg.style.display = 'none';
    if (opts.shadow !== false) svg.style.filter = 'drop-shadow(0 4px 10px rgba(0,0,0,.45))';
    imgEl.parentNode.insertBefore(svg, imgEl);

    function apply(art) {
      if (!art) return;
      if (art.anim && art.src) {
        if (imgEl.getAttribute('src') !== art.src) imgEl.src = art.src;
        imgEl.style.display = '';
        svg.style.display = 'none';
        blob.setRunning(false);
      } else {
        imgEl.style.display = 'none';
        svg.style.display = '';
        blob.setRunning(true);
        if (art.expression) blob.setExpression(art.expression);
      }
    }
    return { blob, svg, img: imgEl, apply, setExpression: blob.setExpression, setColors: blob.setColors, setShape: blob.setShape, destroy: blob.destroy };
  }

  return { createBlob, mountMascot, SHAPES, EXPRESSIONS, EXPRESSION_NAMES };
});
