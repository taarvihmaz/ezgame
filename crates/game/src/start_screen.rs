//! Выбор страны в начале игры.

use bevy_egui::egui;
use egui::{Align2, Color32, FontId, Pos2, Rect, RichText, Sense, Stroke, Ui, Vec2};
use sim::{CountryId, World};

use crate::kit::{self, CIVILIAN, EDGE, GOLD, GREEN, MILITARY, RED, color32};
use crate::{Game, Screen};

const WIDTH: f32 = 684.0;
const ROW: f32 = 22.0;
/// Сколько самых промышленных стран показываем первыми, отдельной группой.
const MAJORS: usize = 5;

/// Столбцы: название, правый край чисел, подсказка.
const COLUMNS: [(&str, f32, &str); 5] = [
    (
        "Гражд. заводы",
        350.0,
        "Гражданские заводы: строят новые заводы, дороги и укрепления",
    ),
    ("Военные", 410.0, "Военные заводы: выпускают новые дивизии"),
    ("Дивизии", 468.0, "Армия на начало игры"),
    ("Области", 526.0, "Сколько областей у страны"),
    (
        "Сильнейший сосед",
        WIDTH - 12.0,
        "Сосед с самой большой армией и число его дивизий.\n\
         Красный: у него армия больше вашей, зелёный: не больше.",
    ),
];

pub fn draw(ctx: &egui::Context, game: &mut Game) {
    let world = &game.world;
    let mut order: Vec<CountryId> = (0..world.countries.len()).collect();
    order.sort_by(|&a, &b| factories(world, b).total_cmp(&factories(world, a)));
    let neighbors = strongest_neighbors(world);
    let mut chosen = None;
    kit::window("start")
        .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
        .default_height(f32::INFINITY) // сколько нужно, предел задаёт прокрутка ниже
        .show(ctx, |ui| {
            ui.set_width(WIDTH);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("За кого играть?")
                        .size(18.0)
                        .strong()
                        .color(GOLD),
                );
                ui.label(RichText::new("1 января 1936 года").weak());
            });
            ui.label("Щёлкните страну, и игра начнётся на паузе. Остальными управляет компьютер.")
                .on_hover_text("Победы нет: игра идёт, сколько захотите.");
            ui.add_space(4.0);
            table_header(ui);
            let room = (ctx.content_rect().height() - 2.0 * EDGE - 110.0).clamp(150.0, 500.0);
            egui::ScrollArea::vertical()
                .max_height(room)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    for (i, &c) in order.iter().enumerate() {
                        if i == 0 {
                            kit::section(ui, "Крупные державы");
                        } else if i == MAJORS {
                            kit::section(ui, "Остальные страны");
                        }
                        if country_row(ui, world, c, neighbors[c], i % 2 == 1) {
                            chosen = Some(c);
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
        let name = &game.world.countries[c].name;
        let text = format!(
            "Вы играете за страну {name}. Щёлкните свою область, чтобы строить. Пробел запускает время."
        );
        game.toast = Some((text, 8.0));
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

fn table_header(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(WIDTH, 16.0), Sense::hover());
    let font = FontId::proportional(12.0);
    let weak = ui.visuals().weak_text_color();
    let y = rect.center().y;
    let name = Pos2::new(rect.left() + 24.0, y);
    ui.painter()
        .text(name, Align2::LEFT_CENTER, "Страна", font.clone(), weak);
    let leader = Pos2::new(rect.left() + 142.0, y);
    ui.painter()
        .text(leader, Align2::LEFT_CENTER, "Правитель", font.clone(), weak);
    for (title, right, hint) in COLUMNS {
        let pos = Pos2::new(rect.left() + right, y);
        let place = ui
            .painter()
            .text(pos, Align2::RIGHT_CENTER, title, font.clone(), weak);
        ui.interact(place, ui.id().with(title), Sense::hover())
            .on_hover_text(hint);
    }
}

/// Строка страны щёлкается целиком. Возвращает true, если её выбрали.
fn country_row(
    ui: &mut Ui,
    world: &World,
    c: CountryId,
    neighbor: Option<CountryId>,
    striped: bool,
) -> bool {
    let country = &world.countries[c];
    let (rect, response) = ui.allocate_exact_size(Vec2::new(WIDTH - 8.0, ROW), Sense::click());
    let painter = ui.painter();
    if response.hovered() {
        painter.rect_filled(rect, 0.0, Color32::from_rgb(92, 72, 38));
    } else if striped {
        painter.rect_filled(rect, 0.0, Color32::from_rgb(32, 34, 43));
    }
    let y = rect.center().y;
    let chip = Rect::from_center_size(Pos2::new(rect.left() + 11.0, y), Vec2::splat(12.0));
    painter.rect_filled(chip, 0.0, color32(country.color));
    painter.rect_stroke(
        chip,
        0.0,
        Stroke::new(1.0, Color32::BLACK),
        egui::StrokeKind::Inside,
    );
    let font = FontId::proportional(14.0);
    let text = Color32::from_gray(225);
    painter.text(
        Pos2::new(rect.left() + 24.0, y),
        Align2::LEFT_CENTER,
        &country.name,
        font.clone(),
        text,
    );
    painter.text(
        Pos2::new(rect.left() + 142.0, y),
        Align2::LEFT_CENTER,
        &country.leader,
        FontId::proportional(12.0),
        ui.visuals().weak_text_color(),
    );
    let army = country.army();
    let (neighbor_text, neighbor_color) = match neighbor {
        Some(n) => {
            let other = &world.countries[n];
            let color = if other.army() > army { RED } else { GREEN };
            (format!("{} {:.0}", other.name, other.army()), color)
        }
        None => ("нет".to_string(), GREEN),
    };
    let values = [
        (format!("{:.0}", world.civilian_factories(c)), CIVILIAN),
        (format!("{:.0}", world.military_factories(c)), MILITARY),
        (format!("{army:.0}"), text),
        (world.area_count(c).to_string(), text),
        (neighbor_text, neighbor_color),
    ];
    for ((value, color), (_, right, _)) in values.into_iter().zip(COLUMNS) {
        let pos = Pos2::new(rect.left() + right, y);
        painter.text(pos, Align2::RIGHT_CENTER, value, font.clone(), color);
    }
    // подсказка сбоку от таблицы, иначе она закрывает соседние строки
    let mut tip = egui::Tooltip::for_enabled(&response);
    tip.popup = tip.popup.align(egui::RectAlign::RIGHT_START).gap(16.0);
    tip.show(|ui| {
        ui.label(RichText::new(format!("Играть: {}", country.name)).color(GOLD));
        ui.label(format!("Население: {:.1} млн", world.population(c)));
        ui.label(format!("Запас живой силы: {:.0} тыс.", country.manpower));
    });
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
}
