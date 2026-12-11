// Генератор пиксельной карты Европы 1936 года.
// Берёт контуры современных стран из пакета world-atlas, переносит их на сетку клеток,
// правит границы под 1936 год и делит страны на провинции по опорным точкам (seeds.mjs).
// Запуск:  npm run map   (результат: src/data/map.json — он уже лежит в репозитории)
import fs from 'node:fs';
import path from 'node:path';
import zlib from 'node:zlib';
import { createRequire } from 'node:module';
import { feature } from 'topojson-client';
import { SEEDS, MODERN_TO_1936, OVERRIDES, SEA_LINKS } from './seeds.mjs';

const require = createRequire(import.meta.url);
const topo = require('world-atlas/countries-50m.json');

const LON0 = -11, LAT1 = 70.5, LAT0 = 30, LON1 = 45;
const DLON = 0.25, DLAT = 0.15;
const COLS = Math.round((LON1 - LON0) / DLON);
const ROWS = Math.round((LAT1 - LAT0) / DLAT);
const KX = 0.62; // поправка на сжатие долготы

// --- современные страны как многоугольники ---
const fc = feature(topo, topo.objects.countries);
const countries = [];
for (const f of fc.features) {
  let polys = f.geometry.type === 'Polygon' ? [f.geometry.coordinates] : f.geometry.coordinates;
  // Контуры, пересекающие линию перемены дат (Россия), «разворачиваем»: отрицательные долготы +360
  polys = polys.map((p) => {
    const xs = p[0].map((q) => q[0]);
    if (Math.max(...xs) - Math.min(...xs) < 300) return p;
    return p.map((ring) => ring.map(([x, y]) => [x < 0 ? x + 360 : x, y]));
  });
  let minx = 1e9, miny = 1e9, maxx = -1e9, maxy = -1e9;
  for (const p of polys) for (const [x, y] of p[0]) {
    if (x < minx) minx = x; if (x > maxx) maxx = x; if (y < miny) miny = y; if (y > maxy) maxy = y;
  }
  if (maxx < LON0 || minx > LON1 || maxy < LAT0 || miny > LAT1) continue;
  const boxes = polys.map((p) => {
    let a = 1e9, b = 1e9, c = -1e9, d = -1e9;
    for (const [x, y] of p[0]) { if (x < a) a = x; if (x > c) c = x; if (y < b) b = y; if (y > d) d = y; }
    return [a, b, c, d];
  });
  countries.push({ name: f.properties.name, polys, boxes });
}

function inRing(x, y, ring) {
  let inside = false;
  for (let i = 0, j = ring.length - 1; i < ring.length; j = i++) {
    const [xi, yi] = ring[i], [xj, yj] = ring[j];
    if ((yi > y) !== (yj > y) && x < ((xj - xi) * (y - yi)) / (yj - yi) + xi) inside = !inside;
  }
  return inside;
}
function inPolygon(x, y, poly) {
  if (!inRing(x, y, poly[0])) return false;
  for (let k = 1; k < poly.length; k++) if (inRing(x, y, poly[k])) return false;
  return true;
}
function modernAt(x, y) {
  for (const c of countries) {
    for (let i = 0; i < c.polys.length; i++) {
      const b = c.boxes[i];
      if (x < b[0] || x > b[2] || y < b[1] || y > b[3]) continue;
      if (inPolygon(x, y, c.polys[i])) return c.name;
    }
  }
  return null;
}

// --- провинции ---
const provinces = [];
const byName = new Map();
for (const [code, list] of Object.entries(SEEDS)) {
  list.forEach((s, i) => {
    const [name, lon, lat, ind, pop, terr] = s;
    if (byName.has(name)) throw new Error('Повтор названия провинции: ' + name);
    const p = { id: provinces.length, name, country: code, lon, lat, ind, pop, terr: terr || 'p', capital: i === 0 };
    provinces.push(p);
    byName.set(name, p);
  });
}
const seedsByCountry = {};
for (const p of provinces) (seedsByCountry[p.country] ||= []).push(p);

// --- сетка ---
const OTHER = -2, SEA = -1;
const grid = new Int16Array(COLS * ROWS).fill(SEA);
const cellCountry = new Array(COLS * ROWS).fill(null);
const cellLon = (c) => LON0 + (c + 0.5) * DLON;
const cellLat = (r) => LAT1 - (r + 0.5) * DLAT;

for (let r = 0; r < ROWS; r++) {
  for (let c = 0; c < COLS; c++) {
    const lon = cellLon(c), lat = cellLat(r);
    const m = modernAt(lon, lat);
    if (!m) continue;
    cellCountry[r * COLS + c] = MODERN_TO_1936[m] || 'OTHER';
  }
}
for (const o of OVERRIDES) {
  for (let r = 0; r < ROWS; r++) {
    for (let c = 0; c < COLS; c++) {
      const cc = cellCountry[r * COLS + c];
      if (!cc || !o.from.includes(cc)) continue;
      if (inRing(cellLon(c), cellLat(r), o.poly)) cellCountry[r * COLS + c] = o.to;
    }
  }
}
function cellOf(lon, lat) {
  const c = Math.min(COLS - 1, Math.max(0, Math.floor((lon - LON0) / DLON)));
  const r = Math.min(ROWS - 1, Math.max(0, Math.floor((LAT1 - lat) / DLAT)));
  return [c, r];
}
// опорная точка всегда принадлежит своей провинции
const forced = new Set();
for (const p of provinces) {
  const [c, r] = cellOf(p.lon, p.lat);
  cellCountry[r * COLS + c] = p.country;
  grid[r * COLS + c] = p.id;
  forced.add(r * COLS + c);
}
for (let r = 0; r < ROWS; r++) {
  for (let c = 0; c < COLS; c++) {
    const i = r * COLS + c;
    if (forced.has(i)) continue;
    const cc = cellCountry[i];
    if (!cc) continue;
    const seeds = seedsByCountry[cc];
    if (!seeds) { grid[i] = OTHER; continue; }
    const lon = cellLon(c), lat = cellLat(r);
    let best = null, bd = 1e9;
    for (const s of seeds) {
      const dx = (lon - s.lon) * KX, dy = lat - s.lat;
      const d = dx * dx + dy * dy;
      if (d < bd) { bd = d; best = s; }
    }
    grid[i] = best.id;
  }
}

// убираем одиночные «острова-соринки» (клетка суши без суши вокруг), кроме опорных точек
for (let r = 0; r < ROWS; r++) for (let c = 0; c < COLS; c++) {
  const i = r * COLS + c;
  if (grid[i] === SEA || forced.has(i)) continue;
  let land = 0;
  for (const [dc, dr] of [[1, 0], [-1, 0], [0, 1], [0, -1]]) {
    const cc = c + dc, rr = r + dr;
    if (cc >= 0 && rr >= 0 && cc < COLS && rr < ROWS && grid[rr * COLS + cc] !== SEA) land++;
  }
  if (land === 0) grid[i] = SEA;
}

// --- метки, число клеток, соседи ---
const count = new Array(provinces.length).fill(0);
for (let i = 0; i < grid.length; i++) if (grid[i] >= 0) count[grid[i]]++;
for (const p of provinces) {
  p.ncells = count[p.id];
  // клетка метки: ближайшая к центру тяжести клетка внутри провинции
  let sx = 0, sy = 0, n = 0;
  for (let r = 0; r < ROWS; r++) for (let c = 0; c < COLS; c++) if (grid[r * COLS + c] === p.id) { sx += c; sy += r; n++; }
  const mx = sx / n, my = sy / n;
  let best = null, bd = 1e9;
  for (let r = 0; r < ROWS; r++) for (let c = 0; c < COLS; c++) {
    if (grid[r * COLS + c] !== p.id) continue;
    const d = (c - mx) ** 2 + (r - my) ** 2;
    if (d < bd) { bd = d; best = [c, r]; }
  }
  p.cx = best[0]; p.cy = best[1];
}
const nb = provinces.map(() => new Map());
function touch(a, b) {
  if (a < 0 || b < 0 || a === b) return;
  nb[a].set(b, (nb[a].get(b) || 0) + 1);
  nb[b].set(a, (nb[b].get(a) || 0) + 1);
}
for (let r = 0; r < ROWS; r++) for (let c = 0; c < COLS; c++) {
  const a = grid[r * COLS + c];
  if (c + 1 < COLS) touch(a, grid[r * COLS + c + 1]);
  if (r + 1 < ROWS) touch(a, grid[(r + 1) * COLS + c]);
}
const links = [];
for (const [a, b, days] of SEA_LINKS) {
  const pa = byName.get(a), pb = byName.get(b);
  if (!pa || !pb) throw new Error(`Морской переход: нет провинции ${a} или ${b}`);
  links.push([pa.id, pb.id, days]);
}
for (const p of provinces) p.neighbors = [...nb[p.id].keys()].sort((x, y) => x - y);

// --- RLE ---
const rle = [];
for (let i = 0; i < grid.length;) {
  let j = i;
  while (j < grid.length && grid[j] === grid[i]) j++;
  rle.push(grid[i], j - i);
  i = j;
}

const out = {
  cols: COLS, rows: ROWS, lon0: LON0, lat1: LAT1, dlon: DLON, dlat: DLAT,
  provinces: provinces.map((p) => ({
    id: p.id, name: p.name, country: p.country, ind: p.ind, pop: p.pop, terr: p.terr,
    capital: p.capital, cx: p.cx, cy: p.cy, ncells: p.ncells, neighbors: p.neighbors,
  })),
  links,
  rle,
};
const dest = path.resolve('src/data/map.json');
fs.mkdirSync(path.dirname(dest), { recursive: true });
fs.writeFileSync(dest, JSON.stringify(out));
console.log(`Карта ${COLS}x${ROWS}, провинций: ${provinces.length}, файл: ${dest} (${(fs.statSync(dest).size / 1024).toFixed(0)} КБ)`);
const tiny = provinces.filter((p) => p.ncells < 3);
if (tiny.length) console.log('Совсем маленькие провинции:', tiny.map((p) => `${p.name}(${p.ncells})`).join(', '));
const isolated = provinces.filter((p) => p.neighbors.length === 0 && !links.some((l) => l[0] === p.id || l[1] === p.id));
if (isolated.length) console.log('Без соседей:', isolated.map((p) => p.name).join(', '));

// --- отладочная картинка (PNG) ---
if (process.argv.includes('--png')) {
  const colors = {};
  const palette = { GER: [90, 90, 90], SOV: [190, 60, 60], FRA: [60, 90, 190], GBR: [200, 100, 130], ITA: [60, 150, 80], POL: [220, 120, 150], ESP: [220, 170, 40], TUR: [150, 110, 60] };
  const S = 3;
  const W = COLS * S, H = ROWS * S;
  const raw = Buffer.alloc((W * 3 + 1) * H);
  const colOf = (id) => {
    if (id === SEA) return [30, 60, 110];
    if (id === OTHER) return [110, 110, 110];
    const p = provinces[id];
    let base = palette[p.country];
    if (!base) { let h = 0; for (const ch of p.country) h = (h * 31 + ch.charCodeAt(0)) >>> 0; base = [80 + (h % 150), 80 + ((h >> 3) % 150), 80 + ((h >> 6) % 150)]; }
    const sh = ((id * 37) % 40) - 20;
    return base.map((v) => Math.max(0, Math.min(255, v + sh)));
  };
  for (let y = 0; y < H; y++) {
    raw[y * (W * 3 + 1)] = 0;
    for (let x = 0; x < W; x++) {
      const c = Math.floor(x / S), r = Math.floor(y / S);
      const id = grid[r * COLS + c];
      let col = colOf(id);
      const right = c + 1 < COLS ? grid[r * COLS + c + 1] : id;
      const down = r + 1 < ROWS ? grid[(r + 1) * COLS + c] : id;
      if ((x % S === S - 1 && right !== id) || (y % S === S - 1 && down !== id)) {
        const other = x % S === S - 1 && right !== id ? right : down;
        const same = id >= 0 && other >= 0 && provinces[id].country === provinces[other].country;
        if (id >= 0 || other >= 0) col = same ? col.map((v) => v * 0.7) : [20, 20, 20];
      }
      raw.set(col, y * (W * 3 + 1) + 1 + x * 3);
    }
  }
  const crcT = new Int32Array(256).map((_, n) => { let c = n; for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1; return c; });
  const crc = (b) => { let c = -1; for (const x of b) c = crcT[(c ^ x) & 255] ^ (c >>> 8); return (c ^ -1) >>> 0; };
  const chunk = (t, d) => { const l = Buffer.alloc(4); l.writeUInt32BE(d.length); const td = Buffer.concat([Buffer.from(t), d]); const cr = Buffer.alloc(4); cr.writeUInt32BE(crc(td)); return Buffer.concat([l, td, cr]); };
  const ihdr = Buffer.alloc(13); ihdr.writeUInt32BE(W, 0); ihdr.writeUInt32BE(H, 4); ihdr[8] = 8; ihdr[9] = 2;
  const png = Buffer.concat([Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]), chunk('IHDR', ihdr), chunk('IDAT', zlib.deflateSync(raw)), chunk('IEND', Buffer.alloc(0))]);
  fs.writeFileSync('/tmp/map-debug.png', png);
  console.log('Отладочная картинка: /tmp/map-debug.png');
}
