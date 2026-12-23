// Проверка карты: связность, соседи, реки, столицы, размеры провинций.
// Генератор вызывает её сам перед записью. Отдельно: npm run map:check  (или -- другой-файл.json)
import fs from 'node:fs';
import { fileURLToPath } from 'node:url';
import { CITIES } from './cities_1936.mjs';
import { unpack } from './preview-map.mjs';
import { around, components, stretch } from './util.mjs';

const MIN_CELLS = 160; // обычная провинция не меньше этого, если она не остров и не единственная в области
const MAX_CELLS = 3600;
const PROVINCES = [1000, 1500];

/** Проверяет карту. rivers: клетки рек (2 главная река), если генератор их знает. */
export function checkMap(map, rivers = null) {
  const errors = [], warnings = [];
  const fail = (ok, text) => { if (!ok) errors.push(text); };
  const cells = unpack(map.rle, map.cols * map.rows);
  const river = rivers || unpack(map.river, map.cols * map.rows);
  const P = map.provinces, A = map.areas;
  const own = P.map(() => []);
  cells.forEach((v, i) => { if (v >= 0) own[v].push(i); });
  const title = (p) => `${A[p.area].name}, ${p.city ? 'город ' + p.city : 'провинция ' + p.id} (${own[p.id].length} кл.)`;

  fail(P.length >= PROVINCES[0] && P.length <= PROVINCES[1], `провинций ${P.length}, нужно от ${PROVINCES[0]} до ${PROVINCES[1]}`);

  // ---------- области ----------
  for (const a of A) {
    fail(a.provinces.length > 0, `область ${a.name} пуста`);
    fail(a.provinces.includes(a.seat), `${a.name}: главная провинция не из этой области`);
    fail(!a.capital || P[a.seat].city, `${a.name}: столица страны не город`);
  }
  for (const code of new Set(A.map((a) => a.country))) {
    const capitals = A.filter((a) => a.country === code && a.capital).length;
    fail(capitals === 1, `${code}: столичных областей ${capitals}, нужна одна`);
  }
  for (const [code, list] of Object.entries(CITIES)) for (const [name] of list) {
    const found = P.filter((p) => p.city === name);
    fail(found.length === 1, `город ${name}: на карте ${found.length} раз`);
    for (const p of found) fail(A[p.area].country === code, `город ${name} оказался у ${A[p.area].country}, а не у ${code}`);
  }

  // ---------- соседи ----------
  const adj = P.map((p) => new Set(p.neighbors));
  for (const p of P) {
    fail(own[p.id].length === p.ncells && p.ncells > 0, `${title(p)}: записано клеток ${p.ncells}`);
    fail(cells[p.cy * map.cols + p.cx] === p.id, `${title(p)}: подпись вне провинции`);
    fail(A[p.area].provinces.includes(p.id), `${title(p)}: нет в списке своей области`);
    for (const q of p.neighbors) fail(P[q].neighbors.includes(p.id), `${title(p)}: сосед ${q} не знает о ней`);
    for (const q of p.rivers) {
      fail(p.neighbors.includes(q), `${title(p)}: река на границе с ${q}, но они не соседи`);
      fail(P[q].rivers.includes(p.id), `${title(p)}: река с ${q} записана только с одной стороны`);
    }
  }
  for (const [x, y] of map.links) { adj[x].add(y); adj[y].add(x); }
  const reached = new Set([0]);
  for (const p of reached) for (const q of adj[p]) reached.add(q);
  for (const p of P) if (!reached.has(p.id)) errors.push(`${title(p)}: сюда нельзя дойти ни по суше, ни по морю`);

  // ---------- размеры и форма ----------
  let long = 0;
  for (const p of P) {
    const list = own[p.id];
    const parts = components(list);
    for (const part of parts.slice(1)) {
      if (part.some((i) => around(i).some((j) => cells[j] >= 0 && cells[j] !== p.id))) errors.push(`${title(p)}: карман из ${part.length} кл. оторван от неё на суше`);
    }
    if (p.city) { if (list.length < 20) warnings.push(`${title(p)}: город тесный`); continue; }
    // меньше порога можно острову (нет соседей по суше кроме городов) и единственной обычной провинции области
    const alone = A[p.area].provinces.filter((q) => !P[q].city).length === 1 || p.neighbors.every((q) => P[q].city);
    fail(list.length >= MIN_CELLS || alone, `${title(p)}: слишком мелкая`);
    fail(list.length <= MAX_CELLS, `${title(p)}: слишком большая`);
    const s = stretch(parts[0]);
    if (s > 3.2) { long++; warnings.push(`${title(p)}: вытянута в ${s.toFixed(1)} раза`); }
  }

  // ---------- реки ----------
  const near = [0, 0, 0], total = [0, 0, 0];
  river.forEach((v, i) => {
    if (!v) return;
    total[v]++;
    if (around(i).some((j) => cells[j] !== cells[i] || around(j).some((k) => cells[k] !== cells[i]))) near[v]++; // граница не дальше двух клеток
  });
  const percent = (a, b) => (b ? Math.round((100 * a) / b) : 0);
  const share = percent(near[1] + near[2], total[1] + total[2]);
  fail(share >= 60, `у границ провинций только ${share}% речных клеток, нужно от 60%`);

  const count = (t) => P.filter((p) => p.terr === t).length;
  const sizes = P.filter((p) => !p.city).map((p) => p.ncells).sort((a, b) => a - b);
  const summary = [
    `Карта ${map.cols}x${map.rows}: областей ${A.length}, провинций ${P.length}`,
    `  рельеф: равнин ${count('p')}, лесов ${count('f')}, гор ${count('m')}, болот ${count('s')}, пустынь ${count('d')}, городов ${count('c')}`,
    `  размер обычной провинции: от ${sizes[0]} до ${sizes.at(-1)} клеток, в середине списка ${sizes[sizes.length >> 1]}; вытянутых ${long}`,
    `  реки: границ по рекам ${P.reduce((s, p) => s + p.rivers.length, 0) / 2}, у границ лежит ${share}% речных клеток` +
      (total[2] ? ` (главные реки ${percent(near[2], total[2])}%)` : ''),
    `  морских переходов ${map.links.length}, ошибок ${errors.length}, заметок ${warnings.length}`,
  ].join('\n');
  return { errors, warnings, summary };
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const { errors, warnings, summary } = checkMap(JSON.parse(fs.readFileSync(process.argv[2] || 'data/map.json', 'utf8')));
  console.log(summary);
  for (const w of warnings) console.log('  заметка:', w);
  for (const e of errors) console.error('  ОШИБКА:', e);
  process.exit(errors.length ? 1 : 0);
}
