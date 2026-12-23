// Исторические области 1936 года. По файлу на страну в tools/areas/*.json (описание полей в tools/areas/README.md).
// Область это настоящая административная единица 1936 года или группа целых единиц.
import fs from 'node:fs';
import { admin1, country, modernNames, nuts3, nutsNames, regionNames } from './countries.mjs';
import { N, around, components, fillPolygons } from './util.mjs';

const DIR = 'tools/areas';

/** Читает файлы областей (все или только названные) и возвращает список { file, country, areas, fixes, ... }. */
export function readAreaFiles(only) {
  return fs.readdirSync(DIR)
    .filter((f) => f.endsWith('.json') && (!only || only.includes(f.replace('.json', ''))))
    .sort()
    .map((f) => ({ file: f.replace('.json', ''), ...JSON.parse(fs.readFileSync(`${DIR}/${f}`, 'utf8')) }));
}

/**
 * Раскладывает области по клеткам. Возвращает { list, owner, problems }:
 * list все области подряд, owner номер области в list для каждой клетки (-1 нет), problems список ошибок.
 */
export function paintAreas(files) {
  const list = [], problems = [];
  const owner = new Int32Array(N).fill(-1);
  for (const file of files) for (const a of file.areas) list.push({ ...a, country: file.country, file: file.file });
  const names = new Map();
  list.forEach((a, k) => {
    if (names.has(a.name)) problems.push(`повтор названия: ${a.name}`);
    names.set(a.name, k);
  });

  // 1. современные районы и регионы; чем точнее код, тем он главнее
  const claims = new Map(); // «GERn12» район, «GERr34» регион -> { k, weight }
  const claim = (cell, k, weight, what) => {
    const key = list[k].country + cell; // один и тот же современный регион могли делить две страны
    const old = claims.get(key);
    if (old && old.weight === weight && old.k !== k) problems.push(`${what} записан и в «${list[old.k].name}», и в «${list[k].name}»`);
    if (!old || weight > old.weight) claims.set(key, { k, weight });
  };
  list.forEach((a, k) => {
    for (const item of a.include || []) {
      const [kind, value] = [item.slice(0, item.indexOf(':')), item.slice(item.indexOf(':') + 1)];
      let found = 0;
      if (kind === 'nuts') nutsNames.forEach((n, i) => { if (i && n.split(' ')[0].startsWith(value)) { claim('n' + i, k, 100 + value.length, `nuts:${n}`); found++; } });
      else if (kind === 'region') regionNames.forEach((n, i) => { if (n === value) { claim('r' + i, k, 50, `region:${n}`); found++; } });
      else if (kind === 'country') modernNames.forEach((n, i) => { if (i && n === value) { claim('r' + i, k, 10, `country:${n}`); found++; } });
      else problems.push(`${a.name}: непонятное ${item}`);
      if (!found) problems.push(`${a.name}: на карте нет ${item}`);
    }
  });
  for (let i = 0; i < N; i++) {
    const best = [claims.get(country[i] + 'n' + nuts3[i]), claims.get(country[i] + 'r' + admin1[i])]
      .filter(Boolean).sort((x, y) => y.weight - x.weight)[0];
    if (best) owner[i] = best.k;
  }
  // 2. нарисованные контуры областей, потом правки fixes по порядку
  list.forEach((a, k) => {
    for (const poly of a.polys || []) fillPolygons([[poly]], (i) => { if (country[i] === a.country) owner[i] = k; });
  });
  for (const file of files) for (const fix of file.fixes || []) {
    const k = names.get(fix.to);
    if (k === undefined) { problems.push(`fixes: нет области ${fix.to}`); continue; }
    for (const n of fix.from || []) if (!names.has(n)) problems.push(`fixes: нет области ${n} (правка для ${fix.to})`);
    const from = fix.from && new Set(fix.from.map((n) => names.get(n)));
    let hit = 0; // клетки, которые после правки принадлежат нужной области (многие и так уже её)
    fillPolygons([[fix.poly]], (i) => {
      if (country[i] !== file.country || (from && owner[i] >= 0 && !from.has(owner[i]))) return;
      owner[i] = k;
      hit++;
    });
    if (!hit) problems.push(`fixes: правка для ${fix.to} не попала ни на одну клетку`);
  }

  // 3. клетки, про которые никто не сказал (берег, стыки данных): отходят ближайшей области своей страны
  const codes = new Set(files.map((f) => f.country));
  const gaps = new Map();
  let front = [];
  for (let i = 0; i < N; i++) if (owner[i] >= 0) front.push(i);
  for (let step = 1; front.length; step++) {
    const next = [];
    for (const i of front) for (const j of around(i)) {
      if (owner[j] >= 0 || country[j] !== country[i]) continue;
      owner[j] = owner[i];
      next.push(j);
      if (step > 8) gaps.set(owner[i], (gaps.get(owner[i]) || 0) + 1);
    }
    front = next;
  }
  for (const [k, n] of gaps) problems.push(`${list[k].name}: ${n} клеток рядом никем не описаны и отданы ей по соседству`);
  const lost = [];
  for (let i = 0; i < N; i++) if (codes.has(country[i]) && owner[i] < 0) lost.push(i);
  // островки в несколько клеток не считаем: генератор их уберёт
  const islands = components(lost).reduce((sum, comp) => sum + (comp.length < 8 ? 0 : comp.length), 0);
  if (islands) problems.push(`островов и кусков без области: ${islands} клеток`);
  return { list, owner, problems };
}
