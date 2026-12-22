// Какой стране 1936 года принадлежит каждая клетка карты: современные регионы плюс правки OVERRIDES из seeds.mjs.
import fs from 'node:fs';
import zlib from 'node:zlib';
import { MODERN_TO_1936, OVERRIDES } from './seeds.mjs';
import { N, fillPolygons } from './util.mjs';

export const admin1 = new Uint16Array(new Uint8Array(zlib.gunzipSync(fs.readFileSync('tools/data/admin1.bin.gz'))).buffer);
export const regionNames = JSON.parse(fs.readFileSync('tools/data/admin1.json', 'utf8')); // «Страна/Регион»
export const modernNames = regionNames.map((name) => name.split('/')[0]);

// Современные районы Европы (NUTS 3, размером с немецкий крайс или французский департамент): «Код Название»
export const nuts3 = new Uint16Array(new Uint8Array(zlib.gunzipSync(fs.readFileSync('tools/data/nuts3.bin.gz'))).buffer);
export const nutsNames = JSON.parse(fs.readFileSync('tools/data/nuts3.json', 'utf8'));

export const country = new Array(N).fill(null); // код страны 1936 года, OTHER_CODE для стран вне игры, null для моря
export const OTHER_CODE = '---';
for (let i = 0; i < N; i++) if (admin1[i]) country[i] = MODERN_TO_1936[modernNames[admin1[i]]] || OTHER_CODE;

for (const o of OVERRIDES) {
  const wanted = o.regions && new Set(o.regions.map((name) => {
    const k = regionNames.indexOf(name);
    if (k < 0) throw new Error(`${o.name}: нет региона ${name}`);
    return k;
  }));
  let changed = 0;
  const change = (i) => {
    if (!o.from.includes(country[i]) || (wanted && !wanted.has(admin1[i]))) return;
    country[i] = o.to;
    changed++;
  };
  if (o.poly) fillPolygons([[o.poly]], change);
  else for (let i = 0; i < N; i++) change(i);
  if (!changed) throw new Error(`${o.name}: ни одной клетки`);
}
