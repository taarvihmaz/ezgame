//! Подписи поверх карты: страны, города, дивизии и бои.
//!
//! Чем ближе камера, тем подробнее: издалека видны страны, на среднем приближении
//! крупные города и фронт, вблизи провинции с дивизиями. Подписи не накладываются:
//! сначала ставим важное, остальное занимает свободное место или не рисуется.

use std::sync::Arc;

use bevy::prelude::{Transform, Vec2};
use bevy_egui::egui;
use egui::text::LayoutJob;
use egui::{Color32, FontId, Pos2, Rect, Stroke, StrokeKind, Vec2 as EVec2};
use sim::{CountryId, ProvinceId, World};

use crate::Game;
use crate::kit::{CARD, INK, RED, SMALL, color32};
use crate::map_paint::Zoom;
use crate::map_view::{CELL, cell_to_world};

/// Кусок страны без столицы подписываем, только если в нём столько клеток.
const BIG_PART: f32 = 12600.0;
/// Город крупный, если у его области такая промышленность (или это столица).
const BIG_CITY_INDUSTRY: u32 = 5;

/// Обводка букв: тёмно-коричневая, как рамки окон.
const OUTLINE: Color32 = INK;
/// В скольких точках проверяем, не залезла ли подпись на соседей.
const SAMPLES: usize = 9;
const NAME: Color32 = Color32::from_rgb(255, 250, 236);
const CITY: Color32 = Color32::from_rgb(255, 238, 190);

/// Где стоит провинция: в тылу, у границы или на фронте.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Zone {
    Rear,
    Border,
    Front,
}

/// Связный кусок суши одной страны.
struct Part {
    country: CountryId,
    x: f32,
    y: f32,
    cells: f32,
    /// Главный кусок страны: со столицей или самый большой.
    main: bool,
}

/// То, что меняется раз в день или при объявлении войны. Каждый кадр не считаем.
#[derive(Default)]
pub struct LabelCache {
    /// День и число войн, для которых всё посчитано.
    key: Option<(u32, usize)>,
    parts: Vec<Part>,
    zones: Vec<Zone>,
    /// Провинции-города от важных к мелким; true: крупный город.
    cities: Vec<(ProvinceId, bool)>,
}

impl LabelCache {
    fn refresh(&mut self, world: &World) {
        let key = Some((world.day, world.wars.len()));
        if self.key == key {
            return;
        }
        self.key = key;
        self.parts = country_parts(world);
        self.zones = zones(world);
        let map = &world.map;
        let is_capital = |p: ProvinceId| world.countries.iter().any(|c| c.alive && c.capital == p);
        let mut cities: Vec<(ProvinceId, u32)> = Vec::new();
        for def in map.provinces.iter().filter(|p| p.city.is_some()) {
            let area = &map.areas[def.area];
            let mut weight = area.industry * 2;
            if area.seat == def.id {
                weight += 1; // главный город области важнее второго
            }
            if is_capital(def.id) {
                weight += 100;
            }
            cities.push((def.id, weight));
        }
        cities.sort_by_key(|&(p, weight)| (std::cmp::Reverse(weight), p));
        self.cities = cities
            .into_iter()
            .map(|(p, weight)| (p, weight >= BIG_CITY_INDUSTRY * 2))
            .collect();
    }
}

/// Делит каждую страну на связные куски суши и находит середину каждого куска.
fn country_parts(world: &World) -> Vec<Part> {
    let n = world.provinces.len();
    let mut seen = vec![false; n];
    let mut parts = Vec::new();
    for start in 0..n {
        if seen[start] {
            continue;
        }
        let country = world.provinces[start].controller;
        let (mut sx, mut sy, mut cells) = (0.0f32, 0.0f32, 0.0f32);
        let mut has_capital = false;
        let mut stack = vec![start];
        seen[start] = true;
        while let Some(p) = stack.pop() {
            let def = &world.map.provinces[p];
            let w = def.cells as f32;
            sx += def.label.0 as f32 * w;
            sy += def.label.1 as f32 * w;
            cells += w;
            has_capital |= world.countries[country].capital == p;
            for &q in &def.land_neighbors {
                if !seen[q] && world.provinces[q].controller == country {
                    seen[q] = true;
                    stack.push(q);
                }
            }
        }
        parts.push(Part {
            country,
            x: sx / cells,
            y: sy / cells,
            cells,
            main: has_capital,
        });
    }
    parts.sort_by(|a, b| b.cells.total_cmp(&a.cells));
    // столица бывает на маленьком острове (Дания): самый большой кусок тоже главный
    let mut named = vec![false; world.countries.len()];
    for part in &mut parts {
        part.main |= !std::mem::replace(&mut named[part.country], true);
    }
    // остальные куски (колонии, захваченное) подписываем, только если они крупные
    parts.retain(|p| world.countries[p.country].alive && (p.main || p.cells >= BIG_PART));
    parts.sort_by_key(|p| !p.main);
    parts
}

fn zones(world: &World) -> Vec<Zone> {
    let n = world.countries.len();
    let mut hostile = vec![false; n * n];
    for w in &world.wars {
        hostile[w.attacker * n + w.defender] = true;
        hostile[w.defender * n + w.attacker] = true;
    }
    world
        .provinces
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let mut zone = Zone::Rear;
            for (other, by_sea) in world.map.neighbors(i) {
                let c = world.provinces[other].controller;
                if hostile[p.controller * n + c] {
                    return Zone::Front;
                }
                if c != p.controller && !by_sea {
                    zone = Zone::Border;
                }
            }
            zone
        })
        .collect()
}

/// Сколько дивизий в каждой провинции: гарнизон и те, кто оттуда наступает.
fn divisions(world: &World) -> Vec<f32> {
    let mut attacks = vec![0u32; world.countries.len()];
    for b in &world.battles {
        attacks[b.attacker] += 1;
    }
    let mut out: Vec<f32> = world.provinces.iter().map(|p| p.garrison).collect();
    for b in &world.battles {
        if world.provinces[b.from].controller == b.attacker {
            let country = &world.countries[b.attacker];
            out[b.from] += country.army() * country.offensive / attacks[b.attacker] as f32;
        }
    }
    out
}

/// Раскладывает подписи по экрану и помнит занятые места.
struct Board {
    painter: egui::Painter,
    screen: Rect,
    taken: Vec<Rect>,
}

impl Board {
    /// Занимает место, если оно на экране и свободно.
    fn take(&mut self, rect: Rect) -> bool {
        if !self.screen.intersects(rect) || self.taken.iter().any(|r| r.intersects(rect)) {
            return false;
        }
        self.taken.push(rect);
        true
    }

    /// Точка настолько далеко за экраном, что подпись оттуда не видна.
    fn outside(&self, pos: Pos2) -> bool {
        !self.screen.expand(150.0).contains(pos)
    }

    fn layout(&self, text: &str, font: FontId) -> Arc<egui::Galley> {
        let mut job =
            LayoutJob::simple(text.to_string(), font, Color32::PLACEHOLDER, f32::INFINITY);
        job.halign = egui::Align::Center;
        self.painter.layout_job(job)
    }

    /// Размер подписи на экране.
    fn measure(&self, text: &str, size: f32) -> EVec2 {
        self.layout(text, FontId::proportional(size.round())).size()
    }

    /// Пишет текст с обводкой в первом свободном месте из `shifts` (сдвиги от точки).
    fn text(&mut self, pos: Pos2, text: &str, size: f32, color: Color32, shifts: &[EVec2]) -> bool {
        // размер целый, чтобы не рисовать новый набор букв на каждый шаг колеса
        let font = FontId::proportional(size.round());
        let galley = self.layout(text, font);
        for &shift in shifts {
            let rect = Rect::from_center_size(pos + shift, galley.size());
            // строки выровнены по середине, поэтому и точка отсчёта вверху посередине
            let top = rect.center_top().round();
            if self.take(rect.expand2(EVec2::new(3.0, 0.0))) {
                // тёмная обводка: иначе белое не видно на светлых странах
                for (dx, dy) in [
                    (1.0, 1.0),
                    (-1.0, 1.0),
                    (1.0, -1.0),
                    (-1.0, -1.0),
                    (0.0, 2.0),
                ] {
                    let at = top + EVec2::new(dx, dy);
                    self.painter.galley(at, galley.clone(), OUTLINE);
                }
                self.painter.galley(top, galley, color);
                return true;
            }
        }
        false
    }

    /// Плашка с числом: дивизии в провинции или прогресс боя. Снизу полоска `mark`.
    fn chip(&mut self, pos: Pos2, text: String, fill: Color32, color: Color32, mark: Color32) {
        let font = FontId::proportional(SMALL);
        let galley = self.painter.layout_no_wrap(text, font, color);
        let size = (galley.size() + EVec2::new(8.0, 3.0)).round();
        let rect = Rect::from_min_size((pos - size / 2.0).round(), size);
        if !self.take(rect.expand(1.0)) {
            return;
        }
        self.painter.rect_filled(rect, 0.0, fill);
        let strip = Rect::from_min_max(rect.left_bottom() - EVec2::new(0.0, 3.0), rect.max);
        self.painter.rect_filled(strip, 0.0, mark);
        let line = Stroke::new(1.0, INK);
        self.painter
            .rect_stroke(rect, 0.0, line, StrokeKind::Outside);
        self.painter
            .galley(rect.min + EVec2::new(4.0, 0.0), galley, color);
    }

    fn square(&self, pos: Pos2, size: f32, color: Color32) {
        let rect = Rect::from_center_size(pos.round(), EVec2::splat(size));
        self.painter.rect_filled(rect, 0.0, color);
        self.painter
            .rect_stroke(rect, 0.0, Stroke::new(1.0, INK), StrokeKind::Outside);
    }
}

/// Рисует все подписи. `camera` и `scale`: где камера и сколько единиц мира в точке экрана.
pub fn draw(
    ctx: &egui::Context,
    game: &Game,
    cache: &mut LabelCache,
    camera: &Transform,
    scale: f32,
) {
    let world = &game.world;
    cache.refresh(world);
    let screen = ctx.content_rect();
    let cell_px = CELL / scale; // сколько точек экрана на одну клетку
    let center = camera.translation.truncate();
    let to_screen = |x: f32, y: f32| -> Pos2 {
        let d: Vec2 = (cell_to_world(world, x, y) - center) / scale;
        screen.center() + EVec2::new(d.x, -d.y)
    };
    let province_pos = |p: ProvinceId| {
        let (x, y) = world.map.provinces[p].label;
        to_screen(x as f32, y as f32)
    };
    // сам город не закрываем: число стоит над ним, имя под ним
    let number_pos = |p: ProvinceId| {
        let def = &world.map.provinces[p];
        let up = def
            .city
            .as_ref()
            .map_or(0.0, |_| city_radius(def.cells, cell_px) + 9.0);
        province_pos(p) - EVec2::new(0.0, up)
    };
    // уровни приближения те же, что у рисунка карты
    let zoom = Zoom::from_cell_size(cell_px);
    let close = zoom == Zoom::Close;
    let mut board = Board {
        painter: ctx.layer_painter(egui::LayerId::background()),
        screen,
        taken: Vec::new(),
    };

    if zoom == Zoom::Far {
        for part in &cache.parts {
            country_name(&mut board, world, part, to_screen(part.x, part.y), cell_px);
        }
        return;
    }

    for b in &world.battles {
        let pos = number_pos(b.target);
        if board.outside(pos) {
            continue;
        }
        if close {
            let progress = (b.progress + b.rate * game.day_fraction()).clamp(0.0, 1.0);
            let text = format!("бой {:.0}%", progress * 100.0);
            board.chip(pos - EVec2::new(0.0, 22.0), text, RED, CARD, RED);
        } else {
            let pos = pos - EVec2::new(0.0, 13.0);
            if board.take(Rect::from_center_size(pos, EVec2::splat(9.0))) {
                board.square(pos, 8.0, RED);
            }
        }
    }

    let counts = divisions(world);
    let numbers = |board: &mut Board, wanted: Zone| {
        for (p, &count) in counts.iter().enumerate() {
            if cache.zones[p] != wanted {
                continue;
            }
            // в тылу показываем только заметные силы, на фронте важна и часть дивизии
            let min = if wanted == Zone::Rear { 0.5 } else { 0.05 };
            let pos = number_pos(p);
            if count < min || board.outside(pos) {
                continue;
            }
            let text = if count < 0.95 {
                format!("{count:.1}")
            } else {
                format!("{count:.0}")
            };
            let frame = color32(world.countries[world.provinces[p].controller].color);
            board.chip(pos, text, CARD, INK, frame);
        }
    };

    numbers(&mut board, Zone::Front);
    if close {
        for &(p, big) in &cache.cities {
            city_name(&mut board, world, p, province_pos(p), cell_px, big);
        }
        numbers(&mut board, Zone::Border);
        numbers(&mut board, Zone::Rear);
    } else {
        for &(p, _) in cache.cities.iter().filter(|c| c.1) {
            city_name(&mut board, world, p, province_pos(p), cell_px, true);
        }
        numbers(&mut board, Zone::Border);
    }
}

/// Где стоит середина подписи: клетка карты и сколько точек экрана в клетке.
struct Spot {
    cell: (f32, f32),
    cell_px: f32,
}

impl Spot {
    /// Насколько подпись размера `size` со сдвигом `shift` залезает на чужую землю.
    /// `foreign`: чего стоит точка над этой провинцией, море ничего не стоит.
    fn spill(
        &self,
        world: &World,
        size: EVec2,
        shift: EVec2,
        foreign: impl Fn(ProvinceId) -> u32,
    ) -> u32 {
        let y = self.cell.1 + shift.y / self.cell_px;
        (0..SAMPLES)
            .filter_map(|i| {
                let along = i as f32 / (SAMPLES - 1) as f32 - 0.5;
                let x = self.cell.0 + (shift.x + size.x * along) / self.cell_px;
                world.map.province_at(x.round() as i32, y.round() as i32)
            })
            .map(foreign)
            .sum()
    }
}

fn country_name(board: &mut Board, world: &World, part: &Part, pos: Pos2, cell_px: f32) {
    // подпись по размеру страны на экране; совсем мелкие ждут приближения
    let size = part.cells.sqrt() * cell_px * 0.16;
    if size < 6.5 || board.outside(pos) {
        return;
    }
    let size = size.clamp(14.0, 36.0);
    let text = world.countries[part.country].name.to_uppercase();
    let spot = Spot {
        cell: (part.x, part.y),
        cell_px,
    };
    let foreign = |p: ProvinceId| (world.provinces[p].controller != part.country) as u32;
    // если имя залезает на соседей, сдвигаем его или пишем мельче
    let mut places: Vec<(u32, f32, EVec2)> = Vec::new();
    for size in [size, size * 0.85, size * 0.7] {
        let size = size.max(14.0);
        let rect = board.measure(&text, size);
        for (x, y) in [(0, 0), (1, 0), (-1, 0), (2, 0), (-2, 0), (0, 1), (0, -1)] {
            let shift = EVec2::new(x as f32, y as f32) * size;
            places.push((spot.spill(world, rect, shift, foreign), size, shift));
        }
    }
    places.sort_by_key(|place| place.0);
    for (_, size, shift) in places {
        if board.text(pos, &text, size, NAME, &[shift]) {
            return;
        }
    }
}

/// Половина высоты города на экране.
fn city_radius(cells: u32, cell_px: f32) -> f32 {
    (cells as f32).sqrt() * cell_px * 0.55
}

fn city_name(board: &mut Board, world: &World, p: ProvinceId, pos: Pos2, cell_px: f32, big: bool) {
    let Some(city) = &world.map.provinces[p].city else {
        return;
    };
    if board.outside(pos) {
        return;
    }
    let radius = city_radius(world.map.provinces[p].cells, cell_px);
    let below = EVec2::new(0.0, radius + 9.0);
    let size = if big { 16.0 } else { SMALL };
    board.text(pos, city, size, CITY, &[below, -below]);
}
