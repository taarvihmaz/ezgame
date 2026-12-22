// Рисует карту в картинку PNG, чтобы посмотреть на неё без игры.
// Запуск:
//   npm run map:preview                              вся карта в /tmp/map.png
//   npm run map:preview -- моя.png                   вся карта в свой файл
//   npm run map:preview -- --countries               цвета стран вместо рельефа
//   npm run map:preview -- --box 10,46,20,52 --scale 6   кусок крупно (долгота и широта углов)
//
// Цвета рельефа: светло-зелёный равнина, тёмно-зелёный лес, коричневый горы, бирюзовый болота,
// жёлтый пустыня, красный город. Синие линии реки.
// Чёрная линия граница страны, тёмная граница области, бледная граница провинции.
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { PNG } from 'pngjs';

const TERRAIN = {
  p: [170, 190, 110], f: [70, 130, 70], m: [140, 120, 110], s: [90, 140, 130], d: [225, 205, 140], c: [230, 60, 60],
};
const SEA = [40, 70, 110], OTHER = [90, 90, 90], RIVER = [60, 110, 220];
const COUNTRY_LINE = [0, 0, 0], AREA_LINE = [60, 50, 40];

/** Распаковывает пары [значение, сколько раз подряд] в обычный массив клеток. */
export function unpack(rle, size) {
  const out = new Int32Array(size);
  let k = 0;
  for (let i = 0; i < rle.length; i += 2) for (let n = 0; n < rle[i + 1]; n++) out[k++] = rle[i];
  return out;
}

/** Рисует карту. scale: сколько пикселей в клетке, box: [лон1, шир1, лон2, шир2], colors: цвета стран по коду. */
export function drawMap(map, { scale = 2, box = null, colors = null } = {}) {
  const cells = unpack(map.rle, map.cols * map.rows);
  const river = unpack(map.river, map.cols * map.rows);
  let x0 = 0, y0 = 0, x1 = map.cols, y1 = map.rows;
  if (box) {
    x0 = Math.max(0, Math.floor((box[0] - map.lon0) / map.dlon));
    x1 = Math.min(map.cols, Math.ceil((box[2] - map.lon0) / map.dlon));
    y0 = Math.max(0, Math.floor((map.lat1 - box[3]) / map.dlat));
    y1 = Math.min(map.rows, Math.ceil((map.lat1 - box[1]) / map.dlat));
  }
  const at = (x, y) => (x < 0 || y < 0 || x >= map.cols || y >= map.rows ? -1 : cells[y * map.cols + x]);
  const country = (v) => map.areas[map.provinces[v].area].country;
  const fill = (v) => {
    if (v === -1) return SEA;
    if (v === -2) return OTHER;
    const p = map.provinces[v];
    return colors && p.terr !== 'c' ? colors[country(v)] || OTHER : TERRAIN[p.terr];
  };
  // какая граница проходит между клетками v и w
  const line = (v, w, color) => {
    if (w < 0 || country(v) !== country(w)) return COUNTRY_LINE;
    return map.provinces[v].area === map.provinces[w].area ? color.map((q) => (q * 0.8) | 0) : AREA_LINE;
  };
  const png = new PNG({ width: (x1 - x0) * scale, height: (y1 - y0) * scale });
  for (let py = 0; py < png.height; py++) for (let px = 0; px < png.width; px++) {
    const x = x0 + ((px / scale) | 0), y = y0 + ((py / scale) | 0);
    const v = at(x, y);
    let color = fill(v);
    if (v >= 0) {
      if (river[y * map.cols + x]) color = RIVER;
      const right = px % scale === scale - 1 ? at(x + 1, y) : v;
      const down = py % scale === scale - 1 ? at(x, y + 1) : v;
      const other = right !== v ? right : down;
      if (other !== v) color = line(v, other, color);
    }
    const o = (py * png.width + px) * 4;
    [png.data[o], png.data[o + 1], png.data[o + 2]] = color;
    png.data[o + 3] = 255;
  }
  return { png, x0, y0, scale };
}

function main(args) {
  const opt = { out: '/tmp/map.png', map: 'data/map.json', scale: 2, box: null, countries: false };
  while (args.length) {
    const a = args.shift();
    if (a === '--box') opt.box = args.shift().split(',').map(Number);
    else if (a === '--scale') opt.scale = Number(args.shift());
    else if (a === '--map') opt.map = args.shift();
    else if (a === '--countries') opt.countries = true;
    else opt.out = a;
  }
  const map = JSON.parse(fs.readFileSync(opt.map, 'utf8'));
  let colors = null;
  if (opt.countries) {
    const list = JSON.parse(fs.readFileSync('data/countries_1936.json', 'utf8')).countries;
    colors = Object.fromEntries(list.map((c) => [c.code, c.color]));
  }
  const { png } = drawMap(map, { ...opt, colors });
  fs.writeFileSync(opt.out, PNG.sync.write(png));
  console.log(`Картинка ${png.width}x${png.height}: ${path.resolve(opt.out)}`);
}

if (process.argv[1] === fileURLToPath(import.meta.url)) main(process.argv.slice(2));
