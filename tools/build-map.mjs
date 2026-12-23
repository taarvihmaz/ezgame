// Генератор пиксельной карты Европы 1936 года.
//  1. Современные страны и регионы (tools/data/admin1) раскладываются по сетке и правятся под 1936 год (seeds.mjs).
//  2. Страны делятся на ОБЛАСТИ по административному делению 1936 года (tools/areas).
//  3. Каждая область режется на ПРОВИНЦИИ: города (cities_1936.mjs) становятся отдельными провинциями,
//     остальное сначала режется по главным рекам, потом делится на куски примерно равного размера.
//  4. Каждой провинции даётся рельеф: горы по высотам, леса, болота и пустыни по зонам (terrain_zones.mjs).
//  5. Реки идут по границам провинций и запоминаются для боёв.
// Запуск: npm run map  (результат: data/map.json, он уже лежит в репозитории)
// Другой файл результата: npm run map -- /tmp/map.json
// Высоты, реки и регионы берутся из tools/data (их скачивает tools/fetch-data.mjs).
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import zlib from 'node:zlib';
import { SEA_LINKS } from './seeds.mjs';
import { country, OTHER_CODE, admin1 } from './countries.mjs';
import { paintAreas, readAreaFiles } from './areas.mjs';
import { GRID } from './grid.mjs';
import { CITIES } from './cities_1936.mjs';
import { FOREST, MARSH, DESERT, EXTRA_RIVERS, isMainRiver } from './terrain_zones.mjs';
import { checkMap } from './check-map.mjs';
import { COLS, ROWS, N, Heap, around, cellLat, cellLon, cellOf, centroid, colOf, components, fillPolygons, nearestCell, onMap, rowOf, stretch, writeAtomic } from './util.mjs';

const DEST = path.resolve(process.argv[2] || 'data/map.json');

const TARGET = 1320; // примерно столько клеток в одной обычной провинции
const SMALL = 280; // обычные провинции меньше этого приклеиваются к соседней
const KX = 0.62; // на этих широтах градус долготы короче градуса широты

const SEA = -1, OTHER = -2;

// ---------- 1. страны и области ----------
const elev = zlib.gunzipSync(fs.readFileSync('tools/data/elevation.bin.gz')); // шаг 20 м

// исторические области 1936 года: у каждой клетки своя (tools/areas)
const painted = paintAreas(readAreaFiles());
const soft = painted.problems.filter((p) => / клеток рядом /.test(p)); // карту собрать можно, но сказать об этом надо
const hard = painted.problems.filter((p) => !soft.includes(p));
if (hard.length) throw new Error('Области: ' + hard.join('; '));
const areas = painted.list.map((a, id) => {
  const [c, r] = cellOf(...a.seed);
  return { id, name: a.name, country: a.country, capital: !!a.capital, seed: r * COLS + c, cells: [] };
});
const areaByName = new Map(areas.map((a) => [a.name, a]));

// Обрывки стран после правок границ (меньше 160 клеток, окружены чужой сушей) отдаём соседу, с которым граница длиннее.
{
  // Сначала самые мелкие: иначе остров целиком уйдёт к чужой клетке, прилипшей к его краю.
  const seeds = new Set(areas.map((a) => a.seed));
  for (const limit of [8, 160]) {
    const seen = new Uint8Array(N);
    for (let start = 0; start < N; start++) {
      if (!country[start] || seen[start]) continue;
      const comp = [start];
      seen[start] = 1;
      const border = new Map();
      for (let k = 0; k < comp.length; k++) for (const j of around(comp[k])) {
        if (!country[j]) continue;
        if (country[j] !== country[start]) border.set(country[j], (border.get(country[j]) || 0) + 1);
        else if (!seen[j]) { seen[j] = 1; comp.push(j); }
      }
      if (comp.length >= limit || comp.some((i) => seeds.has(i))) continue;
      if (border.size) {
        const [to] = [...border].sort((x, y) => y[1] - x[1])[0];
        for (const i of comp) country[i] = to;
      } else if (comp.length < 8) {
        for (const i of comp) country[i] = null; // островок в несколько клеток на карте только мешает
      }
    }
  }
}

// ---------- реки ----------
const river = new Uint8Array(N); // 0 нет реки, 1 обычная, 2 главная
for (const r of [...JSON.parse(fs.readFileSync('tools/data/rivers.json', 'utf8')), ...EXTRA_RIVERS]) {
  const weight = isMainRiver(r) ? 2 : 1;
  for (let k = 1; k < r.line.length; k++) {
    const [x0, y0] = r.line[k - 1], [x1, y1] = r.line[k];
    const steps = Math.ceil(Math.max(Math.abs(x1 - x0) / GRID.dlon, Math.abs(y1 - y0) / GRID.dlat) * 3) + 1;
    for (let s = 0; s <= steps; s++) {
      const x = x0 + ((x1 - x0) * s) / steps, y = y0 + ((y1 - y0) * s) / steps;
      if (!onMap(x, y)) continue;
      const [c, rr] = cellOf(x, y);
      const i = rr * COLS + c;
      if (country[i] && country[i] !== OTHER_CODE) river[i] = Math.max(river[i], weight);
    }
  }
}

// Делаем реки тоньше: угловая клетка между двумя соседними по диагонали лишняя, без неё линия не рвётся.
for (let i = 0; i < N; i++) {
  if (!river[i]) continue;
  const c = colOf(i), r = rowOf(i);
  const wet = (dc, dr) => c + dc >= 0 && c + dc < COLS && r + dr >= 0 && r + dr < ROWS && river[(r + dr) * COLS + c + dc] >= river[i];
  const right = wet(1, 0), left = wet(-1, 0), down = wet(0, 1), up = wet(0, -1);
  if (right !== left && up !== down) river[i] = 0;
}

// ---------- рельеф клеток ----------
const zone = new Array(N).fill('p');
const paintBoxes = (boxes, t) => fillPolygons(boxes.map(([a, b, c, d]) => [[[a, b], [c, b], [c, d], [a, d]]]), (i) => { zone[i] = t; });
fillPolygons(DESERT.map((p) => [p]), (i) => { zone[i] = 'd'; });
paintBoxes(FOREST, 'f');
paintBoxes(MARSH, 's');

// Горная клетка: в округе примерно 15 км большой перепад высот. Высокая, но ровная местность
// (Анатолийское плоскогорье, Месета) горами не считается. Северные горы (Судеты, Рудные, Шотландия) старые
// и сглаженные, поэтому к северу от Альп порог ниже.
const RADIUS = 6;
const relief = (i) => (cellLat(rowOf(i)) > 47.2 ? 18 : 32); // перепад в шагах по 20 м: 360 и 640 м
let rugged = new Uint8Array(N);
for (let i = 0; i < N; i++) {
  if (!country[i]) continue;
  const c = colOf(i), r = rowOf(i);
  let lo = 255, hi = 0;
  for (let dr = -RADIUS; dr <= RADIUS; dr++) for (let dc = -RADIUS; dc <= RADIUS; dc++) {
    const cc = c + dc, rr = r + dr;
    if (dc * dc + dr * dr > RADIUS * RADIUS + 1 || cc < 0 || rr < 0 || cc >= COLS || rr >= ROWS) continue;
    const e = elev[rr * COLS + cc];
    if (e < lo) lo = e;
    if (e > hi) hi = e;
  }
  if (zone[i] === 'f' && elev[i] * 20 < 650 && (hi - lo) * 20 < 500) continue; // лесистые холмы (Арденны, Айфель) это лес
  // равнина у подножия гор тоже видит перепад, поэтому сама клетка должна быть заметно выше низа
  if (hi - lo >= relief(i) && elev[i] - lo >= relief(i) * 0.3) rugged[i] = 1;
}
// сглаживаем: узкие долины внутри гор тоже горы, одинокие холмы не горы
for (let pass = 0; pass < 3; pass++) {
  const next = rugged.slice();
  for (let i = 0; i < N; i++) {
    if (!country[i]) continue;
    const c = colOf(i), r = rowOf(i);
    let yes = 0, all = 0;
    for (let dr = -2; dr <= 2; dr++) for (let dc = -2; dc <= 2; dc++) {
      const j = (r + dr) * COLS + c + dc;
      if (c + dc < 0 || c + dc >= COLS || r + dr < 0 || r + dr >= ROWS || !country[j]) continue;
      all++;
      yes += rugged[j];
    }
    next[i] = yes * 2 > all ? 1 : 0;
  }
  rugged = next;
}
for (let i = 0; i < N; i++) if (rugged[i] && zone[i] !== 's') zone[i] = 'm';

// ---------- рост областей и провинций ----------
// шум, чтобы границы выглядели живыми, а не по линейке (одинаковый при каждом запуске)
const noise = new Float32Array(N);
{
  let h = 123456789;
  for (let i = 0; i < N; i++) { h ^= h << 13; h ^= h >>> 17; h ^= h << 5; noise[i] = (h >>> 0) / 4294967296; }
  // половина шума общая на пятно 4x4 клетки: граница петляет, а не просто щербатая
  const own = noise.slice();
  for (let i = 0; i < N; i++) noise[i] = (own[i] + own[(rowOf(i) & ~3) * COLS + (colOf(i) & ~3)]) / 2;
}
const DIRS8 = [[1, 0, 1], [-1, 0, 1], [0, 1, 1], [0, -1, 1], [1, 1, 1.42], [1, -1, 1.42], [-1, 1, 1.42], [-1, -1, 1.42]];
const growCost = new Float64Array(N), growOwner = new Int32Array(N), growSeen = new Int32Array(N), growDone = new Int32Array(N);
let growRun = 0;
/**
 * Рост от опорных клеток по суше: каждая разрешённая клетка достаётся тому, кому до неё дешевле дойти.
 * Перейти реку, подняться на хребет или выйти из своего региона дорого, поэтому границы сами ложатся на них.
 * sources: [[клетка, метка], ...], allowed: можно ли занять клетку, cost: цены { river, main, region, relief }.
 * Возвращает список [клетка, метка].
 */
function grow(sources, allowed, cost) {
  const run = ++growRun, heap = new Heap(), out = [];
  for (const [i, label] of sources) { growCost[i] = 0; growSeen[i] = run; growOwner[i] = label; heap.push(0, i); }
  while (heap.size) {
    const i = heap.pop();
    if (growDone[i] === run) continue;
    growDone[i] = run;
    out.push([i, growOwner[i]]);
    const c = colOf(i), r = rowOf(i);
    for (const [dc, dr, len] of DIRS8) {
      const cc = c + dc, rr = r + dr;
      if (cc < 0 || rr < 0 || cc >= COLS || rr >= ROWS) continue;
      const j = rr * COLS + cc;
      if (growDone[j] === run || !allowed(j)) continue;
      const s1 = r * COLS + cc, s2 = rr * COLS + c;
      // наискосок нельзя перескочить воду, а реку можно только за полную цену
      if (dc && dr && !allowed(s1) && !allowed(s2)) continue;
      let wet = river[j];
      if (dc && dr && !wet && river[s1] && river[s2]) wet = Math.min(river[s1], river[s2]);
      let d = growCost[i] + len * (0.6 + 0.8 * noise[j]) + Math.abs(elev[j] - elev[i]) * 0.15;
      if (wet > river[i]) d += wet === 2 ? cost.main : cost.river;
      if (admin1[j] !== admin1[i]) d += cost.region;
      if (rugged[j] !== rugged[i]) d += cost.relief;
      if (growSeen[j] === run && d >= growCost[j]) continue;
      growSeen[j] = run; growCost[j] = d; growOwner[j] = growOwner[i];
      heap.push(d, j);
    }
  }
  return out;
}

// ---------- 2. области ----------
const area = new Int16Array(N).fill(SEA);
for (let i = 0; i < N; i++) if (country[i] === OTHER_CODE) area[i] = OTHER;
const free = (i) => country[i] && area[i] === SEA; // суша, которую ещё никто не занял

for (let i = 0; i < N; i++) {
  if (!country[i] || country[i] === OTHER_CODE) continue;
  const k = painted.owner[i];
  // обрывок страны, который выше отдали соседу, ещё числится за областью прежней страны
  if (k >= 0 && areas[k].country === country[i]) area[i] = k;
}
for (let left = true; left;) {
  left = false;
  const next = area.slice();
  for (let i = 0; i < N; i++) if (free(i)) for (const j of around(i)) if (area[j] >= 0 && country[j] === country[i]) { next[i] = area[j]; left = true; }
  area.set(next);
}

// суша страны, до которой не дотянулась ни одна её область, на карте станет морем
{
  const lost = new Map();
  for (let i = 0; i < N; i++) if (free(i)) lost.set(country[i], [...(lost.get(country[i]) || []), i]);
  for (const [code, cells] of lost) soft.push(`${code}: ${cells.length} клеток суши без области стали морем, первая около ${cellLon(colOf(cells[0])).toFixed(1)}, ${cellLat(rowOf(cells[0])).toFixed(1)}`);
}

/**
 * К кому приклеить кусок: сосед по суше с самой длинной границей (-1, если таких нет).
 * accept(клетка соседа) отсеивает неподходящих. Граница по главной реке почти не считается: лучше остаться на своём берегу.
 */
function neighborWithLongestBorder(cells, owner, accept) {
  const border = new Map();
  for (const i of cells) for (const j of around(i)) {
    if (owner[j] < 0 || owner[j] === owner[i] || !accept(j)) continue;
    const length = river[i] === 2 || river[j] === 2 ? 0.2 : 1;
    border.set(owner[j], (border.get(owner[j]) || 0) + length);
  }
  return border.size ? [...border].sort((a, b) => b[1] - a[1])[0][0] : -1;
}

for (const a of areas) a.cells = [];
for (let i = 0; i < N; i++) if (area[i] >= 0) areas[area[i]].cells.push(i);
// обрывки областей, оторванные от своей области, но стоящие на суше: отдаём соседней области той же страны
for (const a of areas) {
  for (const comp of components(a.cells)) {
    if (comp.length >= 240 || comp.includes(a.seed)) continue;
    const to = neighborWithLongestBorder(comp, area, (j) => country[j] === a.country);
    if (to >= 0) for (const i of comp) area[i] = to;
  }
}
for (const a of areas) a.cells = [];
for (let i = 0; i < N; i++) if (area[i] >= 0) areas[area[i]].cells.push(i);

// ---------- 3. провинции ----------
const province = new Int32Array(N).fill(-1);
const provinces = [];
function newProvince(areaId, city) {
  const p = { id: provinces.length, area: areaId, city: city || null, cells: [] };
  provinces.push(p);
  return p;
}
function give(cells, p) {
  for (const i of cells) { province[i] = p.id; p.cells.push(i); }
}

// Города: клетки своей области вокруг центра. Форма живая: город вытянут в свою сторону, у него
// несколько предместий вдоль дорог, а край неровный. Рисунок зависит только от места, поэтому не меняется.
const CITY_CELLS = { 1: 36, 2: 84, 3: 148 };
/** Насколько клетка далека от центра города с учётом его формы. */
function cityShape(center) {
  let h = Math.imul(center + 1, 2654435761) >>> 0;
  const dice = () => { h ^= h << 13; h ^= h >>> 17; h ^= h << 5; return (h >>> 0) / 4294967296; };
  for (let k = 0; k < 4; k++) dice();
  const axis = dice() * Math.PI, long = 1.1 + dice() * 0.25;
  const rays = Array.from({ length: 3 + Math.floor(dice() * 3) }, (_, k, a = dice()) => ({ angle: k * 1.4 + a * 1.1, reach: 0.25 + dice() * 0.4 }));
  return (i) => {
    const x = colOf(i) - colOf(center), y = rowOf(i) - rowOf(center);
    const along = (x * Math.cos(axis) + y * Math.sin(axis)) / long, across = (y * Math.cos(axis) - x * Math.sin(axis)) * long;
    const angle = Math.atan2(y, x);
    const reach = rays.reduce((sum, ray) => sum + ray.reach * Math.max(0, Math.cos(angle - ray.angle)) ** 12, 1);
    return Math.hypot(along, across) / reach + noise[i] * 1.6;
  };
}
for (const [code, list] of Object.entries(CITIES)) {
  for (const [name, lon, lat, size] of list) {
    if (!onMap(lon, lat)) throw new Error('Город вне карты: ' + name);
    const [c, r] = cellOf(lon, lat);
    const near = [];
    for (let dr = -8; dr <= 8; dr++) for (let dc = -8; dc <= 8; dc++) {
      const cc = c + dc, rr = r + dr, i = rr * COLS + cc;
      if (cc < 0 || rr < 0 || cc >= COLS || rr >= ROWS || area[i] < 0 || province[i] >= 0) continue;
      if (areas[area[i]].country === code) near.push(i);
    }
    // город на берегу или у границы: центр в ближайшей клетке своей страны
    const center = near.length ? nearestCell(near, c, r) : -1;
    const moved = center < 0 ? Infinity : Math.hypot(colOf(center) - c, rowOf(center) - r);
    if (moved > 6) throw new Error(`Город ${name} не попал на землю ${code}`);
    const p = newProvince(area[center], name);
    const taken = [center], seen = new Set(taken), far = cityShape(center);
    const canTake = (j) => !seen.has(j) && area[j] === p.area && province[j] < 0;
    // добираем клетки по одной: самую близкую из тех, что касаются города; дырки внутри сразу застраиваем
    while (taken.length < CITY_CELLS[size]) {
      let next = -1, best = Infinity;
      for (const i of taken) for (const j of around(i)) {
        if (!canTake(j)) continue;
        const d = around(j).filter((q) => seen.has(q)).length >= 3 ? 0 : far(j);
        if (d < best) { best = d; next = j; }
      }
      if (next < 0 || Math.hypot(colOf(next) - colOf(center), rowOf(next) - rowOf(center)) > 13) break;
      taken.push(next); seen.add(next);
    }
    give(taken, p);
  }
}

const PROVINCE_COST = { river: 45, main: 90, region: 0, relief: 10 };

/**
 * Режет кусок области на связные части: kind(клетка) говорит, какого она рода, null это сама граница (река).
 * Части меньше least клеток и слишком узкие полосы остаются с соседом.
 */
function splitBy(comp, kind, least) {
  const inside = new Set(comp), groups = new Map();
  for (const i of comp) { const k = kind(i); if (k === null) continue; if (groups.has(k)) groups.get(k).push(i); else groups.set(k, [i]); }
  const banks = [...groups.values()].flatMap(components);
  if (banks.length < 2) return [comp];
  const label = new Map();
  for (const [i, n] of grow(banks.flatMap((cells, n) => cells.map((i) => [i, n])), (j) => inside.has(j), PROVINCE_COST)) label.set(i, n);
  const parts = banks.map(() => []);
  for (const i of comp) parts[label.get(i)].push(i);
  const stay = new Set(); // части, которым не к кому приклеиться
  for (;;) {
    let n = -1;
    parts.forEach((p, k) => { if (p.length && !stay.has(k) && (p.length < least || stretch(p) > 4) && (n < 0 || p.length < parts[n].length)) n = k; });
    if (n < 0) break;
    const border = new Map();
    for (const i of parts[n]) for (const j of around(i)) {
      const m = label.get(j);
      if (m !== undefined && m !== n) border.set(m, (border.get(m) || 0) + 1);
    }
    if (!border.size) { stay.add(n); continue; }
    const to = [...border].sort((a, b) => b[1] - a[1])[0][0];
    for (const i of parts[n]) label.set(i, to);
    parts[to] = parts[to].concat(parts[n]);
    parts[n] = [];
  }
  return parts.filter((p) => p.length).flatMap(components);
}
const splitByMainRivers = (comp) => splitBy(comp, (i) => (river[i] === 2 ? null : 1), 400);
const splitByRelief = (comp) => splitBy(comp, (i) => rugged[i], 320);

/** Делит кусок на части примерно по TARGET клеток, но не меньше чем на least частей. */
function splitEvenly(comp, least = 1) {
  // длинную полосу режем поперёк, даже если она небольшая
  const long = comp.length >= 720 && stretch(comp) > 3 ? 2 : 1;
  // главная река течёт через кусок, но не разрезала его (исток внутри): две провинции по берегам
  const rivers = comp.length >= 720 && comp.filter((i) => river[i] === 2).length >= 24 ? 2 : 1;
  const count = Math.max(least, long, rivers, Math.round(comp.length / TARGET));
  if (count === 1) return [comp];
  // первая точка в середине, каждая следующая как можно дальше от уже выбранных
  const seeds = [nearestCell(comp, ...centroid(comp))];
  const dist = new Float64Array(comp.length).fill(Infinity);
  while (seeds.length < count) {
    const last = seeds[seeds.length - 1];
    let far = 0;
    comp.forEach((i, q) => {
      dist[q] = Math.min(dist[q], (colOf(i) - colOf(last)) ** 2 + (rowOf(i) - rowOf(last)) ** 2);
      if (dist[q] > dist[far]) far = q;
    });
    seeds.push(comp[far]);
  }
  // растим провинции и сдвигаем точки в середину того, что выросло: через несколько шагов размеры выравниваются
  const inside = new Set(comp);
  let parts = [];
  for (let step = 0; step < 8; step++) {
    parts = seeds.map(() => []);
    for (const [i, n] of grow(seeds.map((s, n) => [s, n]), (j) => inside.has(j), PROVINCE_COST)) parts[n].push(i);
    if (step < 7) parts.forEach((cells, n) => { if (cells.length) seeds[n] = nearestCell(cells, ...centroid(cells)); });
  }
  // если какая-то часть всё равно вышла длинной полосой, режем её ещё раз
  return parts.filter((p) => p.length).flatMap(components).flatMap((p) => (p.length < comp.length && p.length >= 720 && stretch(p) > 3 ? splitEvenly(p) : [p]));
}

for (const a of areas) {
  const small = [], parts = [];
  for (const comp of components(a.cells.filter((i) => province[i] < 0))) {
    for (const bank of splitByMainRivers(comp).flatMap(splitByRelief)) {
      if (bank.length < SMALL) small.push(bank);
      else parts.push(...splitEvenly(bank));
    }
  }
  // область из одной большой провинции неинтересна для войны: делим её пополам
  if (parts.length === 1 && parts[0].length >= 880) parts.push(...splitEvenly(parts.pop(), 2));
  for (const part of parts) give(part, newProvince(a.id));
  // мелкие куски: к соседней провинции своей области, острова к ближайшей через пролив
  const ordinary = (j) => province[j] >= 0 && area[j] === a.id && !provinces[province[j]].city;
  for (let again = true; again;) {
    again = false;
    for (let k = small.length - 1; k >= 0; k--) {
      const host = neighborWithLongestBorder(small[k], province, ordinary);
      if (host < 0) continue;
      give(small[k], provinces[host]);
      small.splice(k, 1);
      again = true;
    }
  }
  for (const comp of small) {
    const own = provinces.filter((p) => p.area === a.id && p.cells.length);
    const land = own.filter((p) => !p.city);
    const city = neighborWithLongestBorder(comp, province, (j) => area[j] === a.id); // кругом море и только город
    if (comp.length >= 160 || !own.length || (!land.length && comp.length >= 48)) give(comp, newProvince(a.id));
    else if (city >= 0) give(comp, provinces[city]);
    else {
      // островок: к ближайшей провинции своей области
      const x = colOf(comp[0]), y = rowOf(comp[0]);
      const dist = (p) => { const i = nearestCell(p.cells, x, y); return (colOf(i) - x) ** 2 + (rowOf(i) - y) ** 2; };
      give(comp, (land.length ? land : own).map((p) => [dist(p), p]).sort((p, q) => p[0] - q[0])[0][1]);
    }
  }
}

// Чистка: слишком мелкие провинции приклеиваем, карманы на суше отдаём соседней провинции той же области.
function collectCells() {
  for (const p of provinces) p.cells = [];
  for (let i = 0; i < N; i++) if (province[i] >= 0) provinces[province[i]].cells.push(i);
}
const sameArea = (p) => (j) => area[j] === p.area && !provinces[province[j]].city;
for (let pass = 0; pass < 3; pass++) {
  collectCells();
  for (const p of provinces) {
    if (p.city || !p.cells.length) continue;
    if (p.cells.length >= SMALL && (p.cells.length >= 2 * SMALL || stretch(p.cells) < 3.5)) continue; // узкие полоски тоже приклеиваем
    const to = neighborWithLongestBorder(p.cells, province, sameArea(p));
    if (to >= 0) { give(p.cells, provinces[to]); p.cells = []; }
  }
  for (const p of provinces) {
    const [, ...pockets] = components(p.cells);
    for (const comp of pockets) {
      let to = neighborWithLongestBorder(comp, province, sameArea(p));
      if (to < 0) to = neighborWithLongestBorder(comp, province, (j) => area[j] === p.area);
      if (to >= 0) for (const i of comp) province[i] = to;
    }
  }
}
collectCells();

for (let i = 0; i < N; i++) if (area[i] >= 0 && province[i] < 0) throw new Error(`Клетка ${colOf(i)}, ${rowOf(i)} (${areas[area[i]].name}) осталась без провинции`);

// перенумеруем без пустых провинций
const kept = provinces.filter((p) => p.cells.length > 0);
const remap = new Map(kept.map((p, n) => [p.id, n]));
kept.forEach((p, n) => { p.id = n; });
for (let i = 0; i < N; i++) if (province[i] >= 0) province[i] = remap.get(province[i]);

// ---------- 4. рельеф провинций ----------
for (const p of kept) {
  const n = p.cells.length;
  const share = { p: 0, f: 0, m: 0, s: 0, d: 0 };
  let height = 0;
  for (const i of p.cells) { share[zone[i]] += 1 / n; height += (elev[i] * 20) / n; }
  p.elev = Math.round(height);
  // горам, лесам и болотам хватает 40% площади: войскам мешают именно они
  p.terr = p.city ? 'c' : ['m', 's', 'f', 'd'].find((t) => share[t] >= 0.4) || Object.keys(share).reduce((b, t) => (share[t] > share[b] ? t : b));
  const label = nearestCell(p.cells, ...centroid(components(p.cells)[0]));
  p.cx = colOf(label);
  p.cy = rowOf(label);
}

// ---------- 5. соседи и реки на границах ----------
// Граница идёт по реке, если вдоль половины её длины река не дальше трёх клеток.
const widen = (wet) => wet.map((v, i) => (v || around(i).some((j) => wet[j]) ? 1 : 0));
const nearRiver = widen(widen(widen(river)));
const borders = kept.map(() => new Map()); // сосед -> [общих рёбер, из них по реке]
for (let i = 0; i < N; i++) {
  const a = province[i];
  if (a < 0) continue;
  for (const j of around(i)) {
    const b = province[j];
    if (b < 0 || b === a) continue;
    const e = borders[a].get(b) || [0, 0];
    e[0]++;
    if (nearRiver[i] || nearRiver[j]) e[1]++;
    borders[a].set(b, e);
  }
}
for (const p of kept) {
  p.neighbors = [...borders[p.id].keys()].sort((x, y) => x - y);
  p.rivers = p.neighbors.filter((q) => { const [all, wet] = borders[p.id].get(q); return wet >= all * 0.5; });
  p.coastal = p.cells.some((i) => around(i).some((j) => area[j] === SEA));
}

// морские переходы: между ближайшими прибрежными провинциями двух областей
const links = [];
for (const [an, bn, days] of SEA_LINKS) {
  const A = areaByName.get(an), B = areaByName.get(bn);
  if (!A || !B) throw new Error(`Морской переход: нет области ${an} или ${bn}`);
  let best = null, bd = Infinity;
  for (const p of kept) if (p.area === A.id && p.coastal) for (const q of kept) if (q.area === B.id && q.coastal) {
    const d = ((p.cx - q.cx) * KX * (GRID.dlon / GRID.dlat)) ** 2 + (p.cy - q.cy) ** 2;
    if (d < bd) { bd = d; best = [p.id, q.id, days]; }
  }
  if (!best) throw new Error(`Морской переход: ${an} или ${bn} без берега`);
  links.push(best);
}
// острова, до которых нет морского перехода: связываем с ближайшей провинцией на другом берегу
{
  const adj = kept.map((p) => new Set(p.neighbors));
  for (const [x, y] of links) { adj[x].add(y); adj[y].add(x); }
  for (;;) {
    // всё, куда можно дойти от провинции 0
    const reached = new Set([0]);
    for (const p of reached) for (const q of adj[p]) reached.add(q);
    if (reached.size === kept.length) break;
    let best = null, bd = Infinity;
    for (const p of kept) if (p.coastal && !reached.has(p.id)) for (const q of kept) if (q.coastal && reached.has(q.id)) {
      const d = ((p.cx - q.cx) * KX * (GRID.dlon / GRID.dlat)) ** 2 + (p.cy - q.cy) ** 2;
      if (d < bd) { bd = d; best = [p.id, q.id]; }
    }
    if (!best) break;
    links.push([best[0], best[1], Math.max(1, Math.round(Math.sqrt(bd) / 80))]);
    adj[best[0]].add(best[1]); adj[best[1]].add(best[0]);
  }
}

// ---------- области: подписи, столицы ----------
for (const a of areas) {
  const own = kept.filter((p) => p.area === a.id);
  a.provinces = own.map((p) => p.id);
  const label = nearestCell(a.cells, ...centroid(components(a.cells)[0]));
  a.cx = colOf(label);
  a.cy = rowOf(label);
  // главная провинция области: город, ближайший к опорной точке, а без городов ближайшая провинция
  const cities = own.filter((p) => p.city);
  const x = colOf(a.seed), y = rowOf(a.seed);
  const dist = (p) => (p.cx - x) ** 2 + (p.cy - y) ** 2;
  a.seat = (cities.length ? cities : own).reduce((b, p) => (dist(p) < dist(b) ? p : b)).id;
}

// ---------- запись ----------
/** Сжимает массив в пары: значение, сколько раз подряд. */
function pack(arr) {
  const out = [];
  for (let i = 0; i < arr.length;) {
    let j = i;
    while (j < arr.length && arr[j] === arr[i]) j++;
    out.push(arr[i], j - i);
    i = j;
  }
  return out;
}
const map = {
  cols: COLS, rows: ROWS, lon0: GRID.lon0, lat1: GRID.lat1, dlon: GRID.dlon, dlat: GRID.dlat,
  areas: areas.map((a) => ({
    id: a.id, name: a.name, country: a.country, capital: a.capital,
    cx: a.cx, cy: a.cy, ncells: a.cells.length, seat: a.seat, provinces: a.provinces,
  })),
  provinces: kept.map((p) => ({
    id: p.id, area: p.area, terr: p.terr, city: p.city, elev: p.elev, cx: p.cx, cy: p.cy, ncells: p.cells.length,
    coastal: p.coastal, neighbors: p.neighbors, rivers: p.rivers,
  })),
  links,
  rle: pack(province.map((v, i) => (v >= 0 ? v : area[i]))), // -1 море, -2 чужая суша
  river: pack(river.map((v) => (v ? 1 : 0))),
};

// главные реки отдельно: по ним видно, совпадают ли реки с границами
const { errors, warnings, summary } = checkMap(map, river);
console.log(summary);
for (const w of [...soft, ...warnings]) console.log('  заметка:', w);
if (errors.length) {
  for (const e of errors) console.error('  ОШИБКА:', e);
  const bad = path.join(os.tmpdir(), 'map-bad.json');
  fs.writeFileSync(bad, JSON.stringify(map));
  console.error(`Карта не записана: ошибок ${errors.length}. Посмотреть её: npm run map:preview -- --map ${bad}`);
  process.exit(1);
}
fs.mkdirSync(path.dirname(DEST), { recursive: true });
writeAtomic(DEST, JSON.stringify(map));
console.log(`Записано: ${DEST}, ${(fs.statSync(DEST).size / 1024).toFixed(0)} КБ`);
