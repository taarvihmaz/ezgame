// Скачивает открытые данные для генератора карты и сохраняет их в tools/data/
// (запускать редко, результат уже лежит в репозитории):
//   rivers      реки: Natural Earth 10m (крупные и средние реки);
//   admin1      современные регионы внутри стран (земли, департаменты, области): Natural Earth 10m;
//   nuts3       современные районы ЕС и соседей (уровень NUTS 3): Евростат, разметка Nuts2json;
//   elevation   высоты: тайлы рельефа Terrarium (AWS Open Data, проект Mapzen).
// Запуск: npm run map:data            скачать всё
//         npm run map:data -- rivers  только реки (или admin1, nuts3, elevation)
import fs from 'node:fs';
import zlib from 'node:zlib';
import { PNG } from 'pngjs';
import { GRID } from './grid.mjs';
import { cellLat, fillPolygons } from './util.mjs';

const OUT = 'tools/data';
const NATURAL_EARTH = 'https://raw.githubusercontent.com/nvkelso/natural-earth-vector/master/geojson/';
const TERRARIUM = 'https://s3.amazonaws.com/elevation-tiles-prod/terrarium/';

async function rivers() {
  // рукава и каналы только мешают; мелкие реки берём лишь те, где в те годы проходили рубежи обороны
  const skip = /canal|channel|csatorna|ness|oich|branch|Soroksari/i;
  const sources = [
    ['ne_10m_rivers_lake_centerlines.geojson', (p) => (p.scalerank ?? 99) <= 8 || /^(Marne|Vltava|Volkhov|Strymnas)$/.test(p.name)],
    ['ne_10m_rivers_europe.geojson', (p) => /^(Narew|San|Luzicka Nisa|Siret|Byarezina|Somme|Piave|Neckar|Saale)$/.test(p.name)],
  ];
  const list = [];
  for (const [file, wanted] of sources) {
    const ne = await (await fetch(NATURAL_EARTH + file)).json();
    for (const f of ne.features) {
      const p = f.properties;
      if (!f.geometry || skip.test(p.name || '') || !wanted(p)) continue;
      const lines = f.geometry.type === 'LineString' ? [f.geometry.coordinates] : f.geometry.coordinates;
      for (const line of lines) {
        const inside = line.filter(([x, y]) => x >= GRID.lon0 - 1 && x <= GRID.lon1 + 1 && y >= GRID.lat0 - 1 && y <= GRID.lat1 + 1);
        if (inside.length < 3) continue;
        list.push({ name: p.name_en || p.name || '', rank: p.scalerank, line: inside.map(([x, y]) => [+x.toFixed(3), +y.toFixed(3)]) });
      }
    }
  }
  fs.writeFileSync(`${OUT}/rivers.json`, JSON.stringify(list));
  console.log('рек:', list.length);
}

// Для каждой клетки карты: номер современного региона (0 = нет). Имена вида «Страна/Регион» отдельно.
async function admin1() {
  // в этих странах регионы Natural Earth размером с город, берём следующий уровень крупнее
  const coarse = { Latvia: 'region', Slovenia: 'region', Macedonia: 'region', Kosovo: 'region', Azerbaijan: 'region', 'United Kingdom': 'geonunit' };
  const ne = await (await fetch(NATURAL_EARTH + 'ne_10m_admin_1_states_provinces.geojson')).json();
  const names = [''];
  const index = new Map();
  const cells = new Uint16Array(GRID.cols * GRID.rows);
  for (const f of ne.features) {
    if (!f.geometry) continue;
    const p = f.properties;
    const name = `${p.admin}/${p[coarse[p.admin] || 'name'] || p.name || '?'}`;
    const polys = f.geometry.type === 'Polygon' ? [f.geometry.coordinates] : f.geometry.coordinates;
    fillPolygons(polys, (i) => {
      if (!index.has(name)) { index.set(name, names.length); names.push(name); }
      cells[i] = index.get(name);
    });
  }
  fs.writeFileSync(`${OUT}/admin1.bin.gz`, zlib.gzipSync(Buffer.from(cells.buffer), { level: 9 }));
  fs.writeFileSync(`${OUT}/admin1.json`, JSON.stringify(names));
  console.log('регионов:', names.length - 1);
}

// То же самое для районов NUTS 3: они мельче и нужны, чтобы собрать из них области 1936 года.
async function nuts3() {
  const url = 'https://raw.githubusercontent.com/eurostat/Nuts2json/master/pub/v2/2021/4326/10M/nutsrg_3.json';
  const nuts = await (await fetch(url)).json();
  const names = [''];
  const cells = new Uint16Array(GRID.cols * GRID.rows);
  for (const f of nuts.features) {
    if (!f.geometry) continue;
    const polys = f.geometry.type === 'Polygon' ? [f.geometry.coordinates] : f.geometry.coordinates;
    let id = 0;
    fillPolygons(polys, (i) => {
      if (!id) id = names.push(`${f.properties.id} ${f.properties.na}`) - 1;
      cells[i] = id;
    });
  }
  fs.writeFileSync(`${OUT}/nuts3.bin.gz`, zlib.gzipSync(Buffer.from(cells.buffer), { level: 9 }));
  fs.writeFileSync(`${OUT}/nuts3.json`, JSON.stringify(names));
  console.log('районов:', names.length - 1);
}

async function elevation() {
  const Z = 6;
  const n = 2 ** Z;
  const mercatorY = (lat) => ((1 - Math.log(Math.tan((lat * Math.PI) / 180) + 1 / Math.cos((lat * Math.PI) / 180)) / Math.PI) / 2) * n;
  const mercatorX = (lon) => ((lon + 180) / 360) * n;
  const tiles = new Map();
  for (let x = Math.floor(mercatorX(GRID.lon0)); x <= Math.floor(mercatorX(GRID.lon1)); x++) {
    for (let y = Math.floor(mercatorY(GRID.lat1)); y <= Math.floor(mercatorY(GRID.lat0)); y++) {
      const buf = Buffer.from(await (await fetch(`${TERRARIUM}${Z}/${x}/${y}.png`)).arrayBuffer());
      tiles.set(`${x}/${y}`, PNG.sync.read(buf));
    }
  }
  console.log('тайлов высот:', tiles.size);
  const metersAt = (lon, lat) => {
    const fx = mercatorX(lon), fy = mercatorY(lat);
    const t = tiles.get(`${Math.floor(fx)}/${Math.floor(fy)}`);
    const px = Math.min(255, Math.floor((fx % 1) * 256)), py = Math.min(255, Math.floor((fy % 1) * 256));
    const i = (py * 256 + px) * 4;
    return t.data[i] * 256 + t.data[i + 1] + t.data[i + 2] / 256 - 32768;
  };
  // по 4 точки на клетку, берём среднее; хранится шагами по 20 м (0..255)
  const elev = Buffer.alloc(GRID.cols * GRID.rows);
  for (let r = 0; r < GRID.rows; r++) {
    for (let c = 0; c < GRID.cols; c++) {
      let s = 0;
      for (const [dx, dy] of [[0.25, 0.25], [0.75, 0.25], [0.25, 0.75], [0.75, 0.75]]) {
        s += Math.max(0, metersAt(GRID.lon0 + (c + dx) * GRID.dlon, cellLat(r) + (0.5 - dy) * GRID.dlat));
      }
      elev[r * GRID.cols + c] = Math.min(255, Math.round(s / 4 / 20));
    }
  }
  fs.writeFileSync(`${OUT}/elevation.bin.gz`, zlib.gzipSync(elev, { level: 9 }));
  console.log('высоты:', GRID.cols, 'x', GRID.rows);
}

const steps = { rivers, admin1, nuts3, elevation };
const wanted = process.argv.slice(2);
fs.mkdirSync(OUT, { recursive: true });
for (const name of wanted.length ? wanted : Object.keys(steps)) {
  if (!steps[name]) throw new Error(`Нет такого шага: ${name}. Есть: ${Object.keys(steps).join(', ')}`);
  await steps[name]();
}
