//! Раскраска карты: превращает состояние мира в пиксели, одна клетка карты = один пиксель.
//! Про окно и камеру этот файл ничего не знает.
//!
//! Как это сделано быстрым:
//! 1. Всё, что не меняется за партию (море, рисунок рельефа, границы областей и провинций,
//!    реки), считается один раз при старте и хранится для каждой клетки.
//! 2. У каждой провинции есть готовая маленькая палитра. Обычная клетка просто берёт из неё цвет.
//! 3. Художник помнит, что уже нарисовано, и перерисовывает только изменившиеся провинции.

use std::collections::{BTreeMap, HashMap, VecDeque};

use sim::map::{NEUTRAL_LAND, SEA};
use sim::{Battle, ProvinceId, Resource, Terrain, World};

use crate::MapMode;

type Rgb = [u8; 3];

const WHITE: Rgb = [255, 255, 255];
/// Глубокое море. Этим же цветом залит фон окна за краем карты.
pub const DEEP_SEA: Rgb = [27, 47, 80];
const RIVER: Rgb = [70, 134, 214];
/// Река, по которой идёт граница страны: тёмная, чтобы граница читалась.
const BORDER_RIVER: Rgb = [24, 50, 104];
/// Передний край наступления.
const FRONT_LINE: Rgb = [255, 226, 150];
/// Мостки там, где войска наводят переправу.
const BRIDGE: Rgb = [240, 214, 150];
const SELECTED_EDGE: Rgb = [255, 255, 255];
const AREA_EDGE: Rgb = [255, 232, 160];
const HIGHLIGHT: Rgb = [90, 226, 255];

// ---------- рисунок на клетке (не меняется за партию) ----------

/// Что нарисовано на клетке: узор рельефа.
const FLAT: u8 = 0;
const LIGHT: u8 = 1;
const DARK: u8 = 2;
const DEEP: u8 = 3;
const HOUSE: u8 = 4;
const STREET: u8 = 5;
const PATTERNS: u8 = 6;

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
        if cell_px < 2.6 {
            Zoom::Far
        } else if cell_px < 5.5 {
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
        Zoom::Middle => (0.87, 0.66),
        Zoom::Close => (0.80, 0.58),
    };
    let near = match zoom {
        Zoom::Far => 0.6,
        Zoom::Middle => 0.85,
        Zoom::Close => 1.0,
    };
    let pattern = match mode {
        MapMode::Terrain => 1.7 * near,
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
                    if !rim[other as usize].contains(&(i as u32)) {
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
                let pattern = terrain_pattern(map.provinces[p].terrain, x, y);
                kinds[i] = kind(pattern, line, (x + y) % 6 < 2);
                flags[i] = f;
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
        for r in &self.repaint {
            let p = r.province;
            let palette = &self.palette[p * KINDS..(p + 1) * KINDS];
            let calm = !self.fronts.contains_key(&p);
            for &c in &self.province_cells[p] {
                let i = c as usize;
                // обычная клетка внутри провинции: цвет уже готов
                let color = if calm && self.flags[i] == 0 {
                    palette[self.kinds[i] as usize]
                } else {
                    self.special_color(world, cells, view, i, p)
                };
                put(pixels, i, color);
            }
            if r.with_rim {
                for &c in &self.rim[p] {
                    let i = c as usize;
                    let color = self.special_color(world, cells, view, i, cells[i] as usize);
                    put(pixels, i, color);
                }
            }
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
            let attacker = world.countries[holder as usize].color;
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
                mix(c, RIVER, if view.zoom == Zoom::Far { 0.7 } else { 0.9 })
            };
        } else if country_border {
            c = shade(if taken { c } else { look.color }, 0.34);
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
            Mark::Selected if flags & PROVINCE_EDGE != 0 => c = SELECTED_EDGE,
            Mark::Highlighted if flags & PROVINCE_EDGE != 0 => c = HIGHLIGHT,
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
        let country = |c: usize| world.countries[c].color;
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
                    self.bridge[c as usize] = (x + y).is_multiple_of(3);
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

    let mut dist: HashMap<u32, f32> = HashMap::with_capacity(cells.len());
    let mut queue: VecDeque<u32> = VecDeque::new();
    for &c in &entry {
        dist.insert(c, 0.0);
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
            let d = dist[&c];
            for j in neighbors(c as usize, cols, rows).flatten() {
                let j32 = j as u32;
                if map.cells[j] == target as i16 && !dist.contains_key(&j32) {
                    dist.insert(j32, d + 1.0);
                    queue.push_back(j32);
                }
            }
        }
        // остались незалитые куски: берём ближайший
        let next = cells
            .iter()
            .copied()
            .filter(|c| !dist.contains_key(c))
            .min_by(|&a, &b| gap(a, mx, my).total_cmp(&gap(b, mx, my)));
        let Some(c) = next else { break };
        dist.insert(c, gap(c, mx, my));
        queue.push_back(c);
    }

    // лёгкая волна, чтобы фронт шёл живыми языками, а не ровной линией
    let wave = |c: u32| {
        let (x, y) = ((c as usize % cols) as f32, (c as usize / cols) as f32);
        ((x * 0.55 + y * 0.35).sin() + (y * 0.6 - x * 0.25).sin()) * 1.3
    };
    let mut order: Vec<(f32, u32)> = cells.iter().map(|&c| (dist[&c] + wave(c), c)).collect();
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

/// Готовит все цвета провинции: каждый узор с каждой границей.
fn fill_palette(palette: &mut [Rgb], look: &Look, style: &Style) {
    for stripe in [false, true] {
        let base = if stripe { look.stripes } else { look.color };
        for pattern in 0..PATTERNS {
            let s = style.pattern;
            let drawn = match pattern {
                LIGHT => mix(base, [255, 250, 225], 0.16 * s),
                DARK => shade(base, 1.0 - 0.13 * s),
                DEEP => shade(base, 1.0 - 0.27 * s),
                HOUSE => mix(base, [236, 230, 218], (0.62 * s).clamp(0.35, 0.8)),
                STREET => mix(base, [120, 116, 116], (0.62 * s).clamp(0.35, 0.8)),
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
        Terrain::Plains => [140, 168, 92],
        Terrain::Forest => [66, 116, 66],
        Terrain::Mountains => [142, 122, 100],
        Terrain::Marsh => [84, 128, 122],
        Terrain::City => [150, 142, 138],
        Terrain::Desert => [214, 188, 128],
    }
}

/// Заводы области: от пустого серого к яркому огню.
const INDUSTRY: [Rgb; 5] = [
    [62, 62, 72],
    [112, 76, 66],
    [176, 98, 52],
    [232, 150, 48],
    [255, 222, 110],
];

/// Инфраструктура 0..5: от красного к зелёному.
const INFRASTRUCTURE: [Rgb; 6] = [
    [140, 34, 38],
    [192, 70, 44],
    [222, 134, 54],
    [218, 196, 78],
    [142, 184, 82],
    [62, 156, 86],
];

/// Чем больше заводов в области, тем ярче. 12 и больше: самый яркий цвет.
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

/// Добыча ресурса 0..10: чем больше, тем ярче. Где ресурса нет, земля серая.
pub fn resource_color(resource: Resource, amount: u8) -> Rgb {
    if amount == 0 {
        return [62, 62, 72];
    }
    let bright = match resource {
        Resource::Coal => [226, 232, 250],
        Resource::Iron => [246, 112, 66],
        Resource::Oil => [206, 104, 250],
        Resource::Rare => [78, 232, 206],
        Resource::Grain => [255, 214, 74],
    };
    mix([76, 76, 88], bright, 0.18 + 0.082 * amount.min(10) as f32)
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

/// Кусочек узора: сетка из маленьких картинок, ряды сдвинуты, часть картинок пропущена.
fn stamp(picture: &[&[u8]], x: usize, y: usize, skip: usize) -> u8 {
    let (h, w) = (picture.len(), picture[0].len());
    let row = y / h;
    let x = x + if row.is_multiple_of(2) { 0 } else { w / 2 };
    if noise(x / w, row) % 100 < skip {
        return FLAT;
    }
    match picture[y % h][x % w] {
        b'+' => LIGHT,
        b'-' => DARK,
        b'#' => DEEP,
        _ => FLAT,
    }
}

/// Узор рельефа: горы с тенью, деревья, болотные кочки, дюны, кварталы.
fn terrain_pattern(terrain: Terrain, x: usize, y: usize) -> u8 {
    match terrain {
        Terrain::Mountains => {
            let peak: [&[u8]; 5] = [
                b"...+....", //
                b"..++#...",
                b".+++##..",
                b"+++-###.",
                b"........",
            ];
            stamp(&peak, x, y, 12)
        }
        Terrain::Forest => {
            let tree: [&[u8]; 5] = [
                b"..-...", //
                b".-#-..", b".-##..", b"..#...", b"......",
            ];
            stamp(&tree, x, y, 15)
        }
        Terrain::Marsh => {
            let reeds: [&[u8]; 4] = [b"........", b".-+-....", b"-----...", b"........"];
            stamp(&reeds, x, y, 10)
        }
        Terrain::Desert => {
            let dune: [&[u8]; 6] = [
                b"............",
                b"...+++......",
                b".++...++....",
                b"-.......--..",
                b"............",
                b"............",
            ];
            stamp(&dune, x, y, 35)
        }
        Terrain::City => {
            if (x + y).is_multiple_of(2) {
                HOUSE
            } else {
                STREET
            }
        }
        Terrain::Plains => match noise(x, y) % 40 {
            0 => LIGHT,
            1 | 2 => DARK,
            _ => FLAT,
        },
    }
}

// ---------- море и чужие страны ----------

/// Для каждой клетки: сколько клеток до другой стихии. У моря считается расстояние
/// до суши, у суши 0 только на самом берегу. Дальше 9 не считаем.
fn distance_to_land(world: &World) -> Vec<u8> {
    let map = &world.map;
    let (cols, rows) = (map.cols as usize, map.rows as usize);
    let mut dist = vec![u8::MAX; map.cells.len()];
    let mut queue = VecDeque::new();
    for i in 0..map.cells.len() {
        let touches_sea = neighbors(i, cols, rows)
            .flatten()
            .any(|j| map.cells[j] == SEA);
        if map.cells[i] != SEA && touches_sea {
            dist[i] = 0;
            queue.push_back(i);
        }
    }
    while let Some(i) = queue.pop_front() {
        if dist[i] >= 9 {
            continue;
        }
        for j in neighbors(i, cols, rows).flatten() {
            if map.cells[j] == SEA && dist[j] == u8::MAX {
                dist[j] = dist[i] + 1;
                queue.push_back(j);
            }
        }
    }
    dist
}

fn sea_color(to_land: u8, x: usize, y: usize) -> Rgb {
    let bands: [Rgb; 4] = [[62, 104, 146], [46, 82, 124], [38, 66, 106], [31, 55, 92]];
    // между полосами глубины точки идут вперемешку
    let dither = (x + y) % 2;
    match to_land as usize {
        1 => bands[0],
        2 => bands[1],
        3 => bands[1 + dither],
        4 | 5 => bands[2],
        6 => bands[2 + dither],
        7 | 8 => bands[3],
        9 if dither == 0 => bands[3],
        _ => {
            let wave: [&[u8]; 6] = [
                b"................",
                b"....++..........",
                b"..++..++........",
                b"................",
                b"................",
                b"................",
            ];
            if stamp(&wave, x, y, 60) == LIGHT {
                [35, 58, 95]
            } else {
                DEEP_SEA
            }
        }
    }
}

fn neutral_color(coast: bool, x: usize, y: usize) -> Rgb {
    let base = if (x + y).is_multiple_of(4) {
        [88, 84, 78]
    } else {
        [97, 92, 85]
    };
    if coast { shade(base, 0.8) } else { base }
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
                    dx + dy <= 5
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
}
