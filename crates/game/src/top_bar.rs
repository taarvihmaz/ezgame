//! Верхняя строка: страна, время, главные числа, кнопки окон, режим карты.

use bevy_egui::egui;
use egui::{
    Align, Align2, Button, Color32, FontId, Layout, Margin, Response, RichText, Sense, Stroke, Ui,
    Vec2,
};
use sim::{CountryId, MAX_FACTORIES_PER_PROJECT, MEN_PER_DIVISION, Resource, World};

use crate::dock::Dock;
use crate::kit::{BORDER, CIVILIAN, EMPTY, GOLD, MILITARY, RED, country_chip};
use crate::{Game, MapMode};

const HEIGHT: f32 = 34.0;
/// Уже этой ширины окна прячем название страны и подписи покороче.
const WIDE: f32 = 1280.0;
/// Самая длинная дата: место под неё не меняется, и строка не прыгает каждый день.
const LONGEST_DATE: &str = "30 сентября 1936";
/// Цвет значка «сюда стоит заглянуть».
const ALERT: Color32 = Color32::from_rgb(225, 150, 50);

pub fn draw(ctx: &egui::Context, game: &mut Game) {
    let Some(me) = game.world.player else { return };
    let width = ctx.content_rect().width();
    let wide = width >= WIDE;
    egui::Area::new("top".into())
        .anchor(Align2::LEFT_TOP, [0.0, 0.0])
        .show(ctx, |ui| {
            let margin = Margin::symmetric(8, 3);
            egui::Frame::new()
                .fill(Color32::from_rgb(22, 24, 30))
                .inner_margin(margin)
                .show(ui, |ui| {
                    ui.set_width(width - margin.sum().x);
                    ui.set_height(HEIGHT - margin.sum().y);
                    ui.horizontal_centered(|ui| {
                        ui.spacing_mut().item_spacing.x = if wide { 6.0 } else { 4.0 };
                        country_name(ui, game, me, wide);
                        time_controls(ui, game);
                        ui.separator();
                        numbers(ui, &game.world, me, wide);
                        ui.separator();
                        dock_buttons(ui, game, me);
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            map_mode_picker(ui, game, wide);
                        });
                    });
                });
            let rect = ui.min_rect();
            ui.painter().hline(
                rect.x_range(),
                rect.bottom() - 0.5,
                Stroke::new(1.0, BORDER),
            );
        });
}

fn country_name(ui: &mut Ui, game: &mut Game, me: CountryId, wide: bool) {
    country_chip(ui, &game.world, me);
    if !wide {
        return; // название есть во вкладке «Страна»
    }
    let country = &game.world.countries[me];
    let name = RichText::new(&country.name).strong().size(15.0);
    let hint = format!("Вы играете за эту страну. Правитель: {}", country.leader);
    if ui.link(name).on_hover_text(hint).clicked() {
        game.toggle_dock(Dock::Country(me));
    }
    ui.separator();
}

/// Ширина надписи обычным шрифтом размера `size`.
fn text_width(ui: &Ui, text: &str, size: f32) -> f32 {
    ui.painter()
        .layout_no_wrap(text.to_owned(), FontId::proportional(size), Color32::WHITE)
        .size()
        .x
}

/// Надпись на месте шириной не меньше `min`: соседи не двигаются, когда текст меняется.
fn steady(ui: &mut Ui, min: f32, text: RichText) -> Response {
    let (from, height) = (ui.cursor().left(), ui.spacing().interact_size.y);
    let label = ui.label(text);
    let rest = min - (label.rect.right() - from);
    if rest > 0.0 {
        ui.allocate_exact_size(Vec2::new(rest, height), Sense::hover());
    }
    label
}

/// Дата, пауза и скорость.
fn time_controls(ui: &mut Ui, game: &mut Game) {
    let date = game.world.date;
    let size = 15.0;
    let room = text_width(ui, LONGEST_DATE, size);
    steady(ui, room, RichText::new(date.text()).size(size).color(GOLD)).on_hover_text(format!(
        "Время года: {}. Зимой и в весеннюю распутицу наступать труднее.",
        date.season().name()
    ));
    // на паузе кнопка яркая: сразу видно, что время стоит
    let (text, fill, color) = if game.paused {
        ("▶ Пуск", GOLD, Color32::BLACK)
    } else {
        ("⏸ Пауза", EMPTY, Color32::from_gray(220))
    };
    let button = Button::new(RichText::new(text).color(color))
        .fill(fill)
        .min_size(Vec2::new(70.0, 22.0));
    let hint = if game.paused {
        "Игра на паузе. Запустить время (пробел)"
    } else {
        "Время идёт. Остановить (пробел)"
    };
    if ui.add(button).on_hover_text(hint).clicked() {
        game.paused = !game.paused;
    }
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.x = 1.0;
        for s in 1..=5 {
            let button = Button::selectable(game.speed == s, s.to_string());
            if ui
                .add(button.min_size(Vec2::new(19.0, 22.0)))
                .on_hover_text(format!(
                    "Скорость {s} из 5: день за {:.1} с. Клавиши 1-5",
                    crate::SECONDS_PER_DAY[s - 1]
                ))
                .clicked()
            {
                game.speed = s;
            }
        }
    });
}

/// Главные числа страны.
fn numbers(ui: &mut Ui, world: &World, me: CountryId, wide: bool) {
    let country = &world.countries[me];
    let normal = Color32::from_gray(225);
    let civilian = world.civilian_factories(me);
    number(
        ui,
        if wide {
            "Гражд. заводы"
        } else {
            "Гражд."
        },
        &format!("{civilian:.0}"),
        "888",
        CIVILIAN,
        &format!(
            "Гражданские заводы: {civilian:.0}. Строят {}, остальные делают товары для населения.\n\
             Чем их больше, тем быстрее стройка.",
            world.construction_factories(me)
        ),
    );
    let military = world.military_factories(me);
    number(
        ui,
        if wide {
            "Воен. заводы"
        } else {
            "Воен."
        },
        &format!("{military:.0}"),
        "888",
        MILITARY,
        &format!(
            "Военные заводы: {military:.0}, из них свободно {}.\n\
             Выпускают новые дивизии во вкладке «Производство».",
            world.free_military_factories(me)
        ),
    );
    number(
        ui,
        "Дивизии",
        &format!("{:.0}", country.army()),
        "888",
        normal,
        &format!(
            "Ваша армия: дивизий {:.0}, из них танковых {:.0}.\n\
             Сами расходятся по границам и фронту.",
            country.army(),
            country.armor
        ),
    );
    let few = country.manpower < MEN_PER_DIVISION;
    let mut hint = format!(
        "Живая сила: {:.0} тыс. человек в запасе.\n\
         На новую дивизию нужно {MEN_PER_DIVISION:.0} тыс. Растёт каждый месяц, быстрее \
         при военном курсе экономики.",
        country.manpower
    );
    if few {
        hint += "\nСейчас людей не хватает даже на одну дивизию.";
    }
    number(
        ui,
        if wide {
            "Живая сила"
        } else {
            "Люди"
        },
        &format!("{:.0} тыс.", country.manpower),
        "8888 тыс.",
        if few { RED } else { normal },
        &hint,
    );
}

/// Бледная подпись и число. `room`: текст, под который оставлено место.
fn number(ui: &mut Ui, name: &str, value: &str, room: &str, color: Color32, hint: &str) {
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        let min = text_width(ui, room, 14.0);
        ui.label(RichText::new(name).weak().size(12.0))
            .on_hover_text(hint);
        steady(ui, min, RichText::new(value).size(14.0).color(color)).on_hover_text(hint);
    });
}

/// Кнопки вкладок левого окна. Число на кнопке: длина очереди или заводы без дела.
fn dock_buttons(ui: &mut Ui, game: &mut Game, me: CountryId) {
    let world = &game.world;
    let country = &world.countries[me];
    let jobs = country.queue.len() as u32;
    let builders = world.construction_factories(me);
    let idle_builders = builders.saturating_sub(jobs * MAX_FACTORIES_PER_PROJECT);
    let idle_military = world.free_military_factories(me);

    let mut building = "Что строится и в каком порядке.".to_string();
    let mut badge = None;
    if jobs > 0 {
        building += &format!("\nВ очереди строек: {jobs}.");
        badge = Some((jobs, EMPTY));
    }
    if idle_builders > 0 && country.alive {
        building += &format!(
            "\nСтроящих заводов без дела: {idle_builders}. Щёлкните свою область на карте."
        );
        badge = badge.or(Some((idle_builders, ALERT)));
    }
    let mut production = "Какие дивизии выпускают военные заводы.".to_string();
    let mut free = None;
    if idle_military > 0 && country.alive {
        production += &format!("\nВоенных заводов без дела: {idle_military}.");
        free = Some((idle_military, ALERT));
    }
    let tabs = [
        (
            Dock::Country(me),
            "Страна",
            "Z",
            "Ваша страна: главные числа и курс экономики.".to_string(),
            None,
        ),
        (Dock::Construction, "Стройка", "X", building, badge),
        (Dock::Production, "Производство", "C", production, free),
    ];
    for (tab, name, key, hint, badge) in tabs {
        let hint = format!("{hint}\nКлавиша {key}: открыть или закрыть");
        if dock_button(ui, game.dock == Some(tab), name, badge)
            .on_hover_text(hint)
            .clicked()
        {
            game.toggle_dock(tab);
        }
    }
}

fn dock_button(ui: &mut Ui, open: bool, name: &str, badge: Option<(u32, Color32)>) -> Response {
    let text = RichText::new(name);
    let size = Vec2::new(0.0, 22.0);
    let Some((count, fill)) = badge else {
        return ui.add(Button::new(text).selected(open).min_size(size));
    };
    // яркий значок с тёмным числом: нужно внимание, тёмный со светлым: просто счётчик
    let color = if fill == ALERT {
        Color32::BLACK
    } else {
        Color32::WHITE
    };
    let count = RichText::new(format!(" {count} "))
        .size(12.0)
        .color(color)
        .background_color(fill);
    ui.add(Button::new((text, count)).selected(open).min_size(size))
}

/// Выбор режима карты. Каждый ресурс это отдельная строка того же списка.
fn map_mode_picker(ui: &mut Ui, game: &mut Game, wide: bool) {
    let mut text = match game.map_mode {
        MapMode::Resources => capital(game.resource.name()),
        mode => mode.name().to_string(),
    };
    if wide {
        text = format!("Карта: {}", text.to_lowercase());
    }
    let (mode, resource) = (game.map_mode, game.resource);
    egui::ComboBox::from_id_salt("mapmode")
        .width(if wide { 180.0 } else { 130.0 })
        .height(400.0)
        .selected_text(text)
        .show_ui(ui, |ui| {
            for m in MapMode::ALL {
                if m != MapMode::Resources {
                    ui.selectable_value(&mut game.map_mode, m, m.name());
                }
            }
            ui.separator();
            ui.label(RichText::new("Где добывают").weak().size(12.0));
            for r in Resource::ALL {
                let on = game.map_mode == MapMode::Resources && game.resource == r;
                if ui.selectable_label(on, capital(r.name())).clicked() {
                    game.map_mode = MapMode::Resources;
                    game.resource = r;
                }
            }
        })
        .response
        .on_hover_text("Режим карты: что показывают цвета");
    if (mode, resource) != (game.map_mode, game.resource) {
        game.dirty = true;
    }
}

/// То же слово с большой буквы.
fn capital(word: &str) -> String {
    let mut letters = word.chars();
    match letters.next() {
        Some(first) => first.to_uppercase().chain(letters).collect(),
        None => String::new(),
    }
}
