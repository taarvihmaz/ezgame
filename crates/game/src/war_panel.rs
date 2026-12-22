//! Окно «Война» внизу справа: враги, доля сил в наступлении, приказы.

use bevy_egui::egui;
use egui::{Align, Align2, Button, Layout, Link, RichText, ScrollArea, Sense, Slider, Ui, Vec2};
use sim::{Climate, CountryId, ProvinceId, World};

use crate::Game;
use crate::dock::Dock;
use crate::kit::{self, EDGE, GOLD, GREEN, NO_OFFENSIVE, RED, SMALL, country_chip};

/// Сколько областей и провинций страны `owner` держит страна `holder`.
fn taken(world: &World, owner: CountryId, holder: CountryId) -> (usize, usize) {
    let areas = world
        .areas
        .iter()
        .filter(|a| a.owner == owner && a.controller == holder)
        .count();
    let provinces = (0..world.provinces.len())
        .filter(|&p| world.provinces[p].controller == holder && world.owner_of(p) == owner)
        .count();
    (areas, provinces)
}

/// Одна ячейка таблицы врагов: число по правому краю колонки шириной `width`.
fn cell(ui: &mut Ui, width: f32, text: RichText, tip: &str) {
    let size = Vec2::new(width, ui.spacing().interact_size.y);
    ui.allocate_ui_with_layout(size, Layout::right_to_left(Align::Center), |ui| {
        ui.set_min_width(width);
        ui.label(text).on_hover_text(tip);
    });
}

/// Подписи над колонками таблицы врагов.
fn enemy_header(ui: &mut Ui) {
    ui.allocate_ui_with_layout(
        Vec2::new(TABLE, 14.0),
        Layout::right_to_left(Align::Center),
        |ui| {
            let name = |text: &str| RichText::new(text).weak().size(SMALL);
            let [army, won, lost] = COLUMNS;
            cell(
                ui,
                lost,
                name("потеряли"),
                "Сколько наших провинций занял враг",
            );
            cell(ui, won, name("заняли"), "Сколько провинций врага заняли мы");
            cell(ui, army, name("дивизии"), "Сколько дивизий у врага");
        },
    );
}

/// Враг одной строкой: имя, армия и кто чью землю занял. Возвращает true, если открыть его страницу.
fn enemy_row(ui: &mut Ui, world: &World, me: CountryId, e: CountryId) -> bool {
    let enemy = &world.countries[e];
    let mut open = false;
    ui.allocate_ui_with_layout(
        Vec2::new(TABLE, ui.spacing().interact_size.y),
        Layout::right_to_left(Align::Center),
        |ui| {
            let number = |n: usize, color| {
                let text = RichText::new(n.to_string());
                if n > 0 {
                    text.color(color)
                } else {
                    text.weak()
                }
            };
            let [army, won, lost] = COLUMNS;
            let (areas, provinces) = taken(world, me, e);
            let tip = format!("Враг занял у нас провинций: {provinces}, областей целиком: {areas}");
            cell(ui, lost, number(provinces, RED), &tip);
            let (areas, provinces) = taken(world, e, me);
            let tip = format!("Мы заняли провинций: {provinces}, областей целиком: {areas}");
            cell(ui, won, number(provinces, GREEN), &tip);
            let divisions = RichText::new(format!("{:.0}", enemy.army()));
            cell(ui, army, divisions, "Сколько дивизий у врага");
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                country_chip(ui, world, e);
                let name = Link::new(RichText::new(&enemy.name).strong());
                let tip = format!("{}. Открыть страну", enemy.name);
                open = ui.add(name).on_hover_text(tip).clicked();
            });
        },
    );
    open
}

/// Самая плохая погода во вражеских провинциях, до которых мы можем дотянуться.
fn front_weather(world: &World, me: CountryId, enemies: &[CountryId]) -> Option<Climate> {
    (0..world.provinces.len())
        .filter(|&p| enemies.contains(&world.provinces[p].controller))
        .filter(|&p| {
            let mut around = world.map.neighbors(p);
            around.any(|(n, _)| world.provinces[n].controller == me)
        })
        .map(|p| Climate::at(&world.map, p, world.date))
        .filter(|climate| climate.name.is_some())
        .min_by(|a, b| a.speed.total_cmp(&b.speed))
}

/// Имя окна для egui: по нему панель области узнаёт, где окно начинается.
pub const WINDOW: &str = "war";

/// Ширина содержимого окна.
const WIDTH: f32 = 280.0;
/// Ширина таблицы врагов: справа остаётся место под полосу прокрутки.
const TABLE: f32 = WIDTH - 10.0;
/// Колонки таблицы: дивизии врага, заняли мы, потеряли мы.
const COLUMNS: [f32; 3] = [46.0, 42.0, 52.0];
/// Сколько строк врагов и приказов видно без прокрутки.
const ENEMY_ROWS: f32 = 6.0;
const ORDER_ROWS: f32 = 5.0;

/// Что игрок нажал в окне. Выполняем после отрисовки, когда мир снова можно менять.
enum Action {
    OpenCountry(CountryId),
    Offensive(f32),
    CancelOrder(ProvinceId),
    Select(ProvinceId),
}

/// Внизу справа: панель области растёт только до верха этого окна.
pub fn draw(ctx: &egui::Context, game: &mut Game) {
    let Some(me) = game.world.player else { return };
    let enemies = game.world.enemies(me);
    if enemies.is_empty() || !game.world.countries[me].alive {
        return;
    }
    let memory = egui::Id::new("war folded");
    let folded = ctx.data(|d| d.get_temp(memory).unwrap_or(false));
    let mut action = None;
    kit::window(WINDOW)
        .anchor(Align2::RIGHT_BOTTOM, [-EDGE, -EDGE])
        .show(ctx, |ui| {
            ui.set_width(WIDTH);
            if header(ui, &game.world, me, &enemies, folded) {
                ctx.data_mut(|d| d.insert_temp(memory, !folded));
            }
            if folded {
                return;
            }
            ui.separator();
            enemy_header(ui);
            let line = ui.spacing().interact_size.y + ui.spacing().item_spacing.y;
            ScrollArea::vertical()
                .id_salt("enemies")
                .max_height(ENEMY_ROWS * line)
                .show(ui, |ui| {
                    for &e in &enemies {
                        if enemy_row(ui, &game.world, me, e) {
                            action = Some(Action::OpenCountry(e));
                        }
                    }
                });
            ui.separator();
            offensive(ui, &game.world, me, &mut action);
            if let Some(climate) = front_weather(&game.world, me, &enemies) {
                weather(ui, &climate);
            }
            orders(ui, game, me, line, &mut action);
        });
    match action {
        Some(Action::OpenCountry(c)) => game.dock = Some(Dock::Country(c)),
        Some(Action::Offensive(share)) => game.world.set_offensive(me, share),
        Some(Action::CancelOrder(p)) => {
            if let Err(e) = game.world.toggle_attack_order(me, p) {
                game.toast(e);
            }
            game.dirty = true;
        }
        Some(Action::Select(p)) => {
            game.selected = Some(p);
            game.dirty = true;
        }
        None => {}
    }
}

/// Шапка с числом боёв. Щелчок по ней сворачивает и разворачивает окно, тогда вернётся true.
fn header(ui: &mut Ui, world: &World, me: CountryId, enemies: &[CountryId], folded: bool) -> bool {
    let battles = &world.battles;
    let mine = battles.iter().filter(|b| b.attacker == me).count();
    let theirs = battles
        .iter()
        .filter(|b| world.provinces[b.target].controller == me)
        .count();
    let row = ui.horizontal(|ui| {
        ui.label(RichText::new("Война").color(GOLD).strong());
        if folded {
            // в свёрнутом виде враги видны хотя бы квадратиками
            for &e in enemies.iter().take(4) {
                country_chip(ui, world, e);
            }
            if enemies.len() > 4 {
                ui.label(RichText::new(format!("+{}", enemies.len() - 4)).weak());
            }
        }
        ui.label(RichText::new("удары:").weak());
        ui.label(RichText::new(format!("наши {mine}")).color(GREEN));
        ui.label(RichText::new(format!("врага {theirs}")).color(RED));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(if folded { "⏶" } else { "⏷" });
            if !folded {
                ui.label(RichText::new("свернуть").weak().size(SMALL));
            }
        });
    });
    let names: Vec<&str> = enemies
        .iter()
        .map(|&e| world.countries[e].name.as_str())
        .collect();
    let what = if folded {
        "развернуть"
    } else {
        "свернуть"
    };
    row.response
        .interact(Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(format!(
            "Щёлкните, чтобы {what} окно.\nВраги: {}.\n\
             Сейчас мы наступаем на провинций: {mine}, враг на наши: {theirs}.",
            names.join(", ")
        ))
        .clicked()
}

/// Доля сил в наступлении: число, ползунок на всю ширину и подписи его концов.
fn offensive(ui: &mut Ui, world: &World, me: CountryId, action: &mut Option<Action>) {
    let mut share = world.countries[me].offensive * 100.0;
    ui.horizontal(|ui| {
        ui.label("Доля сил в наступлении");
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(RichText::new(format!("{share:.0}%")).color(GOLD).strong());
        });
    })
    .response
    .on_hover_text("Эта часть дивизий атакует врага, остальные держат границу.");
    ui.scope(|ui| {
        ui.spacing_mut().slider_width = WIDTH;
        let slider = Slider::new(&mut share, 0.0..=100.0)
            .show_value(false)
            .trailing_fill(true)
            .handle_shape(egui::style::HandleShape::Rect { aspect_ratio: 0.5 });
        if ui.add(slider).changed() {
            *action = Some(Action::Offensive(share / 100.0));
        }
    });
    ui.horizontal(|ui| {
        ui.label(RichText::new("держим границу").weak().size(SMALL));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(RichText::new("всё в наступление").weak().size(SMALL));
        });
    });
}

/// Погода на фронте коротко, подробности в подсказке.
fn weather(ui: &mut Ui, climate: &Climate) {
    let name = climate.name.unwrap_or_default();
    let slower = (1.0 - climate.speed) * 100.0;
    let short = name.split(',').next().unwrap_or(name);
    let mut full = format!("Погода на фронте: {name}. Наступление медленнее на {slower:.0}%");
    if climate.losses > 1.0 {
        let more = (climate.losses - 1.0) * 100.0;
        full += &format!(", потери больше на {more:.0}%");
    }
    let text = format!("Погода: {short}, медленнее на {slower:.0}%");
    ui.label(RichText::new(text).color(RED))
        .on_hover_text(full + ".");
}

/// Приказы атаковать: место, готовность и отмена. Без приказов одна бледная строка.
fn orders(ui: &mut Ui, game: &Game, me: CountryId, line: f32, action: &mut Option<Action>) {
    let world = &game.world;
    let country = &world.countries[me];
    if country.attack_orders.is_empty() {
        let text = "Приказов нет, цели войска выбирают сами";
        ui.label(RichText::new(text).weak().size(SMALL))
            .on_hover_text(
                "Чтобы приказать, щёлкните по вражеской провинции рядом с фронтом \
                 и нажмите «Атаковать в первую очередь».",
            );
        return;
    }
    kit::section(ui, "Приказы атаковать");
    if country.offensive < 0.01 {
        ui.label(RichText::new("Не работают: доля сил 0%").color(RED))
            .on_hover_text(NO_OFFENSIVE);
    }
    ScrollArea::vertical()
        .id_salt("orders")
        .max_height(ORDER_ROWS * line)
        .show(ui, |ui| {
            for &p in &country.attack_orders {
                let size = Vec2::new(TABLE, ui.spacing().interact_size.y);
                let layout = Layout::right_to_left(Align::Center);
                ui.allocate_ui_with_layout(size, layout, |ui| {
                    let cross = Button::new(RichText::new("✖").size(SMALL)).frame(false);
                    if ui.add(cross).on_hover_text("Отменить приказ").clicked() {
                        *action = Some(Action::CancelOrder(p));
                    }
                    let mut battles = world.battles.iter();
                    match battles.find(|b| b.attacker == me && b.target == p) {
                        Some(b) => {
                            let done = b.progress + b.rate * game.day_fraction();
                            ui.label(format!("{:.0}%", done.min(1.0) * 100.0))
                                .on_hover_text("Насколько провинция уже занята");
                        }
                        None => {
                            ui.label(RichText::new("ждёт").weak())
                                .on_hover_text("Удар ещё не начался");
                        }
                    }
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        let tip = format!(
                            "{}, {}. Показать на карте",
                            world.map.area_of(p).name,
                            world.map.province_title(p)
                        );
                        let place = Link::new(kit::short_name(world, p));
                        if ui.add(place).on_hover_text(tip).clicked() {
                            *action = Some(Action::Select(p));
                        }
                    });
                });
            }
        });
}
