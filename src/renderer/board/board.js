'use strict';
const g = window.pip || {};
const canvas = document.getElementById('board');
const ctx = canvas.getContext('2d');
const penTip = document.getElementById('penTip');
const boardTitle = document.getElementById('boardTitle');
const closeBtn = document.getElementById('closeBoard');
const clearBtn = document.getElementById('clearBoard');

let W = 0, H = 0, dpr = 1;
const FONT_FAMILY = '"Shantell Sans", "Comic Neue", "Patrick Hand", "Comic Sans MS", cursive, sans-serif';

const PALETTES = {
  blue:   { stroke: '#3b82f6', fill: 'rgba(191, 219, 254, 0.48)', text: '#1e3a8a' },
  coral:  { stroke: '#ef4444', fill: 'rgba(254, 202, 202, 0.52)', text: '#991b1b' },
  red:    { stroke: '#ef4444', fill: 'rgba(254, 202, 202, 0.52)', text: '#991b1b' },
  peach:  { stroke: '#f97316', fill: 'rgba(254, 215, 170, 0.50)', text: '#9a3412' },
  purple: { stroke: '#9333ea', fill: 'rgba(233, 213, 255, 0.65)', text: '#581c87' },
  orange: { stroke: '#ea580c', fill: 'rgba(254, 215, 170, 0.52)', text: '#9a3412' },
  green:  { stroke: '#16a34a', fill: 'rgba(187, 247, 208, 0.48)', text: '#14532d' },
  yellow: { stroke: '#ca8a04', fill: 'rgba(254, 240, 138, 0.55)', text: '#713f12' },
  grey:   { stroke: '#6b7280', fill: 'rgba(229, 231, 235, 0.55)', text: '#374151' },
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
  W = Math.max(100, Math.round(rect.width));
  H = Math.max(100, Math.round(rect.height));
  canvas.width = Math.round(W * dpr);
  canvas.height = Math.round(H * dpr);
  ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
  canvasDirty = true;
  wake();
}
window.addEventListener('resize', resize);

const now = () => performance.now();
const P = (p) => [Number(p[0]) * W, Number(p[1]) * H];
const ease = (t) => { t = Math.max(0, Math.min(1, t)); return t * t * (3 - 2 * t); };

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

function handRectPts(x, y, w, h, r = 10) {
  const x0 = Math.min(x, x + w), y0 = Math.min(y, y + h);
  const ww = Math.abs(w), hh = Math.abs(h);
  const rr = Math.max(4, Math.min(r, ww / 3, hh / 3));
  const pts = [];
  
  // Top edge
  pts.push(...handLinePts(x0 + rr, y0, x0 + ww - rr, y0, 8));
  // Top-right corner
  for (let i = 1; i <= 4; i++) {
    const a = -Math.PI / 2 + (Math.PI / 2) * (i / 4);
    pts.push([x0 + ww - rr + Math.cos(a) * rr, y0 + rr + Math.sin(a) * rr]);
  }
  // Right edge
  pts.push(...handLinePts(x0 + ww, y0 + rr, x0 + ww, y0 + hh - rr, 8));
  // Bottom-right corner
  for (let i = 1; i <= 4; i++) {
    const a = (Math.PI / 2) * (i / 4);
    pts.push([x0 + ww - rr + Math.cos(a) * rr, y0 + hh - rr + Math.sin(a) * rr]);
  }
  // Bottom edge
  pts.push(...handLinePts(x0 + ww - rr, y0 + hh, x0 + rr, y0 + hh, 8));
  // Bottom-left corner
  for (let i = 1; i <= 4; i++) {
    const a = Math.PI / 2 + (Math.PI / 2) * (i / 4);
    pts.push([x0 + rr + Math.cos(a) * rr, y0 + hh - rr + Math.sin(a) * rr]);
  }
  // Left edge
  pts.push(...handLinePts(x0, y0 + hh - rr, x0, y0 + rr, 8));
  // Top-left corner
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

  if (op === 'arrow' || op === 'line') {
    if (!Array.isArray(c.from) || !Array.isArray(c.to)) return null;
    const a = P(c.from), b = P(c.to);
    const pts = handLinePts(a[0], a[1], b[0], b[1], 16);
    return {
      type: op, pts, a, b, palette,
      label: c.label || c.text || '',
      lineWidth: op === 'arrow' ? 2.6 : 2.2
    };
  }

  if (op === 'box' || op === 'rect') {
    if (!Array.isArray(c.at) || !Array.isArray(c.size)) return null;
    const [x, y] = P(c.at), [w, h] = P(c.size);
    const boxMeta = handRectPts(x, y, w, h, 12);
    return {
      type: 'box',
      pts: boxMeta.pts,
      box: boxMeta,
      palette,
      label: c.label || c.text || '',
      fill: c.fill !== false,
      lineWidth: 2.4
    };
  }

  if (op === 'circle' || op === 'node' || op === 'ring') {
    if (!Array.isArray(c.at)) return null;
    const [cx, cy] = P(c.at);
    const rad = Math.abs(Number(c.r) || 0.045) * Math.min(W, H);
    const pts = handCirclePts(cx, cy, rad, rad);
    return {
      type: 'circle',
      pts, cx, cy, rad,
      palette: resolvePalette(c.color, 'purple'),
      label: c.label || c.text || '',
      fill: op !== 'ring',
      lineWidth: 2.4
    };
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
    return {
      type: 'highlight',
      pts, a, b,
      color: c.color || 'rgba(245, 180, 50, 0.35)',
      lineWidth: 18
    };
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
    return { type: 'table', lines, texts, palette, lineWidth: 2.2 };
  }

  if (op === 'star' || op === 'badge') {
    if (!Array.isArray(c.at)) return null;
    const [cx, cy] = P(c.at);
    const rad = Math.abs(Number(c.r) || 0.05) * Math.min(W, H);
    const pts = handStarPts(cx, cy, rad, rad * 0.44, 5);
    return {
      type: 'star', pts, cx, cy, rad,
      palette: resolvePalette(c.color, 'yellow'),
      label: c.label || c.text || '',
      fill: c.fill !== false,
      lineWidth: 2.4
    };
  }

  if (op === 'check' || op === 'tick' || op === 'cross' || op === 'x') {
    if (!Array.isArray(c.at)) return null;
    const [cx, cy] = P(c.at);
    const sz = Math.abs(Number(c.r) || 0.03) * Math.min(W, H);
    const isCheck = op === 'check' || op === 'tick';
    const paths = isCheck
      ? [[...handLinePts(cx - sz, cy + sz * 0.1, cx - sz * 0.2, cy + sz * 0.75, 5), ...handLinePts(cx - sz * 0.2, cy + sz * 0.75, cx + sz, cy - sz * 0.7, 6)]]
      : [handLinePts(cx - sz, cy - sz, cx + sz, cy + sz, 6), handLinePts(cx + sz, cy - sz, cx - sz, cy + sz, 6)];
    return {
      type: 'strokes', paths,
      palette: resolvePalette(c.color, isCheck ? 'green' : 'coral'),
      lineWidth: 3.6
    };
  }

  if (op === 'callout' || op === 'bubble' || op === 'sticky') {
    if (!Array.isArray(c.at) || !Array.isArray(c.size)) return null;
    const [x, y] = P(c.at), [w, h] = P(c.size);
    const boxMeta = handRectPts(x, y, w, h, op === 'sticky' ? 6 : 14);
    const tailX = boxMeta.x0 + boxMeta.ww * 0.26;
    const tail = op === 'sticky' ? null
      : [[tailX, boxMeta.y0 + boxMeta.hh], [tailX - 7, boxMeta.y0 + boxMeta.hh + 17], [tailX + 15, boxMeta.y0 + boxMeta.hh]];
    return {
      type: 'callout', pts: boxMeta.pts, box: boxMeta, tail,
      palette: resolvePalette(c.color, op === 'sticky' ? 'yellow' : 'blue'),
      label: c.label || c.text || '',
      fill: c.fill !== false,
      lineWidth: 2.4
    };
  }

  if (op === 'text') {
    const [x, y] = P(c.at || [0.1, 0.1]);
    return {
      type: 'text',
      x, y,
      text: String(c.text || '').slice(0, 100),
      size: Number(c.size) || 20,
      palette: resolvePalette(c.color, 'dark')
    };
  }

  return null;
}

function normalizeDiagramCommands(rawCmds) {
  if (!Array.isArray(rawCmds) || !rawCmds.length) return [];
  const cmds = JSON.parse(JSON.stringify(rawCmds));

  // Determine coordinate scale across all passed numbers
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

  // Calculate diagram bounding box across all shapes
  let minX = Infinity, minY = Infinity, maxX = -Infinity, maxY = -Infinity;
  for (const c of cmds) {
    const op = String(c.op || '').toLowerCase();
    if (c.from && c.to) {
      minX = Math.min(minX, c.from[0], c.to[0]);
      minY = Math.min(minY, c.from[1], c.to[1]);
      maxX = Math.max(maxX, c.from[0], c.to[0]);
      maxY = Math.max(maxY, c.from[1], c.to[1]);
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

  // Auto-fit diagram inside safe window margins:
  // X in [0.06, 0.94], Y in [0.11, 0.89] (leaving breathing room for title and padding)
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
      if (c.at) { c.at[0] = tx(c.at[0]); c.at[1] = ty(c.at[1]); }
      if (c.size) { c.size[0] = c.size[0] * scale; c.size[1] = c.size[1] * scale; }
      if (c.r != null) { c.r = c.r * scale; }
    }
  }

  return cmds;
}

function runDraw(rawCmds) {
  if (!Array.isArray(rawCmds) || !rawCmds.length) return;
  idleSent = false;
  
  const cmds = normalizeDiagramCommands(rawCmds);
  
  // Set title if provided
  const titleCmd = cmds.find((c) => c.title || c.say);
  if (titleCmd && boardTitle) {
    const t = String(titleCmd.title || titleCmd.say || '').trim();
    if (t) boardTitle.textContent = t.slice(0, 60).toLowerCase();
  }

  const t0 = now();
  let delay = 0;
  for (let i = 0; i < cmds.length; i++) {
    const s = buildShape(cmds[i], i);
    if (!s) continue;
    if (cmds[i].say) s.say = String(cmds[i].say).slice(0, 140);
    s.start = t0 + delay;
    s.drawDur = s.type === 'text' ? 320 : s.type === 'table' ? 850 : 460;
    delay += s.drawDur * 0.75 + 80;
    shapes.push(s);
  }
  seq += cmds.length;
  
  const last = shapes[shapes.length - 1];
  if (last) {
    const holdUntil = last.start + last.drawDur + 6500;
    for (const s of shapes) {
      s.holdUntil = holdUntil;
      s.fadeDur = 700;
    }
  }
  wake();
}

let raf = 0, canvasDirty = false;
function wake() { if (!raf) raf = requestAnimationFrame(draw); }

function strokePath(pts, upto, width, color, alpha) {
  ctx.globalAlpha = alpha;
  ctx.strokeStyle = color;
  ctx.lineWidth = width;
  ctx.lineCap = 'round';
  ctx.lineJoin = 'round';

  const count = pts.length;
  if (count < 2) return pts[0] || [0, 0];

  const totalSegments = count - 1;
  const currentF = Math.max(0, Math.min(1, upto)) * totalSegments;
  const k = Math.min(count - 1, Math.floor(currentF));
  const subT = currentF - k;

  ctx.beginPath();
  ctx.moveTo(pts[0][0], pts[0][1]);
  for (let i = 1; i <= k; i++) {
    ctx.lineTo(pts[i][0], pts[i][1]);
  }
  let tipX = pts[k][0], tipY = pts[k][1];
  if (k < totalSegments) {
    tipX = pts[k][0] + (pts[k + 1][0] - pts[k][0]) * subT;
    tipY = pts[k][1] + (pts[k + 1][1] - pts[k][1]) * subT;
    ctx.lineTo(tipX, tipY);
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

function drawText(text, cx, cy, maxW, color, alpha, fontSize = 18, isTitle = false) {
  let str = String(text == null ? '' : text);
  ctx.font = `${isTitle ? '700' : '600'} ${fontSize}px ${FONT_FAMILY}`;
  let size = fontSize;
  while (size > 10 && ctx.measureText(str).width > maxW) {
    size -= 1;
    ctx.font = `${isTitle ? '700' : '600'} ${size}px ${FONT_FAMILY}`;
  }
  // Still too wide at the smallest size: clip with an ellipsis so it never spills past maxW.
  if (ctx.measureText(str).width > maxW) {
    while (str.length > 1 && ctx.measureText(str + '…').width > maxW) str = str.slice(0, -1);
    str += '…';
  }
  ctx.globalAlpha = alpha;
  ctx.textAlign = 'center';
  ctx.textBaseline = 'middle';
  ctx.fillStyle = color;
  ctx.fillText(str, cx, cy);
}

function drawBoxText(text, x0, y0, ww, hh, color, alpha, baseFontSize = 16) {
  if (!text) return;
  const padX = 14, padY = 8;
  const maxW = Math.max(24, ww - padX * 2);
  const maxH = Math.max(16, hh - padY * 2);

  const raw = String(text).trim();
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

  ctx.font = `600 ${chosenSize}px ${FONT_FAMILY}`;
  bestLines = bestLines.map((l) => {
    if (ctx.measureText(l).width <= maxW) return l;
    let s = l;
    while (s.length > 2 && ctx.measureText(s + '…').width > maxW) {
      s = s.slice(0, -1);
    }
    return s + '…';
  });

  const lineHeight = Math.round(chosenSize * 1.26);
  const startY = y0 + hh / 2 - ((bestLines.length - 1) * lineHeight) / 2;

  ctx.save();
  ctx.globalAlpha = alpha;
  ctx.fillStyle = color;
  ctx.textAlign = 'center';
  ctx.textBaseline = 'middle';
  for (let i = 0; i < bestLines.length; i++) {
    ctx.fillText(bestLines[i], x0 + ww / 2, startY + i * lineHeight);
  }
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
  ctx.globalAlpha = Math.max(0, Math.min(1, alpha));
  ctx.textAlign = 'center';
  ctx.textBaseline = 'alphabetic';
  ctx.fillStyle = '#68645c';
  ctx.fillText(text, W / 2, H - 20);
}

function updatePenTip(x, y, active) {
  if (!penTip) return;
  if (!active) {
    penTip.hidden = true;
    return;
  }
  penTip.hidden = false;
  penTip.style.transform = `translate(${Math.round(x - 2)}px, ${Math.round(y - 24)}px) rotate(-15deg)`;
}

function draw() {
  raf = 0;
  const t = now();
  if (shapes.length || canvasDirty) {
    ctx.clearRect(0, 0, W, H);
    canvasDirty = shapes.length > 0;
  }

  let activeTip = null;

  for (let i = shapes.length - 1; i >= 0; i--) {
    const s = shapes[i];
    if (t < s.start) continue;

    let alpha = 1;
    if (t > s.holdUntil) alpha = 1 - (t - s.holdUntil) / s.fadeDur;
    if (alpha <= 0) { shapes.splice(i, 1); continue; }

    const entryA = Math.min(1, (t - s.start) / 120);
    const effA = alpha * entryA;
    const drawP = ease((t - s.start) / s.drawDur);
    const isDrawing = t >= s.start && t < s.start + s.drawDur;

    try {
      if (s.type === 'highlight') {
        const tip = strokePath(s.pts, drawP, s.lineWidth, s.color, effA * 0.7);
        if (isDrawing && !activeTip) activeTip = tip;
        continue;
      }

      if (s.type === 'box') {
        // Outline drawing
        const tip = strokePath(s.pts, drawP, s.lineWidth, s.palette.stroke, effA);
        if (isDrawing && !activeTip) activeTip = tip;

        // Wash in pastel fill once outline is almost closed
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

        // Draw label wrapped and centered in box
        if (s.label && drawP > 0.65) {
          const textA = effA * Math.min(1, (drawP - 0.65) / 0.35);
          const { x0, y0, ww, hh } = s.box;
          drawBoxText(s.label, x0, y0, ww, hh, s.palette.text, textA, 16);
        }
        continue;
      }

      if (s.type === 'circle') {
        const tip = strokePath(s.pts, drawP, s.lineWidth, s.palette.stroke, effA);
        if (isDrawing && !activeTip) activeTip = tip;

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
          // Wrap and clamp the label inside the circle (square inscribed in it) so it never spills out.
          drawBoxText(s.label, s.cx - s.rad * 0.72, s.cy - s.rad * 0.72, s.rad * 1.44, s.rad * 1.44, s.palette.text, textA, 15);
        }
        continue;
      }

      if (s.type === 'arrow' || s.type === 'line') {
        const tip = strokePath(s.pts, drawP, s.lineWidth, s.palette.stroke, effA);
        if (s.type === 'arrow') {
          drawArrowhead(s.a, s.b, s.palette.stroke, effA, drawP);
        }
        if (isDrawing && !activeTip) activeTip = tip;

        if (s.label && drawP > 0.5) {
          const textA = effA * Math.min(1, (drawP - 0.5) / 0.5);
          const midX = (s.a[0] + s.b[0]) / 2, midY = (s.a[1] + s.b[1]) / 2 - 14;
          drawText(s.label, midX, midY, W - 40, s.palette.text, textA, 15);
        }
        continue;
      }

      if (s.type === 'table') {
        const gridP = Math.min(1, drawP / 0.7);
        let tip = null;
        for (const pts of s.lines) {
          tip = strokePath(pts, gridP, s.lineWidth, s.palette.stroke, effA);
        }
        if (isDrawing && !activeTip && tip) activeTip = tip;

        if (drawP > 0.68) {
          const tf = effA * Math.min(1, (drawP - 0.68) / 0.32 * 1.5);
          for (const tx of s.texts) {
            drawText(tx.text, tx.cx, tx.cy, tx.maxW, s.palette.text, tf, 16);
          }
        }
        continue;
      }

      if (s.type === 'star') {
        const tip = strokePath(s.pts, drawP, s.lineWidth, s.palette.stroke, effA);
        if (isDrawing && !activeTip) activeTip = tip;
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
          drawText(s.label, s.cx, s.cy + s.rad * 0.05, s.rad * 1.05, s.palette.text, textA, 13);
        }
        continue;
      }

      if (s.type === 'strokes') {
        let tip = null;
        const per = 1 / s.paths.length;
        for (let pi = 0; pi < s.paths.length; pi++) {
          const local = Math.max(0, Math.min(1, (drawP - pi * per) / per));
          if (local <= 0) continue;
          tip = strokePath(s.paths[pi], local, s.lineWidth, s.palette.stroke, effA);
        }
        if (isDrawing && !activeTip && tip) activeTip = tip;
        continue;
      }

      if (s.type === 'callout') {
        const tip = strokePath(s.pts, drawP, s.lineWidth, s.palette.stroke, effA);
        if (isDrawing && !activeTip) activeTip = tip;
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
          drawBoxText(s.label, x0, y0, ww, hh, s.palette.text, textA, 15);
        }
        continue;
      }

      if (s.type === 'text') {
        const textA = effA * Math.min(1, drawP * 1.5);
        drawText(s.text, s.x, s.y, W - 40, s.palette.text, textA, s.size, s.size >= 22);
        if (isDrawing && !activeTip) activeTip = [s.x + Math.min(ctx.measureText(s.text).width, W / 2), s.y];
        continue;
      }
    } catch (_e) {}
  }

  // Active pen cursor tracking
  if (activeTip) {
    updatePenTip(activeTip[0], activeTip[1], true);
  } else {
    updatePenTip(0, 0, false);
  }

  // Draw active explanation caption at the bottom
  let cap = null, capA = 0;
  for (const s of shapes) {
    if (s.say && t >= s.start) {
      cap = s.say;
      capA = t > s.holdUntil ? Math.max(0, 1 - (t - s.holdUntil) / s.fadeDur) : Math.min(1, (t - s.start) / 200);
    }
  }
  if (cap) drawCaption(cap, capA);

  ctx.globalAlpha = 1;

  if (shapes.length) {
    raf = requestAnimationFrame(draw);
  } else if (!idleSent) {
    idleSent = true;
    ctx.clearRect(0, 0, W, H);
    updatePenTip(0, 0, false);
    g.boardIdle?.();
  }
}

// Controls
closeBtn?.addEventListener('click', () => {
  shapes.length = 0;
  updatePenTip(0, 0, false);
  g.boardIdle?.();
});

clearBtn?.addEventListener('click', () => {
  shapes.length = 0;
  ctx.clearRect(0, 0, W, H);
  updatePenTip(0, 0, false);
  g.boardIdle?.();
});

document.addEventListener('keydown', (e) => {
  if (e.key === 'Escape') {
    shapes.length = 0;
    updatePenTip(0, 0, false);
    g.boardIdle?.();
  }
});

// Ensure custom font is ready before initial measure
if (document.fonts?.ready) {
  document.fonts.ready.then(() => { resize(); }).catch(() => { resize(); });
} else {
  resize();
}

if (g.onDrawCommands) g.onDrawCommands(({ commands }) => runDraw(commands || []));
