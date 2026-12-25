'use strict';
// Makes coast.bin, the coasts and large lakes that src-tauri/src/geo_map.rs compares with a
// picture of a map. Source: Natural Earth 1:10m "land" and "lakes" (public domain).
//
//   node src-tauri/data/make-coast.cjs [folder with the two .geojson files]
//
// Every ring flips land and water inside of it, so the rings may nest but never overlap.
// Layout, as one stream of bits, lowest bit first:
//   16 bits number of rings, then per ring
//   16 bits number of points, 17 bits x, 17 bits y of the first point (Web Mercator, the world
//   is 2^17 units wide), then the steps to the next points in groups of 32:
//   4 bits k, then for each step x and y as zigzag numbers in Rice code (n >> k ones, a zero,
//   the low k bits).

const fs = require('node:fs');
const path = require('node:path');

const RELEASE = 'v5.1.2';
const SOURCE = `https://raw.githubusercontent.com/nvkelso/natural-earth-vector/${RELEASE}/geojson/`;
const WORLD = 2 ** 17;
const TOLERANCE_KM = 0.6;      // how far a thinned coast may be from the original
const FAR_NORTH = [66, 3];     // above this latitude the tolerance grows by this factor
const MIN_LAND_KM2 = 4;
const MIN_LAKE_KM2 = 40;
const SOUTH_END = -60;         // Antarctica is left out: maps do not agree on its coast

const rad = Math.PI / 180;

async function layer(name) {
  const file = process.argv[2] && path.join(process.argv[2], `${name}.geojson`);
  const text = file ? fs.readFileSync(file, 'utf8') : await (await fetch(SOURCE + `${name}.geojson`)).text();
  return JSON.parse(text).features.flatMap(({ geometry: g }) => (g.type === 'Polygon' ? [g.coordinates] : g.coordinates));
}

function km2(ring) {
  let sum = 0;
  ring.forEach(([x1, y1], i) => {
    const [x2, y2] = ring[(i + 1) % ring.length];
    sum += (x2 - x1) * rad * (2 + Math.sin(y1 * rad) + Math.sin(y2 * rad));
  });
  return Math.abs(sum * 6371 ** 2 / 2);
}

function mercator([lon, lat]) {
  const s = Math.sin(Math.max(-85.05112878, Math.min(85.05112878, lat)) * rad);
  return [(lon + 180) / 360, 0.5 - Math.log((1 + s) / (1 - s)) / (4 * Math.PI)];
}

// Douglas-Peucker with a tolerance in kilometres on the ground.
function thin(points) {
  const north = Math.cos(FAR_NORTH[0] * rad);
  const tolerance = (y) => {
    const cos = 1 / Math.cosh(Math.PI * (1 - 2 * y));
    return TOLERANCE_KM * (cos < north && y < 0.5 ? FAR_NORTH[1] : 1) / (40075 * cos);
  };
  const keep = new Uint8Array(points.length);
  keep[0] = keep[points.length - 1] = 1;
  const open = [[0, points.length - 1]];
  while (open.length) {
    const [a, b] = open.pop();
    const [ax, ay] = points[a];
    const dx = points[b][0] - ax, dy = points[b][1] - ay, len = dx * dx + dy * dy;
    let worst = 1, at = 0;
    for (let i = a + 1; i < b; i++) {
      const px = points[i][0] - ax, py = points[i][1] - ay;
      const t = len ? Math.max(0, Math.min(1, (px * dx + py * dy) / len)) : 0;
      const off = Math.hypot(px - t * dx, py - t * dy) / tolerance(points[i][1]);
      if (off > worst) { worst = off; at = i; }
    }
    if (at) { keep[at] = 1; open.push([a, at], [at, b]); }
  }
  return points.filter((_, i) => keep[i]);
}

function inside([x, y], ring) {
  let odd = false;
  for (let i = 0, j = ring.length - 1; i < ring.length; j = i++) {
    const [xi, yi] = ring[i], [xj, yj] = ring[j];
    if ((yi > y) !== (yj > y) && x < (xj - xi) * (y - yi) / (yj - yi) + xi) odd = !odd;
  }
  return odd;
}

const box = (ring) => ring.reduce(([a, b, c, d], [x, y]) => [Math.min(a, x), Math.min(b, y), Math.max(c, x), Math.max(d, y)], [Infinity, Infinity, -Infinity, -Infinity]);
const apart = (a, b) => a[0] > b[2] || b[0] > a[2] || a[1] > b[3] || b[1] > a[3];

// The share of a grid of points inside `ring` that `test` accepts.
function share(ring, test) {
  const [x1, y1, x2, y2] = box(ring);
  let all = 0, yes = 0;
  for (let i = 1; i < 12; i++) for (let j = 1; j < 12; j++) {
    const p = [x1 + (x2 - x1) * i / 12, y1 + (y2 - y1) * j / 12];
    if (inside(p, ring)) { all++; if (test(p)) yes++; }
  }
  return all ? yes / all : 0;
}

class Bits {
  constructor() { this.bytes = []; this.fill = 0; }
  put(value, count) {
    for (let i = 0; i < count; i++) {
      if (this.fill % 8 === 0) this.bytes.push(0);
      this.bytes[this.fill >> 3] |= (Math.floor(value / 2 ** i) & 1) << (this.fill & 7);
      this.fill++;
    }
  }
  rice(value, k) {
    for (let n = Math.floor(value / 2 ** k); n > 0; n--) this.put(1, 1);
    this.put(0, 1);
    this.put(value % 2 ** k, k);
  }
}

const zigzag = (v) => (v < 0 ? -2 * v - 1 : 2 * v);

// The rings of a layer that are large enough, thinned. The first one of a polygon is its outline.
function polygons(rows, least) {
  return rows
    .filter(([outer]) => km2(outer) >= least && outer.some(([, lat]) => lat > SOUTH_END))
    .map((rings) => rings.filter((ring) => km2(ring) >= least).map((ring) => thin(ring.map(mercator))))
    .map((rings) => ({ rings, box: box(rings[0]) }));
}

async function main() {
  const land = polygons(await layer('ne_10m_land'), MIN_LAND_KM2);
  const lakes = polygons(await layer('ne_10m_lakes'), MIN_LAKE_KM2);

  // A lake counts only where there is land to flip, and only once.
  const size = ({ box: [x1, y1, x2, y2] }) => (x2 - x1) * (y2 - y1);
  const covers = ({ rings, box: b }, p) => !apart(b, [...p, ...p]) && rings.filter((ring) => inside(p, ring)).length % 2 === 1;
  const kept = [];
  let dropped = 0;
  for (const lake of lakes.sort((a, b) => size(b) - size(a))) {
    const outline = lake.rings[0];
    const twice = share(outline, (p) => kept.some((other) => covers(other, p))) > 0.5;
    if (twice || share(outline, (p) => land.some((l) => covers(l, p))) < 0.5) dropped++;
    else kept.push(lake);
  }

  const rings = [];
  for (const ring of [...land, ...kept].flatMap((polygon) => polygon.rings)) {
    const points = [];
    for (const [x, y] of ring) {
      const p = [Math.min(WORLD - 1, Math.round(x * WORLD)), Math.min(WORLD - 1, Math.round(y * WORLD))];
      const last = points[points.length - 1];
      if (!last || last[0] !== p[0] || last[1] !== p[1]) points.push(p);
    }
    const [first, last] = [points[0], points[points.length - 1]];
    if (points.length > 1 && first[0] === last[0] && first[1] === last[1]) points.pop();
    if (points.length > 2) rings.push(points);
  }

  const out = new Bits();
  out.put(rings.length, 16);
  for (const points of rings) {
    if (points.length >= 65536) throw new Error('ring too long');
    out.put(points.length, 16);
    out.put(points[0][0], 17);
    out.put(points[0][1], 17);
    for (let i = 1; i < points.length; i += 32) {
      const steps = [];
      for (let j = i; j < Math.min(i + 32, points.length); j++) steps.push(zigzag(points[j][0] - points[j - 1][0]), zigzag(points[j][1] - points[j - 1][1]));
      let k = 0, best = Infinity;
      for (let t = 0; t < 16; t++) {
        const bits = steps.reduce((sum, v) => sum + Math.floor(v / 2 ** t) + 1 + t, 0);
        if (bits < best) { best = bits; k = t; }
      }
      out.put(k, 4);
      for (const v of steps) out.rice(v, k);
    }
  }
  const file = path.join(__dirname, 'coast.bin');
  fs.writeFileSync(file, Buffer.from(out.bytes));
  console.log(`${rings.length} rings, ${rings.reduce((n, r) => n + r.length, 0)} points, ${dropped} lakes dropped, ${out.bytes.length} bytes -> ${file}`);
}

main();
