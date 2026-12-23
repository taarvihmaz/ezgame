//! Выбор страны в начале игры.

use bevy_egui::egui;
use egui::{Align2, Color32, FontId, Pos2, Rect, Response, RichText, Sense, Ui, UiBuilder, Vec2};
use sim::{CountryId, World};

use crate::icons::{self, Icon};
use crate::kit::{
    self, BIG, BORDER, CARD, EDGE, GOLD, GREEN, HOVER, INK, PADDING, RED, SMALL, TEXT, WEAK,
};
use crate::{Game, Screen};

/// Сколько карточек в ряду. Столько же крупных держав.
const IN_ROW: usize = 5;
const GAP: f32 = 8.0;
const MAJOR: Vec2 = Vec2::new(164.0, 126.0);
const MINOR: Vec2 = Vec2::new(164.0, 38.0);
const WIDTH: f32 = MAJOR.x * IN_ROW as f32 + GAP * (IN_ROW as f32 - 1.0);
/// Место под полосу прокрутки на низком экране.
const SCROLL: f32 = 14.0;

pub fn draw(ctx: &egui::Context, game: &mut Game) {
    let world = &game.world;
    let mut order: Vec<CountryId> = (0..world.countries.len()).collect();
    order.sort_by(|&a, &b| factories(world, b).total_cmp(&factories(world, a)));
    let (majors, minors) = order.split_at(IN_ROW.min(order.len()));
    let neighbors = strongest_neighbors(world);
    let mut chosen = None;
    kit::panel(ctx, "start", Align2::CENTER_CENTER, Vec2::ZERO, |ui| {
        ui.set_width(WIDTH + 2.0 * SCROLL);
        ui.vertical_centered(|ui| {
            ui.label(
                RichText::new("Пиксельная стратегия 1936")
                    .size(BIG)
                    .color(GOLD),
            );
            ui.label("Выберите страну").on_hover_text(
                "Остальными управляет компьютер. Победы нет: играйте сколько хотите.",
            );
        });
        ui.add_space(4.0);
        let room = ctx.content_rect().height() - 2.0 * (EDGE + PADDING) - 60.0;
        egui::ScrollArea::vertical()
            .max_height(room)
            .min_scrolled_height(room)
            .show(ui, |ui| {
                ui.set_width(WIDTH + SCROLL);
                ui.spacing_mut().item_spacing = Vec2::splat(GAP);
                for (title, list, size) in [
                    ("Крупные державы", majors, MAJOR),
                    ("Другие страны", minors, MINOR),
                ] {
                    ui.horizontal(|ui| {
                        ui.add_space(SCROLL);
                        ui.label(RichText::new(title).size(TEXT).color(WEAK));
                    });
                    for row in list.chunks(IN_ROW) {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 0.0;
                            ui.add_space(SCROLL);
                            for &c in row {
                                if card(ui, world, c, neighbors[c], size) {
                                    chosen = Some(c);
                                }
                                ui.add_space(GAP);
                            }
                        });
                    }
                }
            });
    });
    if let Some(c) = chosen {
        game.world.player = Some(c);
        game.screen = Screen::Playing;
        game.paused = true;
        game.dock = None;
        game.dirty = true;
        let text = "Щёлкните свою область, чтобы строить. Пробел запускает время.";
        game.toast = Some((text.to_string(), 8.0));
    }
}

fn factories(world: &World, c: CountryId) -> f32 {
    world.civilian_factories(c) + world.military_factories(c)
}

/// Для каждой страны сосед с самой большой армией (по суше или через пролив).
fn strongest_neighbors(world: &World) -> Vec<Option<CountryId>> {
    let mut out: Vec<Option<CountryId>> = vec![None; world.countries.len()];
    let army = |c: CountryId| world.countries[c].army();
    for (p, province) in world.provinces.iter().enumerate() {
        let me = province.controller;
        for (n, _) in world.map.neighbors(p) {
            let other = world.provinces[n].controller;
            if other != me && out[me].is_none_or(|best| army(other) > army(best)) {
                out[me] = Some(other);
            }
        }
    }
    out
}

/// Карточка страны щёлкается целиком. Возвращает true, если её выбрали.
fn card(ui: &mut Ui, world: &World, c: CountryId, neighbor: Option<CountryId>, size: Vec2) -> bool {
    let country = &world.countries[c];
    let (rect, whole) = ui.allocate_exact_size(size, Sense::click());
    let hovered = whole.contains_pointer();
    let fill = if hovered { HOVER } else { CARD };
    ui.painter().add(kit::pixel_rect(rect, fill, BORDER));
    let response = if size == MAJOR {
        let place = Vec2::new((size.x - 72.0) / 2.0, 10.0);
        let flag = flag(ui, world, c, rect.min + place, Vec2::new(72.0, 46.0));
        let x = rect.center().x;
        let at = Pos2::new(x, rect.top() + 71.0);
        text(ui, at, Align2::CENTER_CENTER, &country.name, BIG);
        numbers(ui, world, c, Pos2::new(x, rect.top() + 101.0));
        whole | flag
    } else {
        let flag = flag(
            ui,
            world,
            c,
            rect.min + Vec2::new(7.0, 7.0),
            Vec2::new(36.0, 24.0),
        );
        let at = Pos2::new(rect.left() + 51.0, rect.center().y);
        text(ui, at, Align2::LEFT_CENTER, &country.name, TEXT);
        whole | flag
    };
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_ui(|ui| tip(ui, world, c, neighbor))
        .clicked()
}

/// Флаг сам ловит щелчки, поэтому его ответ складываем с ответом карточки.
fn flag(ui: &mut Ui, world: &World, c: CountryId, at: Pos2, size: Vec2) -> Response {
    let place = UiBuilder::new().max_rect(Rect::from_min_size(at.round(), size));
    ui.new_child(place)
        .scope(|ui| icons::flag(ui, world, c, size))
        .inner
}

fn text(ui: &Ui, at: Pos2, align: Align2, text: impl ToString, size: f32) -> Rect {
    ui.painter()
        .text(at, align, text, FontId::proportional(size), INK)
}

/// Гражданские заводы, военные заводы, дивизии: ряд по центру карточки.
fn numbers(ui: &Ui, world: &World, c: CountryId, center: Pos2) {
    const GAP: f32 = 4.0;
    const BETWEEN: f32 = 10.0;
    let parts = [
        (Icon::Civilian, world.civilian_factories(c)),
        (Icon::Military, world.military_factories(c)),
        (Icon::Division, world.countries[c].army()),
    ]
    .map(|(icon, value)| {
        let font = FontId::proportional(TEXT);
        let value = format!("{value:.0}");
        (icon, ui.painter().layout_no_wrap(value, font, INK))
    });
    let width: f32 = parts
        .iter()
        .map(|(_, value)| icons::ICON + GAP + value.size().x)
        .sum::<f32>()
        + 2.0 * BETWEEN;
    let mut x = (center.x - width / 2.0).round();
    for (icon, value) in parts {
        let top = |h: f32| (center.y - h / 2.0).round();
        icons::paint(ui.painter(), Pos2::new(x, top(icons::ICON)), icon, true);
        x += icons::ICON + GAP;
        let size = value.size();
        ui.painter().galley(Pos2::new(x, top(size.y)), value, INK);
        x += size.x.round() + BETWEEN;
    }
}

fn tip(ui: &mut Ui, world: &World, c: CountryId, neighbor: Option<CountryId>) {
    let country = &world.countries[c];
    let army = country.army();
    ui.set_width(230.0);
    ui.label(RichText::new(&country.name).color(GOLD));
    let line = |ui: &mut Ui, name: &str, value: String, color: Color32| {
        kit::row(ui, name, RichText::new(value).color(color));
    };
    let whole = |v: f32| format!("{v:.0}");
    line(ui, "Правитель", country.leader.clone(), INK);
    let population = format!("{:.1} млн", world.population(c)).replace('.', ",");
    line(ui, "Население", population, INK);
    line(ui, "Области", world.area_count(c).to_string(), INK);
    line(
        ui,
        "Гражданские заводы",
        whole(world.civilian_factories(c)),
        INK,
    );
    line(
        ui,
        "Военные заводы",
        whole(world.military_factories(c)),
        INK,
    );
    line(ui, "Дивизии", whole(army), INK);
    line(
        ui,
        "Живая сила",
        format!("{:.0} тыс.", country.manpower),
        INK,
    );
    let (name, color) = match neighbor {
        Some(n) => {
            let other = &world.countries[n];
            let color = if other.army() > army { RED } else { GREEN };
            (format!("{}, {:.0} див.", other.name, other.army()), color)
        }
        None => ("нет".to_string(), GREEN),
    };
    ui.label(RichText::new("Сильнейший сосед").weak());
    ui.label(RichText::new(name).color(color));
    if color == RED {
        ui.label(
            RichText::new("Его армия больше вашей")
                .size(SMALL)
                .color(RED),
        );
    }
}
