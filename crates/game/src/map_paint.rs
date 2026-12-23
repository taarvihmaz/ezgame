//! Раскраска карты: превращает состояние мира в пиксели, одна клетка карты = один пиксель.
//! Про окно и камеру этот файл ничего не знает.
//!
//! Как это сделано быстрым:
//! 1. Всё, что не меняется за партию (море, рисунок рельефа, границы областей и провинций,
//!    реки), считается один раз при старте и хранится для каждой клетки.
//! 2. У каждой провинции есть готовая маленькая палитра. Обычная клетка просто берёт из неё цвет.
//! 3. Художник помнит, что уже нарисовано, и перерисовывает только изменившиеся провинции.
//! 4. Картинка поделена на полосы: в видеопамять уходят только те, где что-то изменилось.

use std::collections::{BTreeMap, HashMap, VecDeque};

use sim::map::{NEUTRAL_LAND, SEA};
use sim::{Battle, ProvinceId, Resource, Terrain, World};

use crate::MapMode;

type Rgb = [u8; 3];

const WHITE: Rgb = [255, 255, 255];
/// Бумага: к ней чуть подмешаны цвета стран, чтобы карта была мягче и теплее.
const PAPER: Rgb = [234, 212, 170];
/// Глубокое море.
const DEEP_SEA: Rgb = [98, 137, 154];
const RIVER: Rgb = [84, 134, 176];
/// Река, по которой идёт граница страны: тёмная, чтобы граница читалась.
const BORDER_RIVER: Rgb = [46, 70, 104];
/// Граница страны: к её цвету подмешан тёмно-коричневый.
const BORDER: Rgb = [58, 42, 34];
/// Передний край наступления.
const FRONT_LINE: Rgb = [255, 238, 176];
/// Мостки там, где войска наводят переправу.
const BRIDGE: Rgb = [250, 226, 164];
const SELECTED_EDGE: Rgb = [255, 255, 255];
const AREA_EDGE: Rgb = [255, 238, 176];
const HIGHLIGHT: Rgb = [70, 190, 214];
/// Земля, где показывать нечего: заводов или ресурса нет.
const NOTHING: Rgb = [204, 194, 172];

/// Высота одной полосы картинки в клетках.
pub const STRIP: usize = 60;

// ---------- рисунок на клетке (не меняется за партию) ----------

/// Что нарисовано на клетке: узор рельефа.
const FLAT: u8 = 0;
const LIGHT: u8 = 1;
const DARK: u8 = 2;
const DEEP: u8 = 3;
/// Земля и улицы города.
const GROUND: u8 = 4;
/// Тень дома на земле.
const SHADOW: u8 = 5;
const ROOF_LIT: u8 = 6;
const ROOF: u8 = 7;
const WALL: u8 = 8;
const WINDOW: u8 = 9;
const SPIRE_LIT: u8 = 10;
const SPIRE: u8 = 11;
const TREE: u8 = 12;
const PATTERNS: u8 = 13;

/// Какая граница проходит по клетке.
const NO_LINE: u8 = 0;
const PROVINCE_LINE: u8 = 1;
const AREA_LINE: u8 = 2;
const LINES: u8 = 3;

/// Всего видов клеток: узор × граница × (полоска штриховки или нет).
const KINDS: usize = (PATTERNS * LINES * 2) as usize;

fn kind(pattern: u8, line: u8, stripe: bool) -> u8 {
    pattern + PATTERNS * (line + LINES * stripe as u8)
}

/// Особые свойства клетки. Если их нет, клетка просто берёт цвет из палитры.
const HAS_RIVER: u8 = 1;
/// Рядом клетка другой провинции, море или чужая суша.
const PROVINCE_EDGE: u8 = 2;
/// Рядом клетка другой области, море или чужая суша.
const AREA_EDGE_BIT: u8 = 4;
const COAST: u8 = 8;
/// Рядом страна, которой нет в игре.
const OUTER_BORDER: u8 = 16;
/// Второй ряд клеток от края провинции: из него контур выделения толщиной в две клетки.
const SECOND_ROW: u8 = 32;

// ---------- что показывать ----------

/// Насколько близко камера: издалека мелкие детали бледнее, чтобы карта не рябила.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Zoom {
    Far,
    Middle,
    Close,
}

impl Zoom {
    /// `cell_px`: сколько точек экрана занимает одна клетка.
    pub fn from_cell_size(cell_px: f32) -> Zoom {
        if cell_px < 1.3 {
            Zoom::Far
        } else if cell_px < 2.75 {
            Zoom::Middle
        } else {
            Zoom::Close
        }
    }
}

/// Всё, что выбрал игрок и от чего зависит вид карты.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct View {
    pub mode: MapMode,
    pub resource: Resource,
    pub zoom: Zoom,
    pub selected: Option<ProvinceId>,
    pub highlighted: Option<ProvinceId>,
}

/// Выделение провинции.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Mark {
    None,
    /// Соседка выбранной провинции по области.
    Area,
    Selected,
    Highlighted,
}

/// Вид провинции: от него зависит её палитра.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Look {
    color: Rgb,
    /// Цвет полосок (у занятой земли это цвет законного владельца).
    stripes: Rgb,
    mark: Mark,
    /// Чьи войска держат провинцию.
    holder: u8,
}

/// Наступление на провинцию: сколько клеток уже занято.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Front {
    attacker: u8,
    from: ProvinceId,
    cells: usize,
    /// Войска ещё наводят переправу.
    crossing: bool,
}

/// Порядок заливки провинции при ударе из соседней.
pub struct FillOrder {
    /// Все клетки провинции от ближних к дальним.
    pub cells: Vec<u32>,
    /// Клетки, где войска входят в провинцию.
    pub entry: Vec<u32>,
}

/// Что перерисовать: провинция и нужно ли обновить чужие клетки вплотную к ней.
struct Repaint {
    province: ProvinceId,
    with_rim: bool,
}

/// Сила деталей: множители яркости. 1.0 значит «не видно».
struct Style {
    /// Насколько заметен рисунок рельефа (0 = совсем нет).
    pattern: f32,
    province_line: f32,
    area_line: f32,
}

fn style(mode: MapMode, zoom: Zoom) -> Style {
    let (province_line, area_line) = match zoom {
        Zoom::Far => (0.95, 0.76),
        Zoom::Middle => (0.89, 0.68),
        Zoom::Close => (0.84, 0.62),
    };
    let near = match zoom {
        Zoom::Far => 0.7,
        Zoom::Middle => 0.85,
        Zoom::Close => 1.0,
    };
    let pattern = match mode {
        MapMode::Terrain => 1.5 * near,
        MapMode::Political => near,
        MapMode::Areas => 0.5 * near,
        // на картах с числами узор только мешает
        MapMode::Industry | MapMode::Resources | MapMode::Infrastructure => 0.25 * near,
    };
    Style {
        pattern,
        province_line,
        area_line,
    }
}

// ---------- художник ----------

pub struct MapPainter {
    cols: usize,
    rows: usize,
    /// Клетки каждой провинции.
    province_cells: Vec<Vec<u32>>,
    /// Чужие клетки вплотную к провинции: их граница меняется вместе с ней.
    rim: Vec<Vec<u32>>,
    kinds: Vec<u8>,
    flags: Vec<u8>,
    /// Оттенок области: у соседних областей он разный.
    area_tone: Vec<u8>,
    fill_orders: HashMap<(ProvinceId, ProvinceId), FillOrder>,

    // --- что нарисовано сейчас ---
    view: Option<View>,
    looks: Vec<Look>,
    fronts: BTreeMap<ProvinceId, Vec<Front>>,
    /// Кто держит клетку (с учётом заливки боя).
    holder: Vec<u8>,
    bridge: Vec<bool>,
    palette: Vec<Rgb>,
    repaint: Vec<Repaint>,
}

impl MapPainter {
    pub fn new(world: &World) -> MapPainter {
        let map = &world.map;
        let (cols, rows) = (map.cols as usize, map.rows as usize);
        let n = cols * rows;
        let mut province_cells = vec![Vec::new(); map.provinces.len()];
        let mut rim = vec![Vec::new(); map.provinces.len()];
        let mut kinds = vec![0u8; n];
        let mut flags = vec![0u8; n];
        let patterns = draw_patterns(world);

        for y in 0..rows {
            for x in 0..cols {
                let i = y * cols + x;
                if map.cells[i] < 0 {
                    continue;
                }
                let p = map.cells[i] as usize;
                let area = map.provinces[p].area;
                province_cells[p].push(i as u32);

                let mut f = if map.river[i] { HAS_RIVER } else { 0 };
                let mut line = NO_LINE;
                for (side, j) in neighbors(i, cols, rows).enumerate() {
                    let Some(j) = j else { continue };
                    let other = map.cells[j];
                    if other == map.cells[i] {
                        continue;
                    }
                    f |= PROVINCE_EDGE;
                    if other < 0 {
                        f |= AREA_EDGE_BIT;
                        f |= if other == SEA { COAST } else { OUTER_BORDER };
                        continue;
                    }
                    // клетки идут по порядку, повтор может быть только последним
                    if rim[other as usize].last() != Some(&(i as u32)) {
                        rim[other as usize].push(i as u32);
                    }
                    let other_area = map.provinces[other as usize].area != area;
                    if other_area {
                        f |= AREA_EDGE_BIT;
                    }
                    // линия толщиной в одну клетку: рисуем её только справа и снизу
                    if side < 2 {
                        if other_area {
                            line = AREA_LINE;
                        } else if line == NO_LINE && !map.river[j] {
                            line = PROVINCE_LINE;
                        }
                    }
                }
                kinds[i] = kind(patterns[i], line, (x + y) % 12 < 4);
                flags[i] = f;
            }
        }

        for i in 0..n {
            if map.cells[i] < 0 || flags[i] & PROVINCE_EDGE != 0 {
                continue;
            }
            let near_edge = neighbors(i, cols, rows)
                .flatten()
                .any(|j| flags[j] & PROVINCE_EDGE != 0);
            if near_edge {
                flags[i] |= SECOND_ROW;
            }
        }

        MapPainter {
            cols,
            rows,
            province_cells,
            rim,
            kinds,
            flags,
            area_tone: area_tones(world),
            fill_orders: HashMap::new(),
            view: None,
            looks: Vec::new(),
            fronts: BTreeMap::new(),
            holder: vec![0; n],
            bridge: vec![false; n],
            palette: vec![[0; 3]; map.provinces.len() * KINDS],
            repaint: Vec::new(),
        }
    }

    /// Рисует то, что за партию не меняется: море и страны, которых нет в игре.
    pub fn paint_background(&self, world: &World, pixels: &mut [u8]) {
        let coast = distance_to_land(world);
        for (i, &v) in world.map.cells.iter().enumerate() {
            let (x, y) = (i % self.cols, i / self.cols);
            if v == SEA {
                put(pixels, i, sea_color(coast[i], x, y));
            } else if v == NEUTRAL_LAND {
                put(pixels, i, neutral_color(coast[i] == 0, x, y));
            }
        }
    }

    /// Сравнивает мир с тем, что уже нарисовано, и запоминает, что перерисовать.
    /// Возвращает false, если картинка не изменилась.
    pub fn plan(&mut self, world: &World, view: View, day_fraction: f32) -> bool {
        let looks = self.current_looks(world, view);
        let fronts = self.current_fronts(world, day_fraction);
        let style = style(view.mode, view.zoom);
        // другой режим или другое приближение: меняется вся карта
        let all = self
            .view
            .is_none_or(|v| v.mode != view.mode || v.zoom != view.zoom);

        self.repaint.clear();
        for (p, look) in looks.iter().enumerate() {
            let old = self.looks.get(p).copied();
            let new_look = old != Some(*look);
            let new_front = self.fronts.get(&p) != fronts.get(&p);
            let new_holder = old.is_none_or(|l| l.holder != look.holder);
            if all || new_look {
                let start = p * KINDS;
                fill_palette(&mut self.palette[start..start + KINDS], look, &style);
            }
            if new_holder || new_front {
                self.fill_holders(p, look.holder, fronts.get(&p));
            }
            if all || new_look || new_front {
                self.repaint.push(Repaint {
                    province: p,
                    with_rim: !all && (new_holder || new_front),
                });
            }
        }
        self.looks = looks;
        self.fronts = fronts;
        self.view = Some(view);
        !self.repaint.is_empty()
    }

    /// Рисует всё, что нашёл `plan`.
    pub fn paint(&self, world: &World, pixels: &mut [u8]) {
        let Some(view) = self.view else { return };
        let cells = &world.map.cells;
        if self.repaint.len() == self.province_cells.len() {
            self.paint_all(world, view, pixels);
            return;
        }
        for r in &self.repaint {
            for &c in &self.province_cells[r.province] {
                let i = c as usize;
                put(pixels, i, self.cell_color(world, view, i, r.province));
            }
            if r.with_rim {
                for &c in &self.rim[r.province] {
                    let i = c as usize;
                    let color = self.special_color(world, cells, view, i, cells[i] as usize);
                    put(pixels, i, color);
                }
            }
        }
    }

    /// Вся карта сразу: по строкам и на всех ядрах, чтобы смена режима не подвешивала игру.
    fn paint_all(&self, world: &World, view: View, pixels: &mut [u8]) {
        let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
        let part = self.rows.div_ceil(threads) * self.cols;
        std::thread::scope(|scope| {
            for (k, chunk) in pixels.chunks_mut(part * 4).enumerate() {
                scope.spawn(move || {
                    for (at, pixel) in chunk.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                        let i = k * part + at;
                        let p = world.map.cells[i];
                        if p >= 0 {
                            put(pixel, 0, self.cell_color(world, view, i, p as usize));
                        }
                    }
                });
            }
        });
    }

    /// На каких полосах картинки что-то изменится после `paint`.
    pub fn changed_strips(&self) -> Vec<bool> {
        let mut changed = vec![false; self.rows.div_ceil(STRIP)];
        let mut mark = |cells: &[u32]| {
            // клетки идут сверху вниз, поэтому хватает первой и последней
            if let (Some(&first), Some(&last)) = (cells.first(), cells.last()) {
                let strip = |c: u32| c as usize / self.cols / STRIP;
                changed[strip(first)..=strip(last)].fill(true);
            }
        };
        for r in &self.repaint {
            mark(&self.province_cells[r.province]);
            if r.with_rim {
                mark(&self.rim[r.province]);
            }
        }
        changed
    }

    fn cell_color(&self, world: &World, view: View, i: usize, p: ProvinceId) -> Rgb {
        let mut flags = self.flags[i];
        if matches!(self.looks[p].mark, Mark::None | Mark::Area) {
            flags &= !SECOND_ROW;
        }
        // обычная клетка внутри провинции: цвет уже готов
        if flags == 0 && !self.fronts.contains_key(&p) {
            self.palette[p * KINDS + self.kinds[i] as usize]
        } else {
            self.special_color(world, &world.map.cells, view, i, p)
        }
    }

    /// Цвет клетки, где есть граница, река, берег или бой.
    fn special_color(
        &self,
        world: &World,
        cells: &[i16],
        view: View,
        i: usize,
        p: ProvinceId,
    ) -> Rgb {
        let flags = self.flags[i];
        let look = &self.looks[p];
        let holder = self.holder[i];
        let kind = self.kinds[i] as usize;

        // граница страны и линия фронта: сравниваем хозяев соседних клеток
        let mut country_border = flags & OUTER_BORDER != 0;
        let mut front_line = false;
        for j in neighbors(i, self.cols, self.rows).flatten() {
            if cells[j] >= 0 && self.holder[j] != holder {
                if cells[j] == cells[i] {
                    front_line = true;
                } else {
                    country_border = true;
                }
            }
        }

        let taken = holder != look.holder; // клетку уже занял наступающий
        let mut c = if taken {
            let attacker = soft(world.countries[holder as usize].color);
            let base = match view.mode {
                MapMode::Political | MapMode::Areas => attacker,
                _ => mix(look.color, attacker, 0.6),
            };
            // светлые полоски: здесь ещё идёт бой
            let stripe = kind >= KINDS / 2;
            mix(base, WHITE, if stripe { 0.34 } else { 0.1 })
        } else {
            self.palette[p * KINDS + kind]
        };

        if flags & HAS_RIVER != 0 {
            c = if country_border {
                BORDER_RIVER
            } else {
                // издалека река чуть бледнее, чтобы не спорить с границами
                mix(c, RIVER, if view.zoom == Zoom::Far { 0.8 } else { 0.92 })
            };
        } else if country_border {
            c = mix(shade(if taken { c } else { look.color }, 0.5), BORDER, 0.55);
        } else if flags & COAST != 0 {
            c = shade(c, 0.78);
        }
        if front_line {
            c = if taken { FRONT_LINE } else { shade(c, 0.5) };
        }
        if self.bridge[i] {
            c = BRIDGE;
        }
        match look.mark {
            Mark::Selected if flags & (PROVINCE_EDGE | SECOND_ROW) != 0 => c = SELECTED_EDGE,
            Mark::Highlighted if flags & (PROVINCE_EDGE | SECOND_ROW) != 0 => c = HIGHLIGHT,
            Mark::Area if flags & AREA_EDGE_BIT != 0 => c = mix(c, AREA_EDGE, 0.8),
            _ => {}
        }
        c
    }

    fn current_looks(&self, world: &World, view: View) -> Vec<Look> {
        let selected_area = view.selected.map(|p| world.map.provinces[p].area);
        (0..world.provinces.len())
            .map(|p| {
                let area = world.map.provinces[p].area;
                let (color, stripes) = self.province_colors(world, view, p);
                let mark = if view.highlighted == Some(p) {
                    Mark::Highlighted
                } else if view.selected == Some(p) {
                    Mark::Selected
                } else if selected_area == Some(area) {
                    Mark::Area
                } else {
                    Mark::None
                };
                Look {
                    color,
                    stripes,
                    mark,
                    holder: world.provinces[p].controller as u8,
                }
            })
            .collect()
    }

    /// Цвет провинции и цвет полосок на ней в выбранном режиме карты.
    fn province_colors(&self, world: &World, view: View, p: ProvinceId) -> (Rgb, Rgb) {
        let def = &world.map.provinces[p];
        let area = &world.areas[def.area];
        let country = |c: usize| soft(world.countries[c].color);
        let holder = world.provinces[p].controller;
        let plain = |c: Rgb| (c, c);
        match view.mode {
            // занятая земля: полоски цвета законного владельца
            MapMode::Political => (country(holder), country(world.owner_of(p))),
            // область целиком цвета той страны, что ею управляет,
            // полоски там, где провинцию держат чужие войска
            MapMode::Areas => {
                let tone = self.area_tone[def.area];
                let color = area_shade(country(area.controller), tone);
                if holder == area.controller {
                    plain(color)
                } else {
                    (color, country(holder))
                }
            }
            MapMode::Terrain => plain(terrain_color(def.terrain)),
            MapMode::Industry => plain(industry_color(area.factories())),
            MapMode::Resources => {
                let index = Resource::ALL.iter().position(|&r| r == view.resource);
                let amount = area.resources[index.unwrap_or(0)];
                plain(resource_color(view.resource, amount))
            }
            MapMode::Infrastructure => plain(infrastructure_color(area.infrastructure)),
        }
    }

    fn current_fronts(
        &mut self,
        world: &World,
        day_fraction: f32,
    ) -> BTreeMap<ProvinceId, Vec<Front>> {
        let mut fronts: BTreeMap<ProvinceId, Vec<Front>> = BTreeMap::new();
        for b in &world.battles {
            let cells = &self.province_cells[b.target];
            let order = self
                .fill_orders
                .entry((b.target, b.from))
                .or_insert_with(|| fill_order(world, cells, b.target, b.from));
            let share = battle_share(b, day_fraction);
            fronts.entry(b.target).or_default().push(Front {
                attacker: b.attacker as u8,
                from: b.from,
                cells: (order.cells.len() as f32 * share).round() as usize,
                crossing: b.crossing > 0,
            });
        }
        fronts
    }

    /// Записывает, кто держит каждую клетку провинции.
    fn fill_holders(&mut self, p: ProvinceId, holder: u8, fronts: Option<&Vec<Front>>) {
        for &c in &self.province_cells[p] {
            self.holder[c as usize] = holder;
            self.bridge[c as usize] = false;
        }
        // если бьют с нескольких сторон, спорную клетку получает тот, кто начал раньше
        for f in fronts.into_iter().flatten().rev() {
            let order = &self.fill_orders[&(p, f.from)];
            for &c in &order.cells[..f.cells.min(order.cells.len())] {
                self.holder[c as usize] = f.attacker;
            }
            if f.crossing {
                for &c in &order.entry {
                    let (x, y) = (c as usize % self.cols, c as usize / self.cols);
                    self.bridge[c as usize] = (x + y) % 5 < 2;
                }
            }
        }
    }
}

/// Какую долю провинции закрасить: плавно от вчерашнего дня к завтрашнему.
fn battle_share(b: &Battle, day_fraction: f32) -> f32 {
    let share = if b.progress <= b.rate {
        // первый день боя: начинаем с нуля, без скачка
        2.0 * b.rate * day_fraction
    } else {
        b.progress + b.rate * day_fraction
    };
    share.clamp(0.0, 1.0)
}

/// Четыре соседние клетки: справа, снизу, слева, сверху (None за краем карты).
fn neighbors(i: usize, cols: usize, rows: usize) -> impl Iterator<Item = Option<usize>> {
    let x = i % cols;
    [
        (x + 1 < cols).then(|| i + 1),
        (i + cols < cols * rows).then(|| i + cols),
        (x > 0).then(|| i - 1),
        (i >= cols).then(|| i - cols),
    ]
    .into_iter()
}

fn put(pixels: &mut [u8], i: usize, c: Rgb) {
    pixels[i * 4..i * 4 + 4].copy_from_slice(&[c[0], c[1], c[2], 255]);
}

// ---------- заливка боя ----------

/// Клетки провинции target по порядку заливки: от провинции from вглубь.
/// Провинция может состоять из нескольких кусков (острова): дальние куски идут позже,
/// но в конце залита вся провинция.
pub fn fill_order(world: &World, cells: &[u32], target: ProvinceId, from: ProvinceId) -> FillOrder {
    let map = &world.map;
    let (cols, rows) = (map.cols as usize, map.rows as usize);
    let gap = |a: u32, x: f32, y: f32| {
        let (ax, ay) = (
            (a as usize % cols) as f32 + 0.5,
            (a as usize / cols) as f32 + 0.5,
        );
        ((ax - x).powi(2) + (ay - y).powi(2)).sqrt()
    };

    // войска входят там, где провинции касаются друг друга
    let mut entry: Vec<u32> = cells
        .iter()
        .copied()
        .filter(|&c| {
            neighbors(c as usize, cols, rows)
                .flatten()
                .any(|j| map.cells[j] == from as i16)
        })
        .collect();
    if entry.is_empty() {
        // десант: высаживаемся в клетке, ближайшей к провинции, откуда идёт удар
        let (fx, fy) = map.provinces[from].label;
        let nearest = cells
            .iter()
            .copied()
            .min_by(|&a, &b| gap(a, fx as f32, fy as f32).total_cmp(&gap(b, fx as f32, fy as f32)));
        entry.extend(nearest);
    }

    // расстояния храним в прямоугольнике вокруг провинции, с запасом в клетку
    let xs = || cells.iter().map(|&c| c as usize % cols);
    let left = xs().min().unwrap_or(0);
    let width = xs().max().unwrap_or(0) - left + 1;
    let top = cells.first().map_or(0, |&c| c as usize / cols);
    let bottom = cells.last().map_or(0, |&c| c as usize / cols);
    let at = |c: u32| (c as usize / cols - top) * width + c as usize % cols - left;
    const UNKNOWN: f32 = -1.0;
    let mut dist = vec![UNKNOWN; width * (bottom - top + 1)];
    let mut queue: VecDeque<u32> = VecDeque::new();
    for &c in &entry {
        dist[at(c)] = 0.0;
        queue.push_back(c);
    }
    // середина места входа: от неё меряем расстояние до островов
    let n = entry.len().max(1) as f32;
    let mx = entry
        .iter()
        .map(|&c| (c as usize % cols) as f32)
        .sum::<f32>()
        / n
        + 0.5;
    let my = entry
        .iter()
        .map(|&c| (c as usize / cols) as f32)
        .sum::<f32>()
        / n
        + 0.5;
    loop {
        while let Some(c) = queue.pop_front() {
            let d = dist[at(c)];
            for j in neighbors(c as usize, cols, rows).flatten() {
                let j32 = j as u32;
                if map.cells[j] == target as i16 && dist[at(j32)] == UNKNOWN {
                    dist[at(j32)] = d + 1.0;
                    queue.push_back(j32);
                }
            }
        }
        // остались незалитые куски: берём ближайший
        let next = cells
            .iter()
            .copied()
            .filter(|&c| dist[at(c)] == UNKNOWN)
            .min_by(|&a, &b| gap(a, mx, my).total_cmp(&gap(b, mx, my)));
        let Some(c) = next else { break };
        dist[at(c)] = gap(c, mx, my);
        queue.push_back(c);
    }

    // лёгкая волна, чтобы фронт шёл живыми языками, а не ровной линией
    let wave = |c: u32| {
        let (x, y) = ((c as usize % cols) as f32, (c as usize / cols) as f32);
        ((x * 0.28 + y * 0.18).sin() + (y * 0.3 - x * 0.13).sin()) * 2.4
    };
    let mut order: Vec<(f32, u32)> = cells.iter().map(|&c| (dist[at(c)] + wave(c), c)).collect();
    order.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    FillOrder {
        cells: order.into_iter().map(|(_, c)| c).collect(),
        entry,
    }
}

// ---------- цвета ----------

fn shade(c: Rgb, k: f32) -> Rgb {
    c.map(|v| (v as f32 * k).clamp(0.0, 255.0) as u8)
}

fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let f = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    [f(a[0], b[0]), f(a[1], b[1]), f(a[2], b[2])]
}

/// Цвет страны на карте: чуть мягче и теплее, чем в данных.
fn soft(c: Rgb) -> Rgb {
    mix(c, PAPER, 0.24)
}

/// Готовит все цвета провинции: каждый узор с каждой границей.
fn fill_palette(palette: &mut [Rgb], look: &Look, style: &Style) {
    let s = style.pattern;
    // дома видны в любом режиме, но на картах с числами бледнее
    let town = (0.9 * s).clamp(0.3, 1.0);
    for stripe in [false, true] {
        if stripe && look.stripes == look.color {
            palette.copy_within(..KINDS / 2, KINDS / 2);
            break;
        }
        let base = if stripe { look.stripes } else { look.color };
        let ground = mix(base, [240, 224, 190], 0.5 * town);
        for pattern in 0..PATTERNS {
            let drawn = match pattern {
                LIGHT => mix(base, [255, 246, 214], 0.2 * s),
                DARK => mix(base, [84, 74, 56], 0.17 * s),
                DEEP => mix(base, [70, 64, 52], 0.31 * s),
                GROUND => ground,
                SHADOW => mix(ground, [96, 78, 62], 0.4 * town),
                ROOF_LIT => mix(ground, [214, 124, 84], town),
                ROOF => mix(ground, [176, 86, 62], town),
                WALL => mix(ground, [252, 243, 220], town),
                WINDOW => mix(ground, [112, 96, 92], town),
                SPIRE_LIT => mix(ground, [116, 166, 152], town),
                SPIRE => mix(ground, [70, 118, 112], town),
                TREE => mix(ground, [122, 146, 90], town),
                _ => base,
            };
            for line in 0..LINES {
                let lined = match line {
                    PROVINCE_LINE => shade(drawn, style.province_line),
                    AREA_LINE => shade(base, style.area_line),
                    _ => drawn,
                };
                palette[kind(pattern, line, stripe) as usize] = match look.mark {
                    Mark::None => lined,
                    Mark::Area => mix(lined, [255, 246, 214], 0.17),
                    Mark::Selected => mix(lined, WHITE, 0.42),
                    Mark::Highlighted => mix(lined, HIGHLIGHT, 0.45),
                };
            }
        }
    }
}

/// Цвета режимов карты открыты: ими же рисует условные обозначения панель.
pub fn terrain_color(t: Terrain) -> Rgb {
    match t {
        Terrain::Plains => [182, 194, 128],
        Terrain::Forest => [120, 156, 104],
        Terrain::Mountains => [182, 160, 134],
        Terrain::Marsh => [134, 168, 152],
        Terrain::City => [196, 176, 160],
        Terrain::Desert => [230, 206, 150],
    }
}

/// Заводы области: от пустой бумаги к яркому огню.
const INDUSTRY: [Rgb; 5] = [
    NOTHING,
    [234, 206, 142],
    [232, 166, 88],
    [212, 112, 58],
    [160, 58, 44],
];

/// Инфраструктура 0..5: от красного к зелёному.
const INFRASTRUCTURE: [Rgb; 6] = [
    [172, 74, 62],
    [208, 112, 78],
    [230, 160, 92],
    [228, 206, 120],
    [166, 190, 108],
    [98, 156, 102],
];

/// Чем больше заводов в области, тем гуще цвет. 12 и больше: самый густой.
pub fn industry_color(factories: u32) -> Rgb {
    ramp(&INDUSTRY, (factories as f32 / 12.0).powf(0.8))
}

pub fn infrastructure_color(level: u32) -> Rgb {
    INFRASTRUCTURE[(level as usize).min(INFRASTRUCTURE.len() - 1)]
}

/// Плавный цвет по шкале 0..1.
fn ramp(stops: &[Rgb], k: f32) -> Rgb {
    let pos = k.clamp(0.0, 1.0) * (stops.len() - 1) as f32;
    let i = (pos as usize).min(stops.len() - 2);
    mix(stops[i], stops[i + 1], pos - i as f32)
}

/// Добыча ресурса 0..10: чем больше, тем гуще. Где ресурса нет, земля серая.
pub fn resource_color(resource: Resource, amount: u8) -> Rgb {
    if amount == 0 {
        return NOTHING;
    }
    let full = match resource {
        Resource::Coal => [62, 66, 80],
        Resource::Iron => [176, 68, 42],
        Resource::Oil => [120, 60, 146],
        Resource::Rare => [24, 128, 122],
        Resource::Grain => [206, 142, 20],
    };
    mix(NOTHING, full, 0.25 + 0.075 * amount.min(10) as f32)
}

/// Несколько оттенков одного цвета для карты областей: страна остаётся узнаваемой,
/// а соседние области не сливаются.
fn area_shade(c: Rgb, tone: u8) -> Rgb {
    let brightness = (c[0] as u32 + c[1] as u32 + c[2] as u32) / 3;
    if brightness > 190 {
        // белую страну светлее не сделать, поэтому только темнее
        return shade(c, [1.0, 0.78, 0.9, 0.62, 0.84, 0.7][tone as usize]);
    }
    match tone {
        0 => c,
        1 => mix(c, WHITE, 0.32),
        2 => shade(c, 0.70),
        3 => mix(c, [255, 214, 130], 0.22),
        4 => shade(c, 0.84),
        _ => mix(c, WHITE, 0.16),
    }
}

/// Раздаёт областям оттенки так, чтобы у соседних они были разными.
fn area_tones(world: &World) -> Vec<u8> {
    let map = &world.map;
    let mut tones = vec![u8::MAX; map.areas.len()];
    for a in 0..map.areas.len() {
        let mut used = [false; 6];
        for &p in &map.areas[a].provinces {
            for &q in &map.provinces[p].land_neighbors {
                let tone = tones[map.provinces[q].area];
                if map.provinces[q].area != a && tone != u8::MAX {
                    used[tone as usize] = true;
                }
            }
        }
        // начинаем перебор с разных мест, чтобы все оттенки встречались одинаково часто
        tones[a] = (0..6).map(|k| (k + a) % 6).find(|&t| !used[t]).unwrap_or(0) as u8;
    }
    tones
}

// ---------- узоры ----------

/// Случайное, но всегда одинаковое число для клетки.
fn noise(x: usize, y: usize) -> usize {
    let mut h = (x as u32).wrapping_mul(374_761_393) ^ (y as u32).wrapping_mul(668_265_263);
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    (h ^ (h >> 16)) as usize
}

type Picture = &'static [&'static [u8]];

fn ink(sign: u8) -> Option<u8> {
    Some(match sign {
        b'+' => LIGHT,
        b'-' => DARK,
        b'#' => DEEP,
        b's' => SHADOW,
        b'r' => ROOF_LIT,
        b'R' => ROOF,
        b'w' => WALL,
        b'o' => WINDOW,
        b't' => SPIRE_LIT,
        b'T' => SPIRE,
        b'g' => TREE,
        _ => return None,
    })
}

const PEAK: Picture = &[
    b".....+.....",
    b"....++#....",
    b"...+++##...",
    b"..++++###..",
    b".+++-+####.",
    b"++-----####",
];
const HILL: Picture = &[b"...++...", b".++++##.", b"+++--###"];
const FIR: Picture = &[
    b"..-...", b".--#..", b".-##..", b"---##.", b"--####", b"..#...",
];
const OAK: Picture = &[b".--..", b"---#.", b"--##.", b".##.."];
const REEDS: Picture = &[b"..+...+.", b"..-.+.-.", b"..-.-.-.", b"--------"];
const DUNE: Picture = &[b"....++++......", b"..++----++....", b"++--......--++"];
const GRASS: Picture = &[b"-.-", b".-."];

const COTTAGE: Picture = &[b"rrRR.", b"rRRRs", b"wwows"];
const HOUSE: Picture = &[b"rrRR.", b"rRRRs", b"wowos", b"wwwws"];
const TOWER_BLOCK: Picture = &[b"rrRR.", b"wowos", b"wwwws", b"wowos", b"wwwws"];
const HUT: Picture = &[b"rRR.", b"wows"];
const GARDEN: Picture = &[b"gg.", b"ggs"];
/// Приметное здание города: церковь, а в крупном городе собор с башней.
const CHURCH: Picture = &[
    b".t...", //
    b"tTT..", b"wwrR.", b"woRRs", b"wwwos",
];
const CATHEDRAL: Picture = &[
    b"....t.....",
    b"....t.....",
    b"...ttT....",
    b"..tttTT...",
    b"...wws....",
    b"...wos....",
    b".rrwwwRR..",
    b"rrRwowRRRs",
    b"wwwwwwwwws",
    b"wowoTowows",
];

/// Город крупный, если у его области такая промышленность (или это столица).
const BIG_CITY_INDUSTRY: u32 = 5;

/// Узоры всей карты. Картинка ставится, только если целиком помещается на своей земле,
/// поэтому обрезков деревьев и домов на границах не бывает.
fn draw_patterns(world: &World) -> Vec<u8> {
    let map = &world.map;
    let (cols, rows) = (map.cols as usize, map.rows as usize);
    let mut out = vec![FLAT; map.cells.len()];

    // природа: редкая сетка, каждая картинка чуть сдвинута в сторону
    let (step_x, step_y) = (14, 9);
    for slot_y in 0..rows / step_y {
        for slot_x in 0..cols / step_x {
            let dice = noise(slot_x, slot_y);
            let shift = if slot_y.is_multiple_of(2) {
                0
            } else {
                step_x / 2
            };
            let x = slot_x * step_x + shift + dice % 4;
            let y = slot_y * step_y + dice / 4 % 3;
            let Some(p) = map.province_at(x as i32, y as i32) else {
                continue;
            };
            let terrain = map.provinces[p].terrain;
            let chance = dice / 16 % 100;
            // (картинка, сколько из ста мест занято)
            let (picture, share) = match terrain {
                Terrain::Mountains if chance < 45 => (PEAK, 45),
                Terrain::Mountains => (HILL, 80),
                Terrain::Forest if chance.is_multiple_of(3) => (OAK, 85),
                Terrain::Forest => (FIR, 85),
                Terrain::Marsh => (REEDS, 60),
                Terrain::Desert => (DUNE, 40),
                Terrain::Plains => (GRASS, 18),
                Terrain::City => continue,
            };
            if chance >= share {
                continue;
            }
            stamp(world, &mut out, picture, (x as i32, y as i32), |q| {
                map.provinces[q].terrain == terrain
            });
        }
    }

    for (i, &p) in map.cells.iter().enumerate() {
        if p >= 0 && map.provinces[p as usize].terrain == Terrain::City {
            out[i] = GROUND;
        }
    }
    for def in &map.provinces {
        if def.terrain == Terrain::City {
            draw_city(world, &mut out, def.id);
        }
    }
    out
}

/// Рисует картинку левым верхним углом в `at`, если вся она ложится на подходящую
/// свободную землю.
fn stamp(
    world: &World,
    out: &mut [u8],
    picture: Picture,
    at: (i32, i32),
    fits: impl Fn(ProvinceId) -> bool,
) -> bool {
    let map = &world.map;
    let dots = || {
        picture.iter().enumerate().flat_map(move |(dy, line)| {
            line.iter()
                .enumerate()
                .filter_map(move |(dx, &sign)| Some((dx as i32, dy as i32, ink(sign)?)))
        })
    };
    let cell = |x: i32, y: i32| (y * map.cols as i32 + x) as usize;
    let free = |out: &[u8], x: i32, y: i32| {
        map.province_at(x, y).is_some_and(&fits)
            && !map.river[cell(x, y)]
            && matches!(out[cell(x, y)], FLAT | GROUND)
    };
    // тени место не нужно: где её некуда положить, там её просто нет
    let fit = dots().all(|(dx, dy, ink)| ink == SHADOW || free(out, at.0 + dx, at.1 + dy));
    if fit {
        for (dx, dy, ink) in dots() {
            let (x, y) = (at.0 + dx, at.1 + dy);
            if free(out, x, y) {
                out[cell(x, y)] = ink;
            }
        }
    }
    fit
}

/// Город: приметное здание посередине, вокруг ровные улицы с домами.
/// Чем крупнее город, тем он плотнее и выше.
fn draw_city(world: &World, out: &mut [u8], p: ProvinceId) {
    let map = &world.map;
    let def = &map.provinces[p];
    let area = &map.areas[def.area];
    let big = area.industry >= BIG_CITY_INDUSTRY || (area.capital && area.seat == p);
    let center = (def.label.0 as i32, def.label.1 as i32);
    let inside = |q: ProvinceId| q == p;

    // место для главного здания: ближайшее свободное к середине
    let place = |out: &mut [u8], picture: Picture, shift: i32| {
        let (w, h) = (picture[0].len() as i32, picture.len() as i32);
        let corner = (center.0 - w / 2 - shift, center.1 - h / 2 - shift);
        let mut spots: Vec<(i32, i32)> = (-6..=6)
            .flat_map(|dy| (-6..=6).map(move |dx| (dx, dy)))
            .collect();
        spots.sort_by_key(|(dx, dy)| dx * dx + dy * dy);
        spots.into_iter().any(|(dx, dy)| {
            let at = (corner.0 + dx, corner.1 + dy);
            stamp(world, out, picture, at, inside)
        })
    };
    // в маленьком городе церковь стоит сбоку, чтобы осталось место домам
    let roomy = big && def.cells >= 200;
    let _ = (roomy && place(out, CATHEDRAL, 0)) || place(out, CHURCH, 3);

    // улицы идут через каждые четыре-пять строк, дома встают вдоль них вплотную
    let reach = (def.cells as f32).sqrt() as i32;
    let step = if roomy { 5 } else { 4 };
    let mut houses = 0;
    let mut y = center.1 - reach;
    while y <= center.1 + reach {
        let mut x = center.0 - reach;
        while x <= center.0 + reach {
            let dice = noise(x.max(0) as usize, y.max(0) as usize) % 100;
            let near = (x - center.0).abs() + (y - center.1).abs() < reach * 2 / 3;
            let first = match dice {
                0..10 => GARDEN,
                10..60 if roomy && near => TOWER_BLOCK,
                10..60 if roomy => HOUSE,
                _ => COTTAGE,
            };
            // не влезло задуманное: пробуем дом поменьше
            let built = [first, COTTAGE, HUT, GARDEN].into_iter().find(|picture| {
                // все дома стоят на одной улице, высокие растут вверх
                let top = y + 4 - picture.len() as i32;
                stamp(world, out, picture, (x, top), inside)
            });
            houses += built.is_some_and(|picture| picture != GARDEN) as i32;
            x += built.map_or(1, |picture| picture[0].len() as i32);
        }
        y += step;
    }
    // тесный город, порезанный рекой: ставим домики где получится
    if houses < 2 {
        for y in center.1 - reach..=center.1 + reach {
            for x in center.0 - reach..=center.0 + reach {
                stamp(world, out, HUT, (x, y), inside);
            }
        }
    }
}

// ---------- море и чужие страны ----------

/// Для каждой клетки: сколько клеток до другой стихии. У моря считается расстояние
/// до суши, у суши 0 только на самом берегу. Дальше не считаем.
fn distance_to_land(world: &World) -> Vec<u8> {
    let map = &world.map;
    let (cols, rows) = (map.cols as usize, map.rows as usize);
    let mut dist = vec![u8::MAX; map.cells.len()];
    let mut queue = VecDeque::new();
    for (i, &cell) in map.cells.iter().enumerate() {
        let touches_sea = neighbors(i, cols, rows)
            .flatten()
            .any(|j| map.cells[j] == SEA);
        if cell != SEA && touches_sea {
            dist[i] = 0;
            queue.push_back(i);
        }
    }
    while let Some(i) = queue.pop_front() {
        if dist[i] >= 18 {
            continue;
        }
        // через шаг идём и наискосок: полосы глубины выходят округлыми, а не ромбами
        let (x, y) = ((i % cols) as i32, (i / cols) as i32);
        let diagonal = dist[i] % 2 == 1;
        let corners = [(-1, -1), (1, -1), (-1, 1), (1, 1)]
            .into_iter()
            .filter(|_| diagonal)
            .map(|(dx, dy)| (x + dx, y + dy))
            .filter(|&(x, y)| x >= 0 && y >= 0 && x < cols as i32 && y < rows as i32)
            .map(|(x, y)| y as usize * cols + x as usize);
        for j in neighbors(i, cols, rows).flatten().chain(corners) {
            if map.cells[j] == SEA && dist[j] == u8::MAX {
                dist[j] = dist[i] + 1;
                queue.push_back(j);
            }
        }
    }
    dist
}

/// Море: светлая полоса у берега, дальше ровно, изредка волна.
fn sea_color(to_land: u8, x: usize, y: usize) -> Rgb {
    match to_land {
        1 | 2 => [156, 186, 186],
        3..=6 => [134, 168, 174],
        7..=11 => [118, 155, 166],
        12..=18 => [107, 145, 160],
        _ => {
            let wave: [&[u8]; 3] = [b"...++++...", b".++....++.", b"+........+"];
            let (w, h) = (36, 18);
            let row = y / h;
            let x = x + if row.is_multiple_of(2) { 0 } else { w / 2 };
            let line = wave.get(y % h).and_then(|line| line.get(x % w));
            if line == Some(&b'+') && noise(x / w, row) % 100 < 22 {
                mix(DEEP_SEA, PAPER, 0.14)
            } else {
                DEEP_SEA
            }
        }
    }
}

/// Страны, которых нет в игре: пустая бумага.
fn neutral_color(coast: bool, x: usize, y: usize) -> Rgb {
    let base = if (x + y) % 8 < 2 {
        [190, 177, 150]
    } else {
        [198, 186, 160]
    };
    if coast { shade(base, 0.82) } else { base }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Заливка начинается у места удара и в конце покрывает всю провинцию,
    /// даже если она состоит из островов.
    #[test]
    fn fill_covers_whole_province() {
        let world = World::new_1936(1);
        let painter = MapPainter::new(&world);
        for target in 0..world.map.provinces.len() {
            let cells = &painter.province_cells[target];
            for (from, by_sea) in world.map.neighbors(target) {
                let order = fill_order(&world, cells, target, from);
                let mut sorted = order.cells.clone();
                sorted.sort_unstable();
                assert_eq!(&sorted, cells, "провинция {target}, удар из {from}");
                if !by_sea {
                    // по суше входим там, где провинции касаются друг друга
                    let c = order.entry[0] as usize;
                    let touches = neighbors(c, painter.cols, painter.rows)
                        .flatten()
                        .any(|j| world.map.cells[j] == from as i16);
                    assert!(touches);
                }
                // первые клетки стоят недалеко от входа
                let first = order.cells[0] as usize;
                let near = order.entry.iter().any(|&e| {
                    let e = e as usize;
                    let dx = (first % painter.cols).abs_diff(e % painter.cols);
                    let dy = (first / painter.cols).abs_diff(e / painter.cols);
                    dx + dy <= 10
                });
                assert!(near, "провинция {target}: заливка началась далеко от входа");
            }
        }
    }

    #[test]
    fn neighbour_areas_have_different_tones() {
        let world = World::new_1936(1);
        let tones = area_tones(&world);
        for p in &world.map.provinces {
            for &q in &p.land_neighbors {
                let other = world.map.provinces[q].area;
                assert!(p.area == other || tones[p.area] != tones[other]);
            }
        }
    }

    /// Обновление по частям даёт ту же картинку, что и полная перерисовка.
    #[test]
    fn partial_repaint_matches_full() {
        let mut world = World::new_1936(1);
        let mut view = View {
            mode: MapMode::Political,
            resource: Resource::Coal,
            zoom: Zoom::Middle,
            selected: None,
            highlighted: None,
        };
        let size = world.map.cells.len() * 4;
        let mut painter = MapPainter::new(&world);
        let mut pixels = vec![0; size];
        let id = |world: &World, code: &str| world.country_by_code(code).unwrap();
        for (a, b) in [("GER", "POL"), ("SOV", "FIN"), ("ITA", "FRA")] {
            let (a, b) = (id(&world, a), id(&world, b));
            world.declare_war(a, b).unwrap();
        }
        for day in 0..60 {
            world.step_day();
            view.selected = Some(day * 7);
            view.highlighted = (day % 3 == 0).then_some(day * 5);
            for part in [0.0, 0.5] {
                painter.plan(&world, view, part);
                painter.paint(&world, &mut pixels);
            }
        }
        let mut fresh = MapPainter::new(&world);
        let mut expected = vec![0; size];
        fresh.plan(&world, view, 0.5);
        fresh.paint(&world, &mut expected);
        assert!(pixels == expected);
    }

    /// Изменения не выходят за полосы, которые художник назвал изменившимися.
    #[test]
    fn changes_stay_inside_changed_strips() {
        let mut world = World::new_1936(1);
        let view = View {
            mode: MapMode::Political,
            resource: Resource::Coal,
            zoom: Zoom::Far,
            selected: None,
            highlighted: None,
        };
        let mut painter = MapPainter::new(&world);
        let mut pixels = vec![0; world.map.cells.len() * 4];
        painter.plan(&world, view, 0.0);
        painter.paint(&world, &mut pixels);
        let id = |code: &str| world.country_by_code(code).unwrap();
        let (a, b) = (id("GER"), id("POL"));
        world.declare_war(a, b).unwrap();
        for _ in 0..20 {
            world.step_day();
            let before = pixels.clone();
            painter.plan(&world, view, 0.5);
            painter.paint(&world, &mut pixels);
            let bytes = STRIP * painter.cols * 4;
            let strips = before.chunks(bytes).zip(pixels.chunks(bytes));
            for ((old, new), changed) in strips.zip(painter.changed_strips()) {
                assert!(changed || old == new);
            }
        }
    }

    /// Замер скорости: cargo test -p ezgame speed -- --ignored --nocapture
    #[test]
    #[ignore]
    fn speed() {
        let ms = |t: std::time::Instant| t.elapsed().as_secs_f32() * 1000.0;
        let mut world = World::new_1936(1);
        let mut view = View {
            mode: MapMode::Political,
            resource: Resource::Coal,
            zoom: Zoom::Far,
            selected: None,
            highlighted: None,
        };
        let t = std::time::Instant::now();
        let mut painter = MapPainter::new(&world);
        println!("new {:.1} мс", ms(t));
        let mut pixels = vec![0; world.map.cells.len() * 4];
        let t = std::time::Instant::now();
        painter.paint_background(&world, &mut pixels);
        println!("море {:.1} мс", ms(t));
        for mode in MapMode::ALL {
            view.mode = mode;
            let t = std::time::Instant::now();
            painter.plan(&world, view, 0.0);
            let plan = ms(t);
            painter.paint(&world, &mut pixels);
            println!("вся карта {:.1} мс, из них план {plan:.1}", ms(t));
        }
        let id = |code: &str| world.country_by_code(code).unwrap();
        let (a, b) = (id("GER"), id("POL"));
        world.declare_war(a, b).unwrap();
        let (mut worst, mut sum, mut strips) = (0.0f32, 0.0, 0);
        for _ in 0..40 {
            world.step_day();
            for part in [0.0, 0.25, 0.5, 0.75] {
                let t = std::time::Instant::now();
                painter.plan(&world, view, part);
                painter.paint(&world, &mut pixels);
                worst = worst.max(ms(t));
                sum += ms(t);
                strips += painter.changed_strips().iter().filter(|&&c| c).count();
            }
        }
        println!(
            "война: в среднем {:.1} мс, худший {worst:.1}, полос {:.1}",
            sum / 160.0,
            strips as f32 / 160.0
        );
    }
}
