// Общие помощники генератора карты: сетка, соседние клетки, многоугольники, куча, запись файла.
import fs from 'node:fs';
import { GRID } from './grid.mjs';

export const { cols: COLS, rows: ROWS } = GRID;
export const N = COLS * ROWS;

// ---------- клетки и координаты ----------
export const cellLon = (c) => GRID.lon0 + (c + 0.5) * GRID.dlon;
export const cellLat = (r) => GRID.lat1 - (r + 0.5) * GRID.dlat;
/** Колонка и строка клетки, в которую попадает точка (долгота, широта). */
export function cellOf(lon, lat) {
  const c = Math.min(COLS - 1, Math.max(0, Math.floor((lon - GRID.lon0) / GRID.dlon)));
  const r = Math.min(ROWS - 1, Math.max(0, Math.floor((GRID.lat1 - lat) / GRID.dlat)));
  return [c, r];
}
export const colOf = (i) => i % COLS;
export const rowOf = (i) => (i / COLS) | 0;
/** Точка внутри карты. */
export const onMap = (lon, lat) => lon >= GRID.lon0 && lon < GRID.lon1 && lat > GRID.lat0 && lat <= GRID.lat1;

/** Четыре соседа каждой клетки по сторонам. */
export function around(i) {
  const c = i % COLS, out = [];
  if (c + 1 < COLS) out.push(i + 1);
  if (c > 0) out.push(i - 1);
  if (i + COLS < N) out.push(i + COLS);
  if (i >= COLS) out.push(i - COLS);
  return out;
}

/** Связные куски из клеток (по сторонам), от большого к маленькому. */
export function components(cells) {
  const free = new Set(cells), out = [];
  for (const start of cells) {
    if (!free.delete(start)) continue;
    const comp = [start];
    for (let k = 0; k < comp.length; k++) for (const j of around(comp[k])) if (free.delete(j)) comp.push(j);
    out.push(comp);
  }
  return out.sort((a, b) => b.length - a.length);
}

/** Клетка из списка, ближайшая к точке (x, y) в клетках сетки. */
export function nearestCell(cells, x, y) {
  let best = cells[0], bd = Infinity;
  for (const i of cells) {
    const d = (colOf(i) - x) ** 2 + (rowOf(i) - y) ** 2;
    if (d < bd) { bd = d; best = i; }
  }
  return best;
}

/** Средняя точка списка клеток. */
export function centroid(cells) {
  let x = 0, y = 0;
  for (const i of cells) { x += colOf(i); y += rowOf(i); }
  return [x / cells.length, y / cells.length];
}

/** Насколько список клеток вытянут: 1 круг или квадрат, 3 полоса втрое длиннее своей ширины. */
export function stretch(cells) {
  let mx = 0, my = 0;
  for (const i of cells) { mx += colOf(i) / cells.length; my += rowOf(i) / cells.length; }
  let xx = 0, yy = 0, xy = 0;
  for (const i of cells) { const x = colOf(i) - mx, y = rowOf(i) - my; xx += x * x; yy += y * y; xy += x * y; }
  const mid = (xx + yy) / 2, diff = Math.hypot((xx - yy) / 2, xy);
  return Math.sqrt((mid + diff) / Math.max(1e-9, mid - diff));
}

// ---------- многоугольники ----------
/** Вызывает paint(клетка) для всех клеток, чей центр внутри многоугольников [[кольцо, дырка, ...], ...]. */
export function fillPolygons(polys, paint) {
  for (const rings of polys) {
    let lo = Infinity, hi = -Infinity;
    for (const [, y] of rings[0]) { lo = Math.min(lo, y); hi = Math.max(hi, y); }
    const r0 = Math.max(0, Math.floor((GRID.lat1 - hi) / GRID.dlat) - 1);
    const r1 = Math.min(ROWS - 1, Math.ceil((GRID.lat1 - lo) / GRID.dlat) + 1);
    for (let r = r0; r <= r1; r++) {
      // где широта этой строки пересекает стороны многоугольника
      const lat = cellLat(r), xs = [];
      for (const ring of rings) for (let k = 0, j = ring.length - 1; k < ring.length; j = k++) {
        const [ax, ay] = ring[k], [bx, by] = ring[j];
        if ((ay > lat) !== (by > lat)) xs.push(ax + ((bx - ax) * (lat - ay)) / (by - ay));
      }
      xs.sort((a, b) => a - b);
      for (let k = 0; k + 1 < xs.length; k += 2) {
        const c0 = Math.max(0, Math.ceil((xs[k] - GRID.lon0) / GRID.dlon - 0.5));
        const c1 = Math.min(COLS - 1, Math.floor((xs[k + 1] - GRID.lon0) / GRID.dlon - 0.5));
        for (let c = c0; c <= c1; c++) paint(r * COLS + c);
      }
    }
  }
}

// ---------- куча (очередь с приоритетом) ----------
export class Heap {
  constructor() { this.k = []; this.v = []; }
  get size() { return this.k.length; }
  push(key, val) {
    const k = this.k, v = this.v;
    let i = k.length;
    k.push(key); v.push(val);
    while (i > 0) {
      const p = (i - 1) >> 1;
      if (k[p] <= key) break;
      k[i] = k[p]; v[i] = v[p]; i = p;
    }
    k[i] = key; v[i] = val;
  }
  pop() {
    const k = this.k, v = this.v, top = v[0], lastK = k.pop(), lastV = v.pop(), n = k.length;
    if (n) {
      let i = 0;
      for (;;) {
        let l = 2 * i + 1;
        if (l >= n) break;
        if (l + 1 < n && k[l + 1] < k[l]) l++;
        if (k[l] >= lastK) break;
        k[i] = k[l]; v[i] = v[l]; i = l;
      }
      k[i] = lastK; v[i] = lastV;
    }
    return top;
  }
}

// ---------- запись ----------
/** Записывает файл целиком сразу: никто не прочитает его наполовину записанным. */
export function writeAtomic(file, text) {
  const tmp = `${file}.${process.pid}.tmp`;
  fs.writeFileSync(tmp, text);
  fs.renameSync(tmp, file);
}
