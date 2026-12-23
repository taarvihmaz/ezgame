//! Окно «Война» справа вверху: враги, доля сил в наступлении, приказы.

use bevy_egui::egui;
use egui::{
    Align, Align2, Color32, CursorIcon, Label, Layout, Link, Rect, RichText, ScrollArea, Sense,
    Stroke, StrokeKind, Ui, Vec2,
};
use sim::{Climate, CountryId, ProvinceId, World};

use crate::Game;
use crate::dock::Dock;
use crate::icons::{self, Icon};
use crate::kit::{
    self, BIG, CARD, EDGE, EMPTY, GOLD, GREEN, INK, MILITARY, NO_OFFENSIVE, PADDING, PIXEL,
    PixelButton, RED, SMALL, TOP, WEAK,
};
use crate::map_modes::WIDTH;

/// Имя окна для egui: по нему другие окна узнают, где оно стоит.
pub const WINDOW: &str = "war";

/// Ширина строк в списке: справа остаётся место под полосу прокрутки.
const TABLE: f32 = WIDTH - 10.0;
/// Высота строки списка.
const ROW: f32 = 24.0;
/// Колонки таблицы: дивизии врага, взяли мы, потеряли мы.
const COLUMNS: [f32; 3] = [28.0, 36.0, 40.0];
const FLAG: Vec2 = Vec2::new(30.0, 20.0);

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

/// Что игрок нажал в окне. Выполняем после отрисовки, когда мир снова можно менять.
enum Action {
    OpenCountry(CountryId),
    Offensive(f32),
    CancelOrder(ProvinceId),
    Select(ProvinceId),
}

pub fn draw(ctx: &egui::Context, game: &mut Game) {
    let Some(me) = game.world.player else { return };
    let enemies = game.world.enemies(me);
    if enemies.is_empty() || !game.world.countries[me].alive {
        return;
    }
    let memory = egui::Id::new("war folded");
    let folded = ctx.data(|d| d.get_temp(memory).unwrap_or(false));
    // окно растёт только до новостей, дальше список прокручивается
    let bottom = ctx
        .memory(|m| m.area_rect(crate::news::WINDOW))
        .map_or(ctx.content_rect().bottom() - 140.0, |r| r.top())
        - EDGE
        - PADDING;
    let mut action = None;
    let corner = Vec2::new(-EDGE, TOP);
    kit::panel(ctx, WINDOW, Align2::RIGHT_TOP, corner, |ui| {
        ui.set_width(WIDTH);
        if header(ui, &game.world, &enemies, folded) {
            ctx.data_mut(|d| d.insert_temp(memory, !folded));
        }
        if folded {
            return;
        }
        ui.add_space(2.0);
        battles(ui, &game.world, me, &enemies);
        offensive(ui, &game.world, me, &mut action);
        ui.add_space(4.0);
        let height = (bottom - ui.cursor().top()).max(2.0 * ROW);
        ScrollArea::vertical()
            .max_height(height)
            .min_scrolled_height(height)
            .show(ui, |ui| {
                ui.set_width(TABLE);
                enemy_header(ui);
                for &e in &enemies {
                    if enemy_row(ui, &game.world, me, e) {
                        action = Some(Action::OpenCountry(e));
                    }
                }
                orders(ui, game, me, &mut action);
            });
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

/// Шапка. Щелчок по ней сворачивает и разворачивает окно, тогда вернётся true.
fn header(ui: &mut Ui, world: &World, enemies: &[CountryId], folded: bool) -> bool {
    let names: Vec<&str> = enemies
        .iter()
        .map(|&e| world.countries[e].name.as_str())
        .collect();
    let what = if folded {
        "Развернуть"
    } else {
        "Свернуть"
    };
    let tip = format!("{what} окно.\nВраги: {}", names.join(", "));
    let mut clicked = false;
    ui.horizontal(|ui| {
        icons::show(ui, Icon::War);
        let title = Label::new(RichText::new("Война").size(BIG).color(GOLD));
        clicked = ui
            .add(title.sense(Sense::click()))
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text(&tip)
            .clicked();
        if folded {
            // в свёрнутом виде враги видны хотя бы флагами
            const FLAGS: usize = 3;
            for &e in enemies.iter().take(FLAGS) {
                icons::flag(ui, world, e, FLAG).on_hover_text(&world.countries[e].name);
            }
            if enemies.len() > FLAGS {
                ui.label(RichText::new(format!("+{}", enemies.len() - FLAGS)).weak());
            }
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let arrow = if folded { Icon::Down } else { Icon::Up };
            let arrow = PixelButton::new("").icon(arrow).min_size([22.0, 22.0]);
            clicked |= ui.add(arrow).on_hover_text(&tip).clicked();
        });
    });
    clicked
}

/// Одной строкой: сколько ударов идёт и какая погода на фронте.
fn battles(ui: &mut Ui, world: &World, me: CountryId, enemies: &[CountryId]) {
    let all = &world.battles;
    let mine = all.iter().filter(|b| b.attacker == me).count();
    let theirs = all
        .iter()
        .filter(|b| world.provinces[b.target].controller == me)
        .count();
    ui.horizontal(|ui| {
        ui.label(RichText::new("Удары").weak());
        ui.label(RichText::new(format!("наши {mine}")).color(GREEN))
            .on_hover_text("Сколько провинций мы сейчас атакуем");
        ui.label(RichText::new(format!("врага {theirs}")).color(RED))
            .on_hover_text("Сколько наших провинций сейчас атакует враг");
        if let Some(climate) = front_weather(world, me, enemies) {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                weather(ui, &climate);
            });
        }
    });
}

/// Погода на фронте значком и числом, подробности в подсказке.
fn weather(ui: &mut Ui, climate: &Climate) {
    let name = climate.name.unwrap_or_default();
    let slower = (1.0 - climate.speed) * 100.0;
    let mut tip = format!("Погода на фронте: {name}. Наступление медленнее на {slower:.0}%");
    if climate.losses > 1.0 {
        let more = (climate.losses - 1.0) * 100.0;
        tip += &format!(", потери больше на {more:.0}%");
    }
    ui.label(RichText::new(format!("-{slower:.0}%")).color(RED))
        .on_hover_text(&tip);
    icons::show(ui, Icon::Snow).on_hover_text(&tip);
}

/// Доля сил в наступлении: число и ползунок на всю ширину.
fn offensive(ui: &mut Ui, world: &World, me: CountryId, action: &mut Option<Action>) {
    let tip = "Эта часть дивизий атакует врага, остальные держат границу.\n\
               0%: только оборона, 100%: все силы в наступление";
    let share = world.countries[me].offensive;
    kit::row(
        ui,
        "Сил в наступлении",
        RichText::new(format!("{:.0}%", share * 100.0)).color(GOLD),
    )
    .on_hover_text(tip);
    if let Some(share) = pixel_slider(ui, share, tip) {
        *action = Some(Action::Offensive(share));
    }
}

/// Пиксельный ползунок от 0 до 1 с шагом 1%. Возвращает новое значение, если его сдвинули.
fn pixel_slider(ui: &mut Ui, value: f32, tip: &str) -> Option<f32> {
    const HANDLE: Vec2 = Vec2::new(12.0, 20.0);
    let size = Vec2::new(WIDTH, HANDLE.y);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click_and_drag());
    let response = response.on_hover_cursor(CursorIcon::PointingHand);
    let from = rect.left() + HANDLE.x / 2.0;
    let length = rect.width() - HANDLE.x;
    let mut shown = value;
    if let Some(mouse) = response.interact_pointer_pos() {
        shown = ((mouse.x - from) / length).clamp(0.0, 1.0);
        shown = (shown * 100.0).round() / 100.0;
    }
    let x = (from + shown * length).round();
    let track = Rect::from_center_size(rect.center(), Vec2::new(rect.width(), 10.0));
    let painter = ui.painter();
    painter.add(kit::pixel_rect(track, EMPTY, INK));
    let mut done = track.shrink(PIXEL);
    done.set_right(x);
    painter.rect_filled(done, 0.0, MILITARY);
    let handle = Rect::from_center_size(egui::pos2(x, rect.center().y), HANDLE);
    let held = response.hovered() || response.dragged();
    let fill = if held { kit::HOVER } else { CARD };
    painter.add(kit::pixel_rect(handle, fill, INK));
    if !response.dragged() {
        response.on_hover_text(tip);
    }
    (shown != value).then_some(shown)
}

/// Одна ячейка таблицы врагов: содержимое по правому краю колонки шириной `width`.
fn cell(ui: &mut Ui, width: f32, content: impl FnOnce(&mut Ui)) {
    let size = Vec2::new(width, ui.available_height());
    ui.allocate_ui_with_layout(size, Layout::right_to_left(Align::Center), |ui| {
        ui.set_min_width(width);
        content(ui);
    });
}

/// Строка списка: ячейки кладём справа налево.
fn line(ui: &mut Ui, height: f32, content: impl FnOnce(&mut Ui)) {
    let layout = Layout::right_to_left(Align::Center);
    ui.allocate_ui_with_layout(Vec2::new(TABLE, height), layout, |ui| {
        ui.set_min_size(Vec2::new(TABLE, height));
        content(ui);
    });
}

const TIP_ARMY: &str = "Сколько дивизий у врага";
const TIP_WON: &str = "Сколько провинций врага заняли мы";
const TIP_LOST: &str = "Сколько наших провинций занял враг";

/// Подписи над колонками таблицы врагов.
fn enemy_header(ui: &mut Ui) {
    line(ui, icons::ICON, |ui| {
        let name = |text: &str| RichText::new(text).weak().size(SMALL);
        let [army, won, lost] = COLUMNS;
        cell(ui, lost, |ui| {
            ui.label(name("отдали")).on_hover_text(TIP_LOST);
        });
        cell(ui, won, |ui| {
            ui.label(name("взяли")).on_hover_text(TIP_WON);
        });
        cell(ui, army, |ui| {
            icons::show(ui, Icon::Division).on_hover_text(TIP_ARMY);
        });
        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
            ui.label(RichText::new("Враги").color(GOLD));
        });
    });
}

/// Враг одной строкой: флаг, имя, армия и кто чью землю занял.
/// Возвращает true, если открыть его страницу.
fn enemy_row(ui: &mut Ui, world: &World, me: CountryId, e: CountryId) -> bool {
    let enemy = &world.countries[e];
    let mut open = false;
    let number = |ui: &mut Ui, n: usize, color: Color32, tip: String| {
        let color = if n > 0 { color } else { WEAK };
        ui.label(RichText::new(n.to_string()).color(color))
            .on_hover_text(tip);
    };
    line(ui, ROW, |ui| {
        let [army, won, lost] = COLUMNS;
        cell(ui, lost, |ui| {
            let (areas, provinces) = taken(world, me, e);
            let tip = format!("{TIP_LOST}: {provinces}, областей целиком: {areas}");
            number(ui, provinces, RED, tip);
        });
        cell(ui, won, |ui| {
            let (areas, provinces) = taken(world, e, me);
            let tip = format!("{TIP_WON}: {provinces}, областей целиком: {areas}");
            number(ui, provinces, GREEN, tip);
        });
        cell(ui, army, |ui| {
            ui.label(format!("{:.0}", enemy.army()))
                .on_hover_text(TIP_ARMY);
        });
        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
            let tip = format!("{}. Открыть страну", enemy.name);
            let hand = CursorIcon::PointingHand;
            let flag = icons::flag(ui, world, e, FLAG).on_hover_cursor(hand);
            let name = Label::new(&enemy.name).truncate().sense(Sense::click());
            let name = ui.add(name).on_hover_cursor(hand);
            if name.hovered() || flag.hovered() {
                ui.painter().rect_stroke(
                    flag.rect,
                    0.0,
                    Stroke::new(PIXEL, GOLD),
                    StrokeKind::Outside,
                );
            }
            open = flag.on_hover_text(&tip).clicked() | name.on_hover_text(&tip).clicked();
        });
    });
    open
}

/// Приказы атаковать: место, готовность и отмена. Без приказов одна бледная строка.
fn orders(ui: &mut Ui, game: &Game, me: CountryId, action: &mut Option<Action>) {
    let world = &game.world;
    let country = &world.countries[me];
    kit::section(ui, "Приказы");
    if country.attack_orders.is_empty() {
        ui.label(
            RichText::new("Нет, войска выбирают цели сами")
                .weak()
                .size(SMALL),
        )
        .on_hover_text(
            "Чтобы приказать, щёлкните по вражеской провинции рядом с фронтом \
                 и нажмите «Атаковать в первую очередь».",
        );
        return;
    }
    if country.offensive < 0.01 {
        ui.label(RichText::new("Не работают: в наступлении 0% сил").color(RED))
            .on_hover_text(NO_OFFENSIVE);
    }
    for &p in &country.attack_orders {
        line(ui, ROW, |ui| {
            let cross = PixelButton::new("")
                .icon(Icon::Close)
                .min_size([22.0, 22.0]);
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
}
