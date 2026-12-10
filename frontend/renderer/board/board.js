'use strict';
const g = window.pip || {};
const canvas = document.getElementById('board');
const ctx = canvas.getContext('2d');
const penTip = document.getElementById('penTip');
const boardTitle = document.getElementById('boardTitle');
const closeBtn = document.getElementById('closeBoard');
const clearBtn = document.getElementById('clearBoard');
const boardStatus = document.getElementById('boardStatus');
const boardSummary = document.getElementById('boardSummary');
const DEFAULT_TITLE = 'how pip explains';
const reducedMotionQuery = window.matchMedia ? window.matchMedia('(prefers-reduced-motion: reduce)') : null;
const prefersReducedMotion = () => Boolean(reducedMotionQuery && reducedMotionQuery.matches);

function setStatus(message) {
  if (!boardStatus) return;
  boardStatus.textContent = message || '';
  boardStatus.hidden = !message;
}

let W = 0, H = 0, dpr = 1;
const FONT_FAMILY = '"Shantell Sans", "Comic Neue", "Patrick Hand", "Comic Sans MS", cursive, sans-serif';

const PALETTES = {
  blue:   { stroke: '#2563eb', fill: 'rgba(191, 219, 254, 0.48)', text: '#1e3a8a' },
  coral:  { stroke: '#b91c1c', fill: 'rgba(254, 202, 202, 0.52)', text: '#7f1d1d' },
  red:    { stroke: '#b91c1c', fill: 'rgba(254, 202, 202, 0.52)', text: '#7f1d1d' },
  peach:  { stroke: '#c2410c', fill: 'rgba(254, 215, 170, 0.50)', text: '#7c2d12' },
  purple: { stroke: '#7e22ce', fill: 'rgba(233, 213, 255, 0.65)', text: '#581c87' },
  orange: { stroke: '#c2410c', fill: 'rgba(254, 215, 170, 0.52)', text: '#7c2d12' },
  green:  { stroke: '#15803d', fill: 'rgba(187, 247, 208, 0.48)', text: '#14532d' },
  yellow: { stroke: '#854d0e', fill: 'rgba(254, 240, 138, 0.55)', text: '#713f12' },
  grey:   { stroke: '#4b5563', fill: 'rgba(229, 231, 235, 0.55)', text: '#374151' },
  dark:   { stroke: '#27272a', fill: 'rgba(228, 228, 231, 0.45)', text: '#18181b' }
};

function resolvePalette(colorKey, defaultKey = 'blue') {
  if (!colorKey) return PALETTES[defaultKey];
  const k = String(colorKey).toLowerCase();
  if (PALETTES[k]) return PALETTES[k];
  if (k.startsWith('#') || k.startsWith('rgb')) {
    return { stroke: k, fill: k.replace(')', ', 0.25)').replace('rgb', 'rgba'), text: '#18181b' };
  }
  return PALETTES[defaultKey];
}

function resize() {
  dpr = window.devicePixelRatio || 1;
  const rect = canvas.getBoundingClientRect();
  const fbW = Math.max(400, window.innerWidth || 820);
  const fbH = Math.max(300, (window.innerHeight || 560) - 52);
  const nextW = Math.max(100, Math.round(rect.width > 120 ? rect.width : fbW));
  const nextH = Math.max(100, Math.round(rect.height > 120 ? rect.height : fbH));
  const sizeChanged = nextW !== W || nextH !== H;
  W = nextW;
  H = nextH;
  canvas.width = Math.round(W * dpr);
  canvas.height = Math.round(H * dpr);
  ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
  if (sizeChanged && shapes.length) {
    for (let i = 0; i < shapes.length; i++) {
      const old = shapes[i];
      if (!old?._normCmd) continue;
      const rebuilt = buildShape(old._normCmd, old._idx ?? i);
      if (rebuilt) {
        rebuilt.start = old.start;
        rebuilt.drawDur = old.drawDur;
        rebuilt.holdUntil = old.holdUntil;
        rebuilt.fadeDur = old.fadeDur;
        rebuilt.say = old.say;
        rebuilt._normCmd = old._normCmd;
        rebuilt._idx = old._idx;
        shapes[i] = rebuilt;
      }
    }
  }
  canvasDirty = true;
  wake();
}
window.addEventListener('resize', resize);

const now = () => performance.now();
const P = (p) => [Number(p[0]) * W, Number(p[1]) * H];
const ease = (t) => { t = Math.max(0, Math.min(1, t)); return t * t * (3 - 2 * t); };

function buildPathGeo(pts) {
  const n = pts ? pts.length : 0;
  const cum = new Float64Array(Math.max(1, n));
  let totalLen = 0;
  for (let i = 1; i < n; i++) {
    totalLen += Math.hypot(pts[i][0] - pts[i - 1][0], pts[i][1] - pts[i - 1][1]);
    cum[i] = totalLen;
  }
  return { cum, totalLen };
}

function handLinePts(x1, y1, x2, y2, segments = 12) {
  const pts = [];
  const dx = x2 - x1, dy = y2 - y1;
  const len = Math.hypot(dx, dy) || 1;
  const nx = -dy / len, ny = dx / len;
  const amp = Math.min(1.4, Math.max(0.4, len * 0.006));
  for (let i = 0; i <= segments; i++) {
    const t = i / segments;
    const wave = Math.sin(t * Math.PI) * amp * (0.8 + 0.35 * Math.sin(t * 8.5));
    pts.push([x1 + dx * t + nx * wave, y1 + dy * t + ny * wave]);
  }
  return pts;
}

function handCurvePts(a, ctrl, b, segments = 20) {
  const pts = [];
  for (let i = 0; i <= segments; i++) {
    const t = i / segments;
    const mt = 1 - t;
    const x = mt * mt * a[0] + 2 * mt * t * ctrl[0] + t * t * b[0];
    const y = mt * mt * a[1] + 2 * mt * t * ctrl[1] + t * t * b[1];
    pts.push([x, y]);
  }
  return pts;
}

function handRectPts(x, y, w, h, r = 10) {
  const x0 = Math.min(x, x + w), y0 = Math.min(y, y + h);
  const ww = Math.abs(w), hh = Math.abs(h);
  const rr = Math.max(4, Math.min(r, ww / 3, hh / 3));
  const pts = [];

  pts.push(...handLinePts(x0 + rr, y0, x0 + ww - rr, y0, 8));

  for (let i = 1; i <= 4; i++) {
    const a = -Math.PI / 2 + (Math.PI / 2) * (i / 4);
    pts.push([x0 + ww - rr + Math.cos(a) * rr, y0 + rr + Math.sin(a) * rr]);
  }

  pts.push(...handLinePts(x0 + ww, y0 + rr, x0 + ww, y0 + hh - rr, 8));

  for (let i = 1; i <= 4; i++) {
    const a = (Math.PI / 2) * (i / 4);
    pts.push([x0 + ww - rr + Math.cos(a) * rr, y0 + hh - rr + Math.sin(a) * rr]);
  }

  pts.push(...handLinePts(x0 + ww - rr, y0 + hh, x0 + rr, y0 + hh, 8));

  for (let i = 1; i <= 4; i++) {
    const a = Math.PI / 2 + (Math.PI / 2) * (i / 4);
    pts.push([x0 + rr + Math.cos(a) * rr, y0 + hh - rr + Math.sin(a) * rr]);
  }

  pts.push(...handLinePts(x0, y0 + hh - rr, x0, y0 + rr, 8));

  for (let i = 1; i <= 4; i++) {
    const a = Math.PI + (Math.PI / 2) * (i / 4);
    pts.push([x0 + rr + Math.cos(a) * rr, y0 + rr + Math.sin(a) * rr]);
  }
  pts.push(pts[0]);
  return { pts, x0, y0, ww, hh, rr };
}

function handCirclePts(cx, cy, rx, ry = rx) {
  const pts = [];
  const n = 36;
  for (let i = 0; i <= n; i++) {
    const a = (i / n) * Math.PI * 2;
    const wobble = 1 + (Math.sin(a * 3) * 0.02);
    pts.push([cx + Math.cos(a) * rx * wobble, cy + Math.sin(a) * ry * wobble]);
  }
  return pts;
}

function handStarPts(cx, cy, outer, inner, points = 5) {
  const pts = [];
  const steps = points * 2;
  for (let i = 0; i <= steps; i++) {
    const a = -Math.PI / 2 + (i / steps) * Math.PI * 2;
    const r = i % 2 === 0 ? outer : inner;
    const wob = 1 + Math.sin(a * 2.3) * 0.015;
    pts.push([cx + Math.cos(a) * r * wob, cy + Math.sin(a) * r * wob]);
  }
  return pts;
}

const shapes = [];
let seq = 0, idleSent = true;

function buildShape(c, idx) {
  if (!c || typeof c !== 'object') return null;
  const op = String(c.op || '').toLowerCase();
  const palette = resolvePalette(c.color, idx % 2 === 0 ? 'blue' : 'coral');
  const finish = (obj) => {
    if (!obj) return null;
    if (Array.isArray(obj.pts)) obj.geo = buildPathGeo(obj.pts);
    obj._normCmd = c;
    obj._idx = idx;
    return obj;
  };

  if (op === 'arrow' || op === 'line') {
    if (!Array.isArray(c.from) || !Array.isArray(c.to)) return null;
    const a = P(c.from), b = P(c.to);
    const ctrl = Array.isArray(c._ctrl) ? P(c._ctrl) : null;
    const pts = ctrl ? handCurvePts(a, ctrl, b, 20) : handLinePts(a[0], a[1], b[0], b[1], 16);
    const tailRef = pts.length >= 3 ? pts[pts.length - 3] : a;
    const midPt = ctrl
      ? [0.25 * a[0] + 0.5 * ctrl[0] + 0.25 * b[0], 0.25 * a[1] + 0.5 * ctrl[1] + 0.25 * b[1]]
      : [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5];
    return finish({
      type: op, pts, a, b, tailRef, midPt, palette,
      label: c.label || c.text || '',
      lineWidth: op === 'arrow' ? 2.6 : 2.2
    });
  }

  if (op === 'box' || op === 'rect') {
    if (!Array.isArray(c.at) || !Array.isArray(c.size)) return null;
    const [x, y] = P(c.at), [w, h] = P(c.size);
    const boxMeta = handRectPts(x, y, w, h, 12);
    const baseLbl = String(c.label || c.text || '').trim();
    const subLbl = String(c.sub || '').trim();
    const combinedLbl = (subLbl && !baseLbl.toLowerCase().includes(subLbl.toLowerCase()))
      ? (baseLbl ? `${baseLbl}, ${subLbl}` : subLbl)
      : baseLbl;
    return finish({
      type: 'box',
      pts: boxMeta.pts,
      box: boxMeta,
      palette,
      label: combinedLbl,
      fill: c.fill !== false,
      lineWidth: 2.4
    });
  }

  if (op === 'circle' || op === 'node' || op === 'ring') {
    if (!Array.isArray(c.at)) return null;
    const [cx, cy] = P(c.at);
    const rad = Math.abs(Number(c.r) || 0.045) * Math.min(W, H);
    const pts = handCirclePts(cx, cy, rad, rad);
    return finish({
      type: 'circle',
      pts, cx, cy, rad,
      palette: resolvePalette(c.color, 'purple'),
      label: c.label || c.text || '',
      fill: op !== 'ring',
      lineWidth: 2.4
    });
  }

  if (op === 'highlight') {
    let a, b;
    if (Array.isArray(c.from) && Array.isArray(c.to)) {
      a = P(c.from); b = P(c.to);
    } else if (Array.isArray(c.at) && Array.isArray(c.size)) {
      const [x, y] = P(c.at), [w, h] = P(c.size);
      a = [x, y + h / 2]; b = [x + w, y + h / 2];
    } else {
      return null;
    }
    const pts = handLinePts(a[0], a[1], b[0], b[1], 12);
    return finish({
      type: 'highlight',
      pts, a, b,
      color: c.color || 'rgba(245, 180, 50, 0.35)',
      lineWidth: 18
    });
  }

  if (op === 'table' || op === 'matrix' || op === 'grid') {
    const [x, y] = P(c.at || [0.1, 0.15]), [w, h] = P(c.size || [0.8, 0.5]);
    let cells = Array.isArray(c.cells)
      ? c.cells.filter(Array.isArray).slice(0, 10).map((r) => r.slice(0, 10).map((v) => String(v == null ? '' : v).slice(0, 40)))
      : [];
    if (!cells.length) cells = [['']];
    const rows = cells.length, cols = cells.reduce((m, r) => Math.max(m, r.length), 1);
    const x0 = Math.min(x, x + w), y0 = Math.min(y, y + h), ww = Math.abs(w), hh = Math.abs(h);
    const lines = [handRectPts(x0, y0, ww, hh, 8).pts];
    const texts = [];

    for (let ci = 1; ci < cols; ci++) {
      const gx = x0 + ww * ci / cols;
      lines.push(handLinePts(gx, y0, gx, y0 + hh, 8));
    }
    for (let ri = 1; ri < rows; ri++) {
      const gy = y0 + hh * ri / rows;
      lines.push(handLinePts(x0, gy, x0 + ww, gy, 8));
    }
    for (let ri = 0; ri < rows; ri++) {
      for (let ci = 0; ci < cells[ri].length; ci++) {
        const txt = cells[ri][ci];
        if (txt) {
          texts.push({
            text: txt,
            cx: x0 + ww * (ci + 0.5) / cols,
            cy: y0 + hh * (ri + 0.5) / rows,
            maxW: ww / cols - 12
          });
        }
      }
    }
    const lineGeos = lines.map(buildPathGeo);
    return finish({ type: 'table', lines, lineGeos, texts, palette, lineWidth: 2.2 });
  }

  if (op === 'star' || op === 'badge') {
    if (!Array.isArray(c.at)) return null;
    const [cx, cy] = P(c.at);
    const rad = Math.abs(Number(c.r) || 0.05) * Math.min(W, H);
    const pts = handStarPts(cx, cy, rad, rad * 0.44, 5);
    return finish({
      type: 'star', pts, cx, cy, rad,
      palette: resolvePalette(c.color, 'yellow'),
      label: c.label || c.text || '',
      fill: c.fill !== false,
      lineWidth: 2.4
    });
  }

  if (op === 'check' || op === 'tick' || op === 'cross' || op === 'x') {
    if (!Array.isArray(c.at)) return null;
    const [cx, cy] = P(c.at);
    const sz = Math.abs(Number(c.r) || 0.03) * Math.min(W, H);
    const isCheck = op === 'check' || op === 'tick';
    const paths = isCheck
      ? [[...handLinePts(cx - sz, cy + sz * 0.1, cx - sz * 0.2, cy + sz * 0.75, 5), ...handLinePts(cx - sz * 0.2, cy + sz * 0.75, cx + sz, cy - sz * 0.7, 6)]]
      : [handLinePts(cx - sz, cy - sz, cx + sz, cy + sz, 6), handLinePts(cx + sz, cy - sz, cx - sz, cy + sz, 6)];
    const pathGeos = paths.map(buildPathGeo);
    return finish({
      type: 'strokes', paths, pathGeos,
      palette: resolvePalette(c.color, isCheck ? 'green' : 'coral'),
      lineWidth: 3.6
    });
  }

  if (op === 'callout' || op === 'bubble' || op === 'sticky') {
    if (!Array.isArray(c.at) || !Array.isArray(c.size)) return null;
    const [x, y] = P(c.at), [w, h] = P(c.size);
    const boxMeta = handRectPts(x, y, w, h, op === 'sticky' ? 6 : 14);
    const tailX = boxMeta.x0 + boxMeta.ww * 0.26;
    const tail = op === 'sticky' ? null
      : [[tailX, boxMeta.y0 + boxMeta.hh], [tailX - 7, boxMeta.y0 + boxMeta.hh + 17], [tailX + 15, boxMeta.y0 + boxMeta.hh]];
    return finish({
      type: 'callout', pts: boxMeta.pts, box: boxMeta, tail,
      palette: resolvePalette(c.color, op === 'sticky' ? 'yellow' : 'blue'),
      label: c.label || c.text || '',
      fill: c.fill !== false,
      lineWidth: 2.4
    });
  }

  if (op === 'text') {
    const [x, y] = P(c.at || [0.1, 0.1]);
    return finish({
      type: 'text',
      x, y,
      text: String(c.text || '').slice(0, 100),
      size: Number(c.size) || 20,
      palette: resolvePalette(c.color, 'dark')
    });
  }

  return null;
}

function normalizeDiagramCommands(rawCmds) {
  if (!Array.isArray(rawCmds) || !rawCmds.length) return [];
  const cmds = JSON.parse(JSON.stringify(rawCmds));

  let maxCoordVal = 0;
  for (const c of cmds) {
    if (!c || typeof c !== 'object') continue;
    const checkVal = (v) => {
      const n = typeof v === 'number' ? Math.abs(v) : parseFloat(v);
      if (!isNaN(n) && n > maxCoordVal) maxCoordVal = n;
    };
    if (c.from) { checkVal(c.from[0]); checkVal(c.from[1]); }
    if (c.to) { checkVal(c.to[0]); checkVal(c.to[1]); }
    if (c.at) { checkVal(c.at[0] ?? c.at.x); checkVal(c.at[1] ?? c.at.y); }
    if (c.size) { checkVal(c.size[0] ?? c.size.w ?? c.size.width); checkVal(c.size[1] ?? c.size.h ?? c.size.height); }
  }

  let coordScale = 1;
  if (maxCoordVal > 100) coordScale = 1 / 1000;
  else if (maxCoordVal > 1) coordScale = 1 / 100;

  const parsePt = (pt) => {
    if (!pt) return [0.5, 0.5];
    let x = 0, y = 0;
    if (Array.isArray(pt)) { x = Number(pt[0]); y = Number(pt[1]); }
    else if (typeof pt === 'object') { x = Number(pt.x ?? pt.left ?? 0); y = Number(pt.y ?? pt.top ?? 0); }
    if (isNaN(x)) x = 0.5; if (isNaN(y)) y = 0.5;
    return [x * coordScale, y * coordScale];
  };

  const parseSz = (sz) => {
    if (!sz) return [0.2, 0.1];
    let w = 0, h = 0;
    if (Array.isArray(sz)) { w = Number(sz[0]); h = Number(sz[1]); }
    else if (typeof sz === 'object') { w = Number(sz.w ?? sz.width ?? 0); h = Number(sz.h ?? sz.height ?? 0); }
    if (isNaN(w) || w <= 0) w = 0.2; if (isNaN(h) || h <= 0) h = 0.1;
    return [w * coordScale, h * coordScale];
  };

  for (const c of cmds) {
    if (!c || typeof c !== 'object') continue;
    const op = String(c.op || '').toLowerCase();
    if ((op === 'table' || op === 'matrix' || op === 'grid')) {
      if (!c.at) c.at = [0.10, 0.16];
      if (!c.size) c.size = [0.80, 0.54];
    }
    if (c.from) c.from = parsePt(c.from);
    if (c.to) c.to = parsePt(c.to);
    if (c.at) c.at = parsePt(c.at);
    if (c.size) c.size = parseSz(c.size);
    if (c.r != null) {
      let r = Number(c.r);
      if (isNaN(r) || r <= 0) r = 0.045;
      c.r = r * coordScale;
    }
  }

  const RECT_OPS = new Set(['box', 'rect', 'callout', 'bubble', 'sticky', 'table', 'matrix', 'grid']);
  const CIRCLE_OPS = new Set(['circle', 'node']);
  const TABLE_OPS = new Set(['table', 'matrix', 'grid']);

  const getBounds = (sh, pad = 0) => {
    if (!sh || typeof sh !== 'object') return null;
    const sop = String(sh.op || '').toLowerCase();
    if (RECT_OPS.has(sop) && sh.at && sh.size) {
      const x0 = Math.min(sh.at[0], sh.at[0] + sh.size[0]) - pad;
      const y0 = Math.min(sh.at[1], sh.at[1] + sh.size[1]) - pad;
      const w = Math.abs(sh.size[0]) + pad * 2;
      const h = Math.abs(sh.size[1]) + pad * 2;
      return { kind: 'rect', op: sop, x0, y0, x1: x0 + w, y1: y0 + h, cx: x0 + w * 0.5, cy: y0 + h * 0.5, w, h };
    }
    if (CIRCLE_OPS.has(sop) && sh.at) {
      const r = Math.abs(Number(sh.r) || 0.045) + pad;
      return { kind: 'circle', op: sop, x0: sh.at[0] - r, y0: sh.at[1] - r, x1: sh.at[0] + r, y1: sh.at[1] + r, cx: sh.at[0], cy: sh.at[1], r, w: r * 2, h: r * 2 };
    }
    return null;
  };

  const pointInBounds = (pt, b) => {
    if (!b) return false;
    if (b.kind === 'circle') return Math.hypot(pt[0] - b.cx, pt[1] - b.cy) <= b.r;
    return pt[0] >= b.x0 && pt[0] <= b.x1 && pt[1] >= b.y0 && pt[1] <= b.y1;
  };

  const distToBounds = (pt, b) => {
    if (!b) return Infinity;
    if (b.kind === 'circle') return Math.max(0, Math.hypot(pt[0] - b.cx, pt[1] - b.cy) - b.r);
    const dx = pt[0] < b.x0 ? b.x0 - pt[0] : pt[0] > b.x1 ? pt[0] - b.x1 : 0;
    const dy = pt[1] < b.y0 ? b.y0 - pt[1] : pt[1] > b.y1 ? pt[1] - b.y1 : 0;
    return Math.hypot(dx, dy);
  };

  const findAnchor = (pt) => {
    let bestIdx = -1, bestScore = Infinity;
    for (let i = 0; i < cmds.length; i++) {
      const b = getBounds(cmds[i], 0);
      if (!b) continue;
      const d = distToBounds(pt, b);
      if (d <= 0.042) {
        const centerDist = Math.hypot(pt[0] - b.cx, pt[1] - b.cy);
        const score = d * 4 + centerDist * 0.25 + (TABLE_OPS.has(b.op) ? 0.08 : 0);
        if (score < bestScore) {
          bestScore = score;
          bestIdx = i;
        }
      }
    }
    return bestIdx;
  };

  for (const c of cmds) {
    const op = String(c?.op || '').toLowerCase();
    if ((op === 'arrow' || op === 'line') && c.from && c.to) {
      c._srcIdx = findAnchor(c.from);
      c._dstIdx = findAnchor(c.to);
      if (c._srcIdx >= 0) {
        const sb = getBounds(cmds[c._srcIdx], 0);
        if (sb) c._srcRel = [c.from[0] - sb.cx, c.from[1] - sb.cy];
      }
      if (c._dstIdx >= 0) {
        const db = getBounds(cmds[c._dstIdx], 0);
        if (db) c._dstRel = [c.to[0] - db.cx, c.to[1] - db.cy];
      }
    }
  }

  const boxItems = cmds.filter((c) => RECT_OPS.has(String(c?.op || '').toLowerCase()) && c.at && c.size);
  for (let pass = 0; pass < 4; pass++) {
    for (let i = 0; i < boxItems.length; i++) {
      for (let j = i + 1; j < boxItems.length; j++) {
        const a = boxItems[i], b = boxItems[j];
        const ax0 = Math.min(a.at[0], a.at[0] + a.size[0]), ay0 = Math.min(a.at[1], a.at[1] + a.size[1]);
        const aw = Math.abs(a.size[0]), ah = Math.abs(a.size[1]);
        const bx0 = Math.min(b.at[0], b.at[0] + b.size[0]), by0 = Math.min(b.at[1], b.at[1] + b.size[1]);
        const bw = Math.abs(b.size[0]), bh = Math.abs(b.size[1]);

        const pad = 0.028;
        const ix = Math.min(ax0 + aw, bx0 + bw) - Math.max(ax0, bx0);
        const iy = Math.min(ay0 + ah, by0 + bh) - Math.max(ay0, by0);
        if (ix <= -pad || iy <= -pad) continue;

        const aIsTable = TABLE_OPS.has(String(a.op || '').toLowerCase());
        const bIsTable = TABLE_OPS.has(String(b.op || '').toLowerCase());
        if (!aIsTable && !bIsTable && ix > 0 && iy > 0) {
          const overlapArea = ix * iy;
          const minArea = Math.max(1e-6, Math.min(aw * ah, bw * bh));
          if (overlapArea / minArea > 0.85) continue;
        }

        const ox = Math.min(ax0 + aw + pad * 0.5, bx0 + bw + pad * 0.5) - Math.max(ax0 - pad * 0.5, bx0 - pad * 0.5);
        const oy = Math.min(ay0 + ah + pad * 0.5, by0 + bh + pad * 0.5) - Math.max(ay0 - pad * 0.5, by0 - pad * 0.5);
        if (ox <= 0 || oy <= 0) continue;

        const acx = ax0 + aw * 0.5, acy = ay0 + ah * 0.5;
        const bcx = bx0 + bw * 0.5, bcy = by0 + bh * 0.5;

        const wA = aIsTable && !bIsTable ? 0.0 : (!aIsTable && bIsTable ? 1.0 : 0.5);
        const wB = 1.0 - wA;
        if (ox <= oy) {
          const dir = acx <= bcx ? -1 : 1;
          a.at[0] += dir * ox * wA;
          b.at[0] -= dir * ox * wB;
        } else {
          const dir = acy <= bcy ? -1 : 1;
          a.at[1] += dir * oy * wA;
          b.at[1] -= dir * oy * wB;
        }
      }
    }
  }

  const rayExitBorder = (insidePt, outsidePt, b) => {
    const dx = outsidePt[0] - insidePt[0], dy = outsidePt[1] - insidePt[1];
    if (Math.hypot(dx, dy) < 1e-6) return insidePt;
    if (b.kind === 'circle') {
      const ox = insidePt[0] - b.cx, oy = insidePt[1] - b.cy;
      const qa = dx * dx + dy * dy;
      const qb = 2 * (ox * dx + oy * dy);
      const qc = ox * ox + oy * oy - b.r * b.r;
      const disc = qb * qb - 4 * qa * qc;
      if (disc >= 0 && qa > 1e-9) {
        const tHit = (-qb + Math.sqrt(disc)) / (2 * qa);
        if (tHit > 0 && tHit <= 1.0) return [insidePt[0] + dx * tHit, insidePt[1] + dy * tHit];
      }
      return insidePt;
    }
    let tMin = Infinity;
    if (dx > 1e-6) tMin = Math.min(tMin, (b.x1 - insidePt[0]) / dx);
    else if (dx < -1e-6) tMin = Math.min(tMin, (b.x0 - insidePt[0]) / dx);
    if (dy > 1e-6) tMin = Math.min(tMin, (b.y1 - insidePt[1]) / dy);
    else if (dy < -1e-6) tMin = Math.min(tMin, (b.y0 - insidePt[1]) / dy);
    if (tMin > 0 && tMin <= 1.0) {
      return [insidePt[0] + dx * tMin, insidePt[1] + dy * tMin];
    }
    return insidePt;
  };

  const segmentHitsRect = (p1, p2, b) => {
    if (!b) return false;
    for (let s = 1; s <= 9; s++) {
      const t = s / 10;
      const px = p1[0] + (p2[0] - p1[0]) * t;
      const py = p1[1] + (p2[1] - p1[1]) * t;
      if (pointInBounds([px, py], b)) return true;
    }
    return false;
  };

  const CLIP_MARGIN = 0.011;
  for (let ci = cmds.length - 1; ci >= 0; ci--) {
    const c = cmds[ci];
    const op = String(c?.op || '').toLowerCase();
    if ((op !== 'arrow' && op !== 'line') || !c.from || !c.to) continue;

    let srcIdx = c._srcIdx ?? -1;
    let dstIdx = c._dstIdx ?? -1;

    if (srcIdx >= 0 && srcIdx === dstIdx) {
      const b = getBounds(cmds[srcIdx], CLIP_MARGIN);
      if (b) {
        if (TABLE_OPS.has(b.op)) {

          cmds.splice(ci, 1);
          continue;
        }

        const dLeft = Math.abs(c.to[0] - b.x0), dRight = Math.abs(b.x1 - c.to[0]);
        const dTop = Math.abs(c.to[1] - b.y0), dBot = Math.abs(b.y1 - c.to[1]);
        const minSide = Math.min(dLeft, dRight, dTop, dBot);
        if (minSide === dTop) {
          c.to = [b.cx, b.y0];
          c.from = [b.cx, Math.max(0.06, b.y0 - 0.11)];
        } else if (minSide === dBot) {
          c.to = [b.cx, b.y1];
          c.from = [b.cx, Math.min(0.92, b.y1 + 0.11)];
        } else if (minSide === dLeft) {
          c.to = [b.x0, b.cy];
          c.from = [Math.max(0.05, b.x0 - 0.12), b.cy];
        } else {
          c.to = [b.x1, b.cy];
          c.from = [Math.min(0.95, b.x1 + 0.12), b.cy];
        }
        srcIdx = -1;
      }
    } else {

      if (srcIdx >= 0 && dstIdx >= 0) {
        const sb = getBounds(cmds[srcIdx], CLIP_MARGIN);
        const db = getBounds(cmds[dstIdx], CLIP_MARGIN);
        if (sb && db) {
          c.from = rayExitBorder([sb.cx, sb.cy], [db.cx, db.cy], sb);
          c.to = rayExitBorder([db.cx, db.cy], [sb.cx, sb.cy], db);
        }
      } else if (dstIdx >= 0) {
        const db = getBounds(cmds[dstIdx], CLIP_MARGIN);
        if (db) {

          if (pointInBounds(c.from, db)) {
            c.from = [db.cx, Math.max(0.06, db.y0 - 0.11)];
          }
          c.to = rayExitBorder([db.cx, db.cy], c.from, db);
        }
      } else if (srcIdx >= 0) {
        const sb = getBounds(cmds[srcIdx], CLIP_MARGIN);
        if (sb) {
          if (pointInBounds(c.to, sb)) {
            c.to = [Math.min(0.94, sb.x1 + 0.12), sb.cy];
          }
          c.from = rayExitBorder([sb.cx, sb.cy], c.to, sb);
        }
      }
    }

    for (let si = 0; si < cmds.length; si++) {
      const b = getBounds(cmds[si], CLIP_MARGIN);
      if (!b) continue;
      const fromIn = pointInBounds(c.from, b);
      const toIn = pointInBounds(c.to, b);
      if (fromIn && toIn) {
        if (TABLE_OPS.has(b.op)) {
          cmds.splice(ci, 1);
          break;
        }
        c.to = [b.cx, b.y0];
        c.from = [b.cx, Math.max(0.06, b.y0 - 0.11)];
      } else if (fromIn && !toIn) {
        c.from = rayExitBorder(c.from, c.to, b);
      } else if (toIn && !fromIn) {
        c.to = rayExitBorder(c.to, c.from, b);
      }
    }
    if (cmds[ci] !== c) continue;

    delete c._ctrl;
    for (let si = 0; si < cmds.length; si++) {
      if (si === srcIdx || si === dstIdx) continue;
      const ob = getBounds(cmds[si], 0.015);
      if (!ob || !segmentHitsRect(c.from, c.to, ob)) continue;
      const mx = (c.from[0] + c.to[0]) * 0.5, my = (c.from[1] + c.to[1]) * 0.5;
      const dx = c.to[0] - c.from[0], dy = c.to[1] - c.from[1];
      const len = Math.hypot(dx, dy) || 1;
      let nx = -dy / len, ny = dx / len;

      const toObX = ob.cx - mx, toObY = ob.cy - my;
      if (nx * toObX + ny * toObY > 0) { nx = -nx; ny = -ny; }
      const clearance = Math.max(ob.w, ob.h) * 0.72 + 0.06;
      c._ctrl = [
        Math.max(0.04, Math.min(0.96, mx + nx * clearance)),
        Math.max(0.08, Math.min(0.92, my + ny * clearance))
      ];
      break;
    }

    delete c._srcIdx; delete c._dstIdx; delete c._srcRel; delete c._dstRel;
  }

  let minX = Infinity, minY = Infinity, maxX = -Infinity, maxY = -Infinity;
  for (const c of cmds) {
    const op = String(c.op || '').toLowerCase();
    if (c.from && c.to) {
      minX = Math.min(minX, c.from[0], c.to[0]);
      minY = Math.min(minY, c.from[1], c.to[1]);
      maxX = Math.max(maxX, c.from[0], c.to[0]);
      maxY = Math.max(maxY, c.from[1], c.to[1]);
      if (Array.isArray(c._ctrl)) {
        const midCx = 0.25 * c.from[0] + 0.5 * c._ctrl[0] + 0.25 * c.to[0];
        const midCy = 0.25 * c.from[1] + 0.5 * c._ctrl[1] + 0.25 * c.to[1];
        minX = Math.min(minX, midCx); minY = Math.min(minY, midCy);
        maxX = Math.max(maxX, midCx); maxY = Math.max(maxY, midCy);
      }
    }
    if (c.at && c.size) {
      minX = Math.min(minX, c.at[0]);
      minY = Math.min(minY, c.at[1]);
      maxX = Math.max(maxX, c.at[0] + c.size[0]);
      maxY = Math.max(maxY, c.at[1] + c.size[1]);
    }
    if (c.at && c.r != null) {
      const r = c.r;
      minX = Math.min(minX, c.at[0] - r);
      minY = Math.min(minY, c.at[1] - r);
      maxX = Math.max(maxX, c.at[0] + r);
      maxY = Math.max(maxY, c.at[1] + r);
    }
    if (op === 'text' && c.at) {
      minX = Math.min(minX, c.at[0]);
      minY = Math.min(minY, c.at[1]);
      maxX = Math.max(maxX, c.at[0] + 0.12);
      maxY = Math.max(maxY, c.at[1] + 0.04);
    }
  }

  if (isFinite(minX) && isFinite(maxX) && maxX > minX && maxY > minY) {
    const safeLeft = 0.06, safeRight = 0.94, safeWidth = safeRight - safeLeft;
    const safeTop = 0.11, safeBottom = 0.89, safeHeight = safeBottom - safeTop;

    const curW = maxX - minX;
    const curH = maxY - minY;

    let scale = 1.0;
    if (minX < safeLeft || maxX > safeRight || minY < safeTop || maxY > safeBottom || curW > safeWidth || curH > safeHeight) {
      scale = Math.min(1.0, safeWidth / Math.max(0.05, curW), safeHeight / Math.max(0.05, curH));
    }

    const curCenterX = (minX + maxX) / 2;
    const curCenterY = (minY + maxY) / 2;
    const targetCenterX = (safeLeft + safeRight) / 2;
    const targetCenterY = (safeTop + safeBottom) / 2;

    const tx = (x) => targetCenterX + (x - curCenterX) * scale;
    const ty = (y) => targetCenterY + (y - curCenterY) * scale;

    for (const c of cmds) {
      if (c.from) { c.from[0] = tx(c.from[0]); c.from[1] = ty(c.from[1]); }
      if (c.to) { c.to[0] = tx(c.to[0]); c.to[1] = ty(c.to[1]); }
      if (Array.isArray(c._ctrl)) { c._ctrl[0] = tx(c._ctrl[0]); c._ctrl[1] = ty(c._ctrl[1]); }
      if (c.at) { c.at[0] = tx(c.at[0]); c.at[1] = ty(c.at[1]); }
      if (c.size) { c.size[0] = c.size[0] * scale; c.size[1] = c.size[1] * scale; }
      if (c.r != null) { c.r = c.r * scale; }
    }
  }

  return cmds;
}

let holdTimer = 0, lastFrameT = 0, isBoardHovered = false;
function clearHoldTimer() {
  if (holdTimer) { clearTimeout(holdTimer); holdTimer = 0; }
}
function extendHoldForHover() {
  if (!shapes.length) return;
  const targetHold = now() + 3500;
  let updated = false;
  for (const s of shapes) {
    if (s.holdUntil < targetHold) {
      s.holdUntil = targetHold;
      updated = true;
    }
  }
  if (updated && !raf) {
    clearHoldTimer();
    holdTimer = setTimeout(() => { holdTimer = 0; wake(); }, 3520);
  }
}

document.addEventListener('pointerenter', () => { isBoardHovered = true; extendHoldForHover(); });
document.addEventListener('pointermove', () => { isBoardHovered = true; extendHoldForHover(); });
document.addEventListener('pointerleave', () => { isBoardHovered = false; });
// Keyboard path for the same hold: focusing a header button or pressing a key keeps the diagram up.
document.addEventListener('focusin', () => { extendHoldForHover(); });
document.addEventListener('keydown', (e) => { if (e.key !== 'Escape') extendHoldForHover(); });

function describeShapes(list) {
  const parts = [];
  for (const s of list) {
    if (s.label) parts.push(String(s.label));
    else if (s.text) parts.push(String(s.text));
    if (Array.isArray(s.texts)) for (const tx of s.texts) if (tx && tx.text) parts.push(String(tx.text));
    if (s.say) parts.push(String(s.say));
  }
  return parts.join('. ').slice(0, 600);
}

function showDrawError() {
  shapes.length = 0;
  ctx.clearRect(0, 0, W, H);
  updatePenTip(0, 0, false);
  setStatus("Pip could not draw this one because the sketch had no shapes it could read. Ask Pip to sketch it again, or close the whiteboard.");
}

function runDraw(rawCmds) {
  if (!Array.isArray(rawCmds) || !rawCmds.length) { showDrawError(); return; }
  clearHoldTimer();
  resize();

  const cmds = normalizeDiagramCommands(rawCmds);
  if (!cmds.length) { showDrawError(); return; }

  const titleCmd = cmds.find((c) => c.title || c.say);
  if (titleCmd && boardTitle) {
    const t = String(titleCmd.title || titleCmd.say || '').trim();
    if (t) boardTitle.textContent = t.slice(0, 60).toLowerCase();
  }

  const nextShapes = [];
  const t0 = now();
  const reducedMotion = prefersReducedMotion();
  let delay = 0;
  for (let i = 0; i < cmds.length; i++) {
    const s = buildShape(cmds[i], i);
    if (!s) continue;
    if (cmds[i].say) s.say = String(cmds[i].say).slice(0, 140);
    s.start = delay;
    s.drawDur = reducedMotion ? 0 : s.type === 'text' ? 320 : s.type === 'table' ? 850 : 460;
    if (!reducedMotion) delay += s.drawDur * 0.72 + 70;
    nextShapes.push(s);
  }
  if (!nextShapes.length) { showDrawError(); return; }

  // Keep the whole sketch-in under ~4.5s so big diagrams do not animate for long stretches.
  const last0 = nextShapes[nextShapes.length - 1];
  const total = last0.start + last0.drawDur;
  const squeeze = total > 4500 ? 4500 / total : 1;
  for (const s of nextShapes) {
    s.start = t0 + s.start * squeeze;
    s.drawDur *= squeeze;
  }

  setStatus('');
  const summary = describeShapes(nextShapes);
  if (boardSummary) boardSummary.textContent = summary;
  canvas.setAttribute('aria-label', `Pip's whiteboard: ${boardTitle ? boardTitle.textContent : DEFAULT_TITLE}`);

  shapes.length = 0;
  shapes.push(...nextShapes);
  idleSent = false;
  seq += cmds.length;

  const last = shapes[shapes.length - 1];
  if (last) {
    const holdUntil = Math.max(last.start + last.drawDur + 18000, isBoardHovered ? now() + 18000 : 0);
    for (const s of shapes) {
      s.holdUntil = holdUntil;
      s.fadeDur = 700;
    }
  }
  wake();
}

let raf = 0, canvasDirty = false;
function wake() {
  clearHoldTimer();
  if (!raf) raf = requestAnimationFrame(draw);
}

function strokePath(pts, upto, width, color, alpha, geo = null) {
  ctx.globalAlpha = alpha;
  ctx.strokeStyle = color;
  ctx.lineWidth = width;
  ctx.lineCap = 'round';
  ctx.lineJoin = 'round';

  const count = pts.length;
  if (count < 2) return pts[0] || [0, 0];

  const gInfo = geo || buildPathGeo(pts);
  const { cum, totalLen } = gInfo;
  const clampP = Math.max(0, Math.min(1, upto));
  const targetDist = clampP * totalLen;

  let k = 0;
  if (totalLen > 1e-6) {
    while (k < count - 2 && cum[k + 1] < targetDist) k++;
  } else {
    k = Math.min(count - 2, Math.floor(clampP * (count - 1)));
  }

  const segStart = cum[k];
  const segLen = cum[k + 1] - segStart;
  const subT = segLen > 1e-6 ? Math.max(0, Math.min(1, (targetDist - segStart) / segLen)) : (clampP >= 1 ? 1 : 0);
  const tipX = pts[k][0] + (pts[k + 1][0] - pts[k][0]) * subT;
  const tipY = pts[k][1] + (pts[k + 1][1] - pts[k][1]) * subT;

  const active = [];
  for (let i = 0; i <= k; i++) active.push(pts[i]);
  if (Math.hypot(tipX - active[active.length - 1][0], tipY - active[active.length - 1][1]) > 0.25 || active.length < 2) {
    active.push([tipX, tipY]);
  }

  ctx.beginPath();
  ctx.moveTo(active[0][0], active[0][1]);
  if (active.length === 2) {
    ctx.lineTo(active[1][0], active[1][1]);
  } else {
    for (let i = 1; i < active.length - 1; i++) {
      const mx = (active[i][0] + active[i + 1][0]) * 0.5;
      const my = (active[i][1] + active[i + 1][1]) * 0.5;
      ctx.quadraticCurveTo(active[i][0], active[i][1], mx, my);
    }
    const lastPt = active[active.length - 1];
    ctx.lineTo(lastPt[0], lastPt[1]);
  }
  ctx.stroke();
  return [tipX, tipY];
}

function drawArrowhead(a, b, color, alpha, drawP) {
  const finP = Math.max(0, Math.min(1, (drawP - 0.75) / 0.25));
  if (finP <= 0) return b;
  const dx = b[0] - a[0], dy = b[1] - a[1], len = Math.hypot(dx, dy) || 1;
  const ang = Math.atan2(dy, dx);
  const L = 16 * finP, spread = 0.44;

  ctx.globalAlpha = alpha;
  ctx.strokeStyle = color;
  ctx.lineWidth = 2.6;
  ctx.lineCap = 'round';
  ctx.lineJoin = 'round';

  ctx.beginPath();
  ctx.moveTo(b[0] - L * Math.cos(ang - spread), b[1] - L * Math.sin(ang - spread));
  ctx.lineTo(b[0], b[1]);
  ctx.lineTo(b[0] - L * Math.cos(ang + spread), b[1] - L * Math.sin(ang + spread));
  ctx.stroke();
  return b;
}

function drawText(text, cx, cy, maxW, color, alpha, fontSize = 18, isTitle = false, cacheTarget = null, clampEdge = false) {
  let str = String(text == null ? '' : text);
  const key = `${W}|${Math.round(maxW)}|${fontSize}|${isTitle ? 1 : 0}|${str}`;
  let fit = cacheTarget && cacheTarget._textFit && cacheTarget._textFit.key === key ? cacheTarget._textFit : null;
  if (!fit) {
    let fittedStr = str;
    ctx.font = `${isTitle ? '700' : '600'} ${fontSize}px ${FONT_FAMILY}`;
    let size = fontSize;
    while (size > 10 && ctx.measureText(fittedStr).width > maxW) {
      size -= 1;
      ctx.font = `${isTitle ? '700' : '600'} ${size}px ${FONT_FAMILY}`;
    }
    if (ctx.measureText(fittedStr).width > maxW) {
      while (fittedStr.length > 1 && ctx.measureText(fittedStr + '…').width > maxW) fittedStr = fittedStr.slice(0, -1);
      fittedStr += '…';
    }
    const width = ctx.measureText(fittedStr).width;
    fit = { key, font: `${isTitle ? '700' : '600'} ${size}px ${FONT_FAMILY}`, str: fittedStr, width, size };
    if (cacheTarget) cacheTarget._textFit = fit;
  }
  ctx.font = fit.font;
  ctx.globalAlpha = alpha;
  ctx.textAlign = 'center';
  ctx.textBaseline = 'middle';
  ctx.fillStyle = color;
  if (clampEdge) {
    // Keep edge-anchored text inside the canvas instead of clipping it off the side.
    cx = Math.max(fit.width / 2 + 16, Math.min(W - fit.width / 2 - 16, cx));
    if (cacheTarget) cacheTarget._drawX = cx;
  }
  ctx.fillText(fit.str, cx, cy);
  return fit.width;
}

function drawBoxText(text, x0, y0, ww, hh, color, alpha, baseFontSize = 16, cacheTarget = null) {
  if (!text) return;
  const padX = 14, padY = 8;
  const maxW = Math.max(24, ww - padX * 2);
  const maxH = Math.max(16, hh - padY * 2);

  const raw = String(text).trim();
  const key = `${W}|${H}|${Math.round(ww)}|${Math.round(hh)}|${baseFontSize}|${raw}`;
  let layout = cacheTarget && cacheTarget._boxLayout && cacheTarget._boxLayout.key === key ? cacheTarget._boxLayout : null;

  if (!layout) {
    let bestLines = [raw];
    let chosenSize = 10;

    for (let size = baseFontSize; size >= 10; size -= 1) {
      ctx.font = `600 ${size}px ${FONT_FAMILY}`;
      const words = raw.split(/\s+/);
      const lines = [];
      let curLine = '';

      for (let i = 0; i < words.length; i++) {
        const w = words[i];
        const testLine = curLine ? `${curLine} ${w}` : w;
        if (ctx.measureText(testLine).width <= maxW) {
          curLine = testLine;
        } else {
          if (curLine) lines.push(curLine);
          curLine = w;
        }
      }
      if (curLine) lines.push(curLine);

      const lineHeight = Math.round(size * 1.25);
      const totalH = lines.length * lineHeight;

      const allFitW = lines.every((l) => ctx.measureText(l).width <= maxW + 2);
      if (allFitW && totalH <= maxH) {
        bestLines = lines;
        chosenSize = size;
        break;
      }
      bestLines = lines;
      chosenSize = size;
    }

    const font = `600 ${chosenSize}px ${FONT_FAMILY}`;
    ctx.font = font;
    bestLines = bestLines.map((l) => {
      if (ctx.measureText(l).width <= maxW) return l;
      let s = l;
      while (s.length > 2 && ctx.measureText(s + '…').width > maxW) {
        s = s.slice(0, -1);
      }
      return s + '…';
    });

    const lineHeight = Math.round(chosenSize * 1.26);
    const maxLines = Math.max(1, Math.floor(maxH / lineHeight));
    if (bestLines.length > maxLines) {
      bestLines = bestLines.slice(0, maxLines);
      let lastLine = bestLines[maxLines - 1].replace(/…$/, '');
      while (lastLine.length > 1 && ctx.measureText(lastLine + '…').width > maxW) lastLine = lastLine.slice(0, -1);
      bestLines[maxLines - 1] = lastLine + '…';
    }
    layout = { key, font, bestLines, lineHeight };
    if (cacheTarget) cacheTarget._boxLayout = layout;
  }

  const startY = y0 + hh / 2 - ((layout.bestLines.length - 1) * layout.lineHeight) / 2;

  ctx.save();
  ctx.beginPath();
  ctx.rect(x0, y0, ww, hh);
  ctx.clip();
  ctx.font = layout.font;
  ctx.globalAlpha = alpha;
  ctx.fillStyle = color;
  ctx.textAlign = 'center';
  ctx.textBaseline = 'middle';
  for (let i = 0; i < layout.bestLines.length; i++) {
    ctx.fillText(layout.bestLines[i], x0 + ww / 2, startY + i * layout.lineHeight);
  }
  ctx.restore();
}

function drawArrowLabel(text, midX, midY, ang, palette, alpha, shape) {
  if (!text) return;

  let nx = -Math.sin(ang);
  let ny = Math.cos(ang);
  if (ny > 0) { nx = -nx; ny = -ny; }
  let lx = midX + nx * 14;
  let ly = midY + ny * 14;
  const maxW = Math.max(80, W - 40);
  const key = `${W}|${Math.round(maxW)}|14|${text}`;
  let fit = shape && shape._arrowFit && shape._arrowFit.key === key ? shape._arrowFit : null;
  if (!fit) {
    let str = String(text).trim();
    let size = 14;
    ctx.font = `600 ${size}px ${FONT_FAMILY}`;
    while (size > 10 && ctx.measureText(str).width > maxW) {
      size -= 1;
      ctx.font = `600 ${size}px ${FONT_FAMILY}`;
    }
    if (ctx.measureText(str).width > maxW) {
      while (str.length > 1 && ctx.measureText(str + '…').width > maxW) str = str.slice(0, -1);
      str += '…';
    }
    const font = `600 ${size}px ${FONT_FAMILY}`;
    const tw = ctx.measureText(str).width;
    fit = { key, font, str, tw, size };
    if (shape) shape._arrowFit = fit;
  }

  const padX = 8, padY = 4;
  const pw = fit.tw + padX * 2;
  const ph = fit.size + padY * 2;
  lx = Math.max(pw / 2 + 8, Math.min(W - pw / 2 - 8, lx));
  ly = Math.max(ph / 2 + 8, Math.min(H - ph / 2 - 8, ly));
  ctx.save();
  ctx.globalAlpha = alpha * 0.94;
  ctx.fillStyle = 'rgba(252, 250, 245, 0.92)';
  ctx.beginPath();
  ctx.roundRect(lx - pw / 2, ly - ph / 2, pw, ph, 7);
  ctx.fill();
  ctx.globalAlpha = alpha * 0.28;
  ctx.strokeStyle = palette.stroke;
  ctx.lineWidth = 1.2;
  ctx.stroke();

  ctx.globalAlpha = alpha;
  ctx.font = fit.font;
  ctx.textAlign = 'center';
  ctx.textBaseline = 'middle';
  ctx.fillStyle = palette.text;
  ctx.fillText(fit.str, lx, ly);
  ctx.restore();
}

function drawCaption(text, alpha) {
  ctx.font = `600 16px ${FONT_FAMILY}`;
  let size = 16;
  const maxW = W - 60;
  while (size > 10 && ctx.measureText(text).width > maxW) {
    size -= 1;
    ctx.font = `600 ${size}px ${FONT_FAMILY}`;
  }
  if (ctx.measureText(text).width > maxW) {
    while (text.length > 1 && ctx.measureText(text + '…').width > maxW) text = text.slice(0, -1);
    text += '…';
  }
  ctx.globalAlpha = Math.max(0, Math.min(1, alpha));
  ctx.textAlign = 'center';
  ctx.textBaseline = 'alphabetic';
  ctx.fillStyle = '#68645c';
  ctx.fillText(text, W / 2, H - 20);
}

const penState = { x: 0, y: 0, angle: -15, active: false };
let penSettled = true;
function updatePenTip(targetX, targetY, active, dt = 16) {
  if (!penTip) { penSettled = true; return; }
  if (!active) {
    penTip.hidden = true;
    penState.active = false;
    penSettled = true;
    return;
  }
  penTip.hidden = false;
  if (!penState.active) {
    penState.x = targetX;
    penState.y = targetY;
    penState.angle = -15;
    penState.active = true;
    penSettled = true;
  } else {
    const clampedDt = Math.min(64, Math.max(4, dt));
    const k = 1 - Math.exp(-clampedDt * 0.032);
    const prevX = penState.x;
    penState.x += (targetX - penState.x) * k;
    penState.y += (targetY - penState.y) * k;
    const vx = (penState.x - prevX) * (16 / clampedDt);
    const targetAng = Math.max(-28, Math.min(-4, -15 + vx * 0.35));
    penState.angle += (targetAng - penState.angle) * k;
    penSettled = Math.hypot(targetX - penState.x, targetY - penState.y) < 0.6 && Math.abs(targetAng - penState.angle) < 0.3;
  }
  penTip.style.transform = `translate3d(${(penState.x - 2).toFixed(2)}px, ${(penState.y - 24).toFixed(2)}px, 0) rotate(${penState.angle.toFixed(2)}deg)`;
}

function draw() {
  raf = 0;
  clearHoldTimer();
  const t = now();
  const dt = lastFrameT ? Math.min(64, Math.max(4, t - lastFrameT)) : 16;
  lastFrameT = t;
  const reduced = prefersReducedMotion();
  let drawn = 0, failed = 0;

  if (shapes.length || canvasDirty) {
    ctx.clearRect(0, 0, W, H);
    canvasDirty = shapes.length > 0;
  }

  for (let i = shapes.length - 1; i >= 0; i--) {
    const s = shapes[i];
    if (t > s.holdUntil) {
      const alpha = reduced ? 0 : 1 - (t - s.holdUntil) / s.fadeDur;
      if (alpha <= 0) shapes.splice(i, 1);
    }
  }

  let activeTip = null;
  let hasAnimating = false;
  let nextWakeAt = Infinity;

  for (let i = 0; i < shapes.length; i++) {
    const s = shapes[i];
    if (t < s.start) {
      hasAnimating = true;
      continue;
    }

    let alpha = 1;
    if (t > s.holdUntil) {
      alpha = reduced ? 0 : 1 - (t - s.holdUntil) / s.fadeDur;
      hasAnimating = true;
    } else {
      nextWakeAt = Math.min(nextWakeAt, s.holdUntil);
    }

    const entryA = reduced ? 1 : Math.min(1, (t - s.start) / 120);
    const effA = alpha * entryA;
    const drawP = s.drawDur > 0 ? ease((t - s.start) / s.drawDur) : 1;
    const isDrawing = !reduced && t >= s.start && t < s.start + s.drawDur;
    if (isDrawing || entryA < 1) hasAnimating = true;

    drawn++;
    try {
      if (s.type === 'highlight') {
        const tip = strokePath(s.pts, drawP, s.lineWidth, s.color, effA * 0.7, s.geo);
        if (isDrawing) activeTip = tip;
        continue;
      }

      if (s.type === 'box') {
        const tip = strokePath(s.pts, drawP, s.lineWidth, s.palette.stroke, effA, s.geo);
        if (isDrawing) activeTip = tip;

        if (s.fill && drawP > 0.4) {
          const fillA = effA * Math.min(1, (drawP - 0.4) / 0.6);
          ctx.save();
          ctx.globalAlpha = fillA;
          ctx.fillStyle = s.palette.fill;
          const { x0, y0, ww, hh, rr } = s.box;
          ctx.beginPath();
          ctx.roundRect(x0, y0, ww, hh, rr);
          ctx.fill();
          ctx.restore();
        }

        if (s.label && drawP > 0.65) {
          const textA = effA * Math.min(1, (drawP - 0.65) / 0.35);
          const { x0, y0, ww, hh } = s.box;
          drawBoxText(s.label, x0, y0, ww, hh, s.palette.text, textA, 16, s);
        }
        continue;
      }

      if (s.type === 'circle') {
        const tip = strokePath(s.pts, drawP, s.lineWidth, s.palette.stroke, effA, s.geo);
        if (isDrawing) activeTip = tip;

        if (s.fill && drawP > 0.4) {
          const fillA = effA * Math.min(1, (drawP - 0.4) / 0.6);
          ctx.save();
          ctx.globalAlpha = fillA;
          ctx.fillStyle = s.palette.fill;
          ctx.beginPath();
          ctx.arc(s.cx, s.cy, s.rad, 0, Math.PI * 2);
          ctx.fill();
          ctx.restore();
        }

        if (s.label && drawP > 0.65) {
          const textA = effA * Math.min(1, (drawP - 0.65) / 0.35);
          drawBoxText(s.label, s.cx - s.rad * 0.72, s.cy - s.rad * 0.72, s.rad * 1.44, s.rad * 1.44, s.palette.text, textA, 15, s);
        }
        continue;
      }

      if (s.type === 'arrow' || s.type === 'line') {
        const tip = strokePath(s.pts, drawP, s.lineWidth, s.palette.stroke, effA, s.geo);
        if (s.type === 'arrow') {
          drawArrowhead(s.tailRef || s.a, s.b, s.palette.stroke, effA, drawP);
        }
        if (isDrawing) activeTip = tip;

        if (s.label && drawP > 0.5) {
          const textA = effA * Math.min(1, (drawP - 0.5) / 0.5);
          const midX = s.midPt ? s.midPt[0] : (s.a[0] + s.b[0]) / 2;
          const midY = s.midPt ? s.midPt[1] : (s.a[1] + s.b[1]) / 2;
          const ang = Math.atan2(s.b[1] - s.a[1], s.b[0] - s.a[0]);
          drawArrowLabel(s.label, midX, midY, ang, s.palette, textA, s);
        }
        continue;
      }

      if (s.type === 'table') {
        const gridP = Math.min(1, drawP / 0.7);
        let tip = null;
        for (let li = 0; li < s.lines.length; li++) {
          tip = strokePath(s.lines[li], gridP, s.lineWidth, s.palette.stroke, effA, s.lineGeos?.[li]);
        }
        if (isDrawing && tip) activeTip = tip;

        if (drawP > 0.68) {
          const tf = effA * Math.min(1, (drawP - 0.68) / 0.32 * 1.5);
          for (const tx of s.texts) {
            drawText(tx.text, tx.cx, tx.cy, tx.maxW, s.palette.text, tf, 16, false, tx);
          }
        }
        continue;
      }

      if (s.type === 'star') {
        const tip = strokePath(s.pts, drawP, s.lineWidth, s.palette.stroke, effA, s.geo);
        if (isDrawing) activeTip = tip;
        if (s.fill && drawP > 0.5) {
          const fillA = effA * Math.min(1, (drawP - 0.5) / 0.5);
          ctx.save();
          ctx.globalAlpha = fillA;
          ctx.fillStyle = s.palette.fill;
          ctx.beginPath();
          ctx.moveTo(s.pts[0][0], s.pts[0][1]);
          for (let p = 1; p < s.pts.length; p++) ctx.lineTo(s.pts[p][0], s.pts[p][1]);
          ctx.closePath();
          ctx.fill();
          ctx.restore();
        }
        if (s.label && drawP > 0.7) {
          const textA = effA * Math.min(1, (drawP - 0.7) / 0.3);
          drawText(s.label, s.cx, s.cy + s.rad * 0.05, s.rad * 1.05, s.palette.text, textA, 13, false, s);
        }
        continue;
      }

      if (s.type === 'strokes') {
        let tip = null;
        const per = 1 / s.paths.length;
        for (let pi = 0; pi < s.paths.length; pi++) {
          const local = Math.max(0, Math.min(1, (drawP - pi * per) / per));
          if (local <= 0) continue;
          tip = strokePath(s.paths[pi], local, s.lineWidth, s.palette.stroke, effA, s.pathGeos?.[pi]);
        }
        if (isDrawing && tip) activeTip = tip;
        continue;
      }

      if (s.type === 'callout') {
        const tip = strokePath(s.pts, drawP, s.lineWidth, s.palette.stroke, effA, s.geo);
        if (isDrawing) activeTip = tip;
        if (s.fill && drawP > 0.4) {
          const fillA = effA * Math.min(1, (drawP - 0.4) / 0.6);
          ctx.save();
          ctx.globalAlpha = fillA;
          ctx.fillStyle = s.palette.fill;
          const { x0, y0, ww, hh, rr } = s.box;
          ctx.beginPath();
          ctx.roundRect(x0, y0, ww, hh, rr);
          ctx.fill();
          ctx.restore();
        }
        if (s.tail && drawP > 0.5) {
          ctx.save();
          ctx.globalAlpha = effA;
          ctx.strokeStyle = s.palette.stroke;
          ctx.fillStyle = s.palette.fill;
          ctx.lineWidth = s.lineWidth;
          ctx.lineCap = 'round'; ctx.lineJoin = 'round';
          ctx.beginPath();
          ctx.moveTo(s.tail[0][0], s.tail[0][1]);
          ctx.lineTo(s.tail[1][0], s.tail[1][1]);
          ctx.lineTo(s.tail[2][0], s.tail[2][1]);
          if (s.fill) ctx.fill();
          ctx.stroke();
          ctx.restore();
        }
        if (s.label && drawP > 0.65) {
          const textA = effA * Math.min(1, (drawP - 0.65) / 0.35);
          const { x0, y0, ww, hh } = s.box;
          drawBoxText(s.label, x0, y0, ww, hh, s.palette.text, textA, 15, s);
        }
        continue;
      }

      if (s.type === 'text') {
        const textA = effA * Math.min(1, drawP * 1.5);
        const tw = drawText(s.text, s.x, s.y, W - 40, s.palette.text, textA, s.size, s.size >= 22, s, true);
        const tx = s._drawX != null ? s._drawX : s.x;
        if (isDrawing) activeTip = [tx + Math.min(tw * 0.5, W * 0.4), s.y];
        continue;
      }
    } catch (e) {
      failed++;
      console.warn('board: shape failed to render', s.type, e);
    }
  }
  if (drawn > 0 && failed === drawn) {
    showDrawError();
    canvasDirty = false;
    return;
  }

  if (activeTip) {
    updatePenTip(activeTip[0], activeTip[1], true, dt);
  } else {
    updatePenTip(0, 0, false, dt);
  }

  let cap = null, capA = 0;
  for (const s of shapes) {
    if (s.say && t >= s.start) {
      cap = s.say;
      capA = t > s.holdUntil ? Math.max(0, 1 - (t - s.holdUntil) / s.fadeDur) : reduced ? 1 : Math.min(1, (t - s.start) / 200);
    }
  }
  if (cap) drawCaption(cap, capA);

  ctx.globalAlpha = 1;

  if (shapes.length) {
    if (hasAnimating || !penSettled) {
      raf = requestAnimationFrame(draw);
    } else if (isFinite(nextWakeAt)) {
      const waitMs = Math.max(40, Math.min(15000, nextWakeAt - now() + 8));
      holdTimer = setTimeout(() => { holdTimer = 0; wake(); }, waitMs);
    }
  } else if (!idleSent) {
    idleSent = true;
    lastFrameT = 0;
    ctx.clearRect(0, 0, W, H);
    updatePenTip(0, 0, false, dt);
    setStatus("Waiting for Pip's sketch.");
    g.boardIdle?.();
  }
}

function resetBoard(statusMessage) {
  shapes.length = 0;
  clearHoldTimer();
  if (raf) { cancelAnimationFrame(raf); raf = 0; }
  idleSent = true;
  canvasDirty = false;
  lastFrameT = 0;
  ctx.clearRect(0, 0, W, H);
  updatePenTip(0, 0, false);
  if (boardTitle) boardTitle.textContent = DEFAULT_TITLE;
  if (boardSummary) boardSummary.textContent = '';
  canvas.setAttribute('aria-label', "Pip's whiteboard drawing");
  setStatus(statusMessage);
}

closeBtn?.addEventListener('click', () => {
  resetBoard("Waiting for Pip's sketch.");
  g.boardIdle?.();
});

clearBtn?.addEventListener('click', () => {
  resetBoard('Board cleared. Ask Pip to sketch something new, or close the whiteboard.');
});

document.addEventListener('keydown', (e) => {
  if (e.key === 'Escape') {
    resetBoard("Waiting for Pip's sketch.");
    g.boardIdle?.();
  }
});

if (document.fonts?.ready) {
  document.fonts.ready.then(() => { resize(); }).catch(() => { resize(); });
} else {
  resize();
}

if (g.onDrawCommands) g.onDrawCommands(({ commands }) => runDraw(commands || []));
