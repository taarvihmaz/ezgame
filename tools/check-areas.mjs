// Проверка и картинка областей: node tools/check-areas.mjs GER [ещё файлы] [--out /tmp/ger.png] [--box лон0,шир0,лон1,шир1]
// На картинке области цветом, белые линии границы современных районов (подсказка), сетка через 1 градус.
import fs from 'node:fs';
import { execFileSync } from 'node:child_process';
import { PNG } from 'pngjs';
import { country, nuts3, admin1 } from './countries.mjs';
import { paintAreas, readAreaFiles } from './areas.mjs';
import { GRID } from './grid.mjs';
import { COLS, N, ROWS, cellOf, centroid, colOf, components, rowOf } from './util.mjs';

const args = process.argv.slice(2);
const option = (name) => { const k = args.indexOf(name); return k >= 0 ? args.splice(k, 2)[1] : null; };
const out = option('--out') || '/tmp/areas.png';
const box = option('--box');
const files = readAreaFiles(args.length ? args : null);
if (!files.length) throw new Error('Нет таких файлов в tools/areas');
const { list, owner, problems } = paintAreas(files);

const cells = list.map(() => []);
for (let i = 0; i < N; i++) if (owner[i] >= 0) cells[owner[i]].push(i);
list.forEach((a, k) => {
  const own = cells[k];
  if (!own.length) { problems.push(`${a.name}: пустая область`); return; }
  const pieces = components(own);
  const [c, r] = cellOf(...a.seed);
  if (owner[r * COLS + c] !== k) problems.push(`${a.name}: опорная точка seed не внутри области`);
  if (own.length < 240) problems.push(`${a.name}: всего ${own.length} клеток, мельче провинции`);
  console.log(`${a.name.padEnd(26)} клеток ${String(own.length).padStart(5)}, провинций примерно ${Math.max(1, Math.round(own.length / 1320))}, кусков ${pieces.length}${pieces.length > 1 ? ' (' + pieces.slice(1, 5).map((p) => p.length).join(', ') + ')' : ''}`);
});
for (const f of files) {
  const caps = f.areas.filter((a) => a.capital).length;
  if (caps > 1) problems.push(`${f.file}: столичных областей ${caps}`);
}
console.log(problems.length ? 'ЗАМЕЧАНИЯ:\n  ' + problems.join('\n  ') : 'Замечаний нет.');

// ---------- картинка ----------
let c0 = COLS, c1 = 0, r0 = ROWS, r1 = 0;
if (box) {
  const [a, b, c, d] = box.split(',').map(Number);
  [c0, r1] = cellOf(a, b); [c1, r0] = cellOf(c, d);
} else {
  for (const own of cells) for (const i of own) { c0 = Math.min(c0, colOf(i)); c1 = Math.max(c1, colOf(i)); r0 = Math.min(r0, rowOf(i)); r1 = Math.max(r1, rowOf(i)); }
  c0 = Math.max(0, c0 - 4); r0 = Math.max(0, r0 - 4); c1 = Math.min(COLS - 1, c1 + 4); r1 = Math.min(ROWS - 1, r1 + 4);
}
const S = Math.max(2, Math.min(10, Math.floor(1500 / Math.max(c1 - c0, r1 - r0))));
const png = new PNG({ width: (c1 - c0 + 1) * S, height: (r1 - r0 + 1) * S });
const hue = (k) => { const h = (k * 137.5) % 360, f = (n) => { const x = (n + h / 30) % 12; return Math.round(255 * (0.62 - 0.28 * Math.max(-1, Math.min(x - 3, 9 - x, 1)))); }; return [f(0), f(8), f(4)]; };
const at = (arr, c, r) => (c < COLS && r < ROWS ? arr[r * COLS + c] : -1);
for (let y = 0; y < png.height; y++) for (let x = 0; x < png.width; x++) {
  const c = c0 + ((x / S) | 0), r = r0 + ((y / S) | 0), i = r * COLS + c;
  let color = !country[i] ? [40, 70, 110] : owner[i] < 0 ? [90, 90, 90] : hue(owner[i]);
  const edgeX = x % S === S - 1, edgeY = y % S === S - 1;
  for (const [edge, j] of [[edgeX, i + 1], [edgeY, i + COLS]]) {
    if (!edge || j >= N || !country[i]) continue;
    if (owner[j] !== owner[i] || country[j] !== country[i]) color = [0, 0, 0];
    else if (owner[i] >= 0 && (nuts3[i] !== nuts3[j] || (!nuts3[i] && admin1[i] !== admin1[j]))) color = [235, 235, 235];
  }
  // сетка через градус
  const lon = GRID.lon0 + (c + 0.5) * GRID.dlon, lat = GRID.lat1 - (r + 0.5) * GRID.dlat;
  if ((x % S === 0 && Math.floor(lon) !== Math.floor(lon - GRID.dlon)) || (y % S === 0 && Math.floor(lat) !== Math.floor(lat + GRID.dlat))) color = color.map((v) => Math.round(v * 0.75));
  const o = (y * png.width + x) * 4;
  [png.data[o], png.data[o + 1], png.data[o + 2], png.data[o + 3]] = [...color, 255];
}
fs.writeFileSync(out, PNG.sync.write(png));
// подписи рисует ImageMagick, если он есть
try {
  const text = ['-font', 'DejaVu-Sans-Bold', '-pointsize', '13', '-fill', 'white', '-undercolor', '#000000a0'];
  list.forEach((a, k) => {
    if (!cells[k].length) return;
    const [x, y] = centroid(components(cells[k])[0]);
    if (x < c0 || x > c1 || y < r0 || y > r1) return;
    text.push('-annotate', `+${Math.round(Math.max(0, (x - c0) * S - a.name.length * 4))}+${Math.round((y - r0) * S)}`, a.name);
  });
  text.push('-fill', 'yellow', '-pointsize', '11');
  for (let lon = Math.ceil(GRID.lon0 + c0 * GRID.dlon); lon < GRID.lon0 + c1 * GRID.dlon; lon++) text.push('-annotate', `+${Math.round((cellOf(lon + 1e-6, 50)[0] - c0) * S)}+11`, String(lon));
  for (let lat = Math.ceil(GRID.lat1 - r1 * GRID.dlat); lat < GRID.lat1 - r0 * GRID.dlat; lat++) text.push('-annotate', `+0+${Math.round((cellOf(0, lat)[1] - r0) * S)}`, String(lat));
  execFileSync('convert', [out, ...text, out]);
} catch (e) { console.log('Без подписей:', e.message.split('\n')[0]); }
console.log('Картинка:', out);
