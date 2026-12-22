//! Подписи поверх карты: страны, области, города, дивизии и бои.
//!
//! Чем ближе камера, тем подробнее: издалека видны страны, на среднем приближении
//! области и крупные города, вблизи провинции с дивизиями. Подписи не накладываются:
//! сначала ставим важное, остальное занимает свободное место или не рисуется.

use std::sync::Arc;

use bevy::prelude::{Transform, Vec2};
use bevy_egui::egui;
use egui::text::LayoutJob;
use egui::{Color32, FontId, Pos2, Rect, Stroke, StrokeKind, Vec2 as EVec2};
use sim::{AreaId, CountryId, ProvinceId, World};

use crate::Game;
use crate::kit::color32;
use crate::map_paint::Zoom;
use crate::map_view::{CELL, cell_to_world};

/// Кусок страны без столицы подписываем, только если в нём столько клеток.
const BIG_PART: f32 = 3150.0;
/// Город крупный, если у его области такая промышленность (или это столица).
const BIG_CITY_INDUSTRY: u32 = 5;

const OUTLINE: Color32 = Color32::from_black_alpha(225);
/// В скольких точках проверяем, не залезла ли подпись на соседей, и сколько ей простительно.
const SAMPLES: usize = 9;
const MAX_SPILL: u32 = 3;
const CITY: Color32 = Color32::from_rgb(255, 244, 214);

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
    /// Номера областей от больших к маленьким.
    areas: Vec<usize>,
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
        self.areas = (0..map.areas.len()).collect();
        self.areas
            .sort_by_key(|&a| std::cmp::Reverse(map.areas[a].cells));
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
    /// Размер цифр в рамках.
    chip_size: f32,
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
            let top = rect.center_top();
            if self.take(rect.expand2(EVec2::new(3.0, 0.0))) {
                // тёмная обводка: иначе белое не видно на светлых странах
                for (dx, dy) in [(1.0, 1.0), (-1.0, 1.0), (1.0, -1.0), (-1.0, -1.0)] {
                    let at = top + EVec2::new(dx, dy);
                    self.painter.galley(at, galley.clone(), OUTLINE);
                }
                self.painter.galley(top, galley, color);
                return true;
            }
        }
        false
    }

    /// Число в рамке: дивизии в провинции или прогресс боя.
    fn chip(&mut self, pos: Pos2, text: String, fill: Color32, frame: Color32) -> bool {
        let galley =
            self.painter
                .layout_no_wrap(text, FontId::monospace(self.chip_size), Color32::WHITE);
        let rect = Rect::from_center_size(pos, galley.size() + EVec2::new(6.0, 2.0));
        if !self.take(rect) {
            return false;
        }
        self.painter.rect_filled(rect, 0.0, fill);
        self.painter
            .rect_stroke(rect, 0.0, Stroke::new(1.0, frame), StrokeKind::Inside);
        let at = rect.min + EVec2::new(3.0, 1.0);
        self.painter.galley(at, galley, Color32::WHITE);
        true
    }

    fn square(&self, pos: Pos2, size: f32, color: Color32) {
        let rect = Rect::from_center_size(pos, EVec2::splat(size));
        self.painter.rect_filled(rect, 0.0, color);
        self.painter.rect_stroke(
            rect,
            0.0,
            Stroke::new(1.0, Color32::BLACK),
            StrokeKind::Outside,
        );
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
    // уровни приближения те же, что у рисунка карты
    let zoom = Zoom::from_cell_size(cell_px);
    let close = zoom == Zoom::Close;
    let mut board = Board {
        painter: ctx.layer_painter(egui::LayerId::background()),
        screen,
        taken: Vec::new(),
        chip_size: if close { 14.0 } else { 11.0 },
    };

    if zoom == Zoom::Far {
        for part in &cache.parts {
            country_name(&mut board, world, part, to_screen(part.x, part.y), cell_px);
        }
        return;
    }

    for b in &world.battles {
        let pos = province_pos(b.target);
        if board.outside(pos) {
            continue;
        }
        let red = Color32::from_rgb(200, 36, 28);
        if close {
            let progress = (b.progress + b.rate * game.day_fraction()).clamp(0.0, 1.0);
            let text = format!("бой {:.0}%", progress * 100.0);
            board.chip(pos - EVec2::new(0.0, 20.0), text, red, Color32::BLACK);
        } else {
            let pos = pos - EVec2::new(0.0, 13.0);
            if board.take(Rect::from_center_size(pos, EVec2::splat(9.0))) {
                board.square(pos, 7.0, red);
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
            let pos = province_pos(p);
            if count < min || board.outside(pos) {
                continue;
            }
            let text = if count < 0.95 {
                format!("{count:.1}")
            } else {
                format!("{count:.0}")
            };
            let frame = color32(world.countries[world.provinces[p].controller].color);
            board.chip(pos, text, Color32::from_rgb(20, 20, 24), frame);
        }
    };

    numbers(&mut board, Zone::Front);
    if close {
        for &(p, big) in &cache.cities {
            city_name(&mut board, world, p, province_pos(p), big);
        }
        numbers(&mut board, Zone::Border);
        numbers(&mut board, Zone::Rear);
        area_names(&mut board, world, &cache.areas, cell_px, close, to_screen);
    } else {
        // столицы раньше областей, остальные города после
        let cities = cache.cities.iter().filter(|c| c.1);
        let (capitals, others): (Vec<ProvinceId>, Vec<ProvinceId>) = cities
            .map(|c| c.0)
            .partition(|&p| world.countries[world.owner_of(p)].capital == p);
        for p in capitals {
            city_name(&mut board, world, p, province_pos(p), true);
        }
        area_names(&mut board, world, &cache.areas, cell_px, close, to_screen);
        for p in others {
            city_name(&mut board, world, p, province_pos(p), true);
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
    let size = size.clamp(10.0, 34.0);
    let text = world.countries[part.country].name.to_uppercase();
    let spot = Spot {
        cell: (part.x, part.y),
        cell_px,
    };
    let foreign = |p: ProvinceId| (world.provinces[p].controller != part.country) as u32;
    // если имя залезает на соседей, сдвигаем его или пишем мельче
    let mut places: Vec<(u32, f32, EVec2)> = Vec::new();
    for size in [size, size * 0.85, size * 0.7] {
        let size = size.max(10.0);
        let rect = board.measure(&text, size);
        for (x, y) in [(0, 0), (1, 0), (-1, 0), (2, 0), (-2, 0), (0, 1), (0, -1)] {
            let shift = EVec2::new(x as f32, y as f32) * size;
            places.push((spot.spill(world, rect, shift, foreign), size, shift));
        }
    }
    places.sort_by_key(|place| place.0);
    for (_, size, shift) in places {
        if board.text(pos, &text, size, Color32::from_white_alpha(230), &[shift]) {
            return;
        }
    }
}

fn city_name(board: &mut Board, world: &World, p: ProvinceId, pos: Pos2, big: bool) {
    let Some(city) = &world.map.provinces[p].city else {
        return;
    };
    if board.outside(pos) {
        return;
    }
    // имя под городом: на самом городе стоит число дивизий
    let below = EVec2::new(0.0, 17.0);
    let size = if big { 13.0 } else { 12.0 };
    if board.text(pos, city, size, CITY, &[below, -below])
        && board.take(Rect::from_center_size(pos, EVec2::splat(7.0)))
    {
        board.square(pos, 4.0, CITY);
    }
}

fn area_names(
    board: &mut Board,
    world: &World,
    order: &[AreaId],
    cell_px: f32,
    close: bool,
    to_screen: impl Fn(f32, f32) -> Pos2,
) {
    for &a in order {
        let def = &world.map.areas[a];
        let cell = (def.label.0 as f32, def.label.1 as f32);
        let pos = to_screen(cell.0, cell.1);
        // область одного имени с городом: хватит подписи города
        let same_city = world.map.provinces[def.seat].city.as_ref() == Some(&def.name);
        let big_city = def.capital || def.industry >= BIG_CITY_INDUSTRY;
        if board.outside(pos) || (same_city && (big_city || close)) {
            continue;
        }
        let width = (def.cells as f32).sqrt() * cell_px; // примерная ширина области
        let size = (width * 0.13).clamp(11.0, 22.0);
        let spot = Spot { cell, cell_px };
        // чужая страна под буквами хуже, чем соседняя область
        let foreign = |p: ProvinceId| {
            let other = world.map.provinces[p].area;
            if other == a {
                0
            } else if world.map.areas[other].country == def.country {
                1
            } else {
                2
            }
        };
        let mut places: Vec<(u32, &str, EVec2)> = Vec::new();
        let in_two = two_lines(&def.name);
        for text in std::iter::once(def.name.as_str()).chain(in_two.as_deref()) {
            let rect = board.measure(text, size);
            let step = EVec2::new(0.0, size + 4.0);
            for shift in [EVec2::ZERO, step, -step, step * 2.0, step * -2.0] {
                let spill = spot.spill(world, rect, shift, foreign);
                if spill <= MAX_SPILL {
                    places.push((spill, text, shift));
                }
            }
        }
        places.sort_by_key(|place| place.0);
        for (_, text, shift) in places {
            if board.text(pos, text, size, Color32::from_white_alpha(235), &[shift]) {
                break;
            }
        }
    }
}

/// Длинное имя в две строки: делим по пробелу или дефису ближе к середине.
fn two_lines(name: &str) -> Option<String> {
    if name.chars().count() < 12 {
        return None;
    }
    let middle = name.len() / 2;
    let (at, sign) = name
        .char_indices()
        .filter(|&(_, sign)| sign == ' ' || sign == '-')
        .min_by_key(|&(i, _)| i.abs_diff(middle))?;
    let end = if sign == '-' { at + 1 } else { at };
    Some(format!("{}\n{}", &name[..end], &name[at + 1..]))
}
