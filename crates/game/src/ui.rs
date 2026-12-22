//! Панели игры на egui: верхняя строка, провинция, страна, стройка, производство, газета.

use bevy::prelude::*;
use bevy_egui::{EguiContexts, egui};
use egui::{Align2, Color32, CornerRadius, RichText, Stroke, Vec2 as EVec2};
use sim::{
    Climate, Construction, CountryId, EconomyMode, Equipment, MAX_FACTORIES_PER_PROJECT,
    MAX_INFRASTRUCTURE, Resource, Terrain, World,
};

use crate::labels::LabelCache;
use crate::map_paint::{industry_color, infrastructure_color, resource_color, terrain_color};
use crate::map_view::MainCamera;
use crate::{Game, MapMode, Screen};

const PAPER: Color32 = Color32::from_rgb(232, 224, 200);
const INK: Color32 = Color32::from_rgb(30, 26, 20);
pub const GOLD: Color32 = Color32::from_rgb(230, 196, 110);
const ALARM: Color32 = Color32::from_rgb(240, 110, 80);

/// Окна слева от панели «Область | Провинция»: она справа и занимает до 600 точек.
const LEFT: f32 = 10.0;
const TOP: f32 = 54.0;
/// Стройка и производство стоят правее страницы страны, одно под другим.
const SECOND_COLUMN: f32 = 372.0;
const SECOND_ROW: f32 = 450.0;

/// Подсказка к приказам атаковать, когда наступать некому.
pub const NO_OFFENSIVE: &str =
    "Приказы не работают: доля сил в наступлении 0%. Поднимите её в окне «Война».";

pub fn color32(c: [u8; 3]) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

fn style(ctx: &egui::Context) {
    ctx.all_styles_mut(|s| {
        s.visuals = egui::Visuals::dark();
        let r = CornerRadius::ZERO;
        s.visuals.window_corner_radius = r;
        s.visuals.menu_corner_radius = r;
        for w in [
            &mut s.visuals.widgets.noninteractive,
            &mut s.visuals.widgets.inactive,
            &mut s.visuals.widgets.hovered,
            &mut s.visuals.widgets.active,
            &mut s.visuals.widgets.open,
        ] {
            w.corner_radius = r;
        }
        s.visuals.window_fill = Color32::from_rgb(28, 30, 38);
        s.visuals.panel_fill = Color32::from_rgb(28, 30, 38);
        s.visuals.window_stroke = Stroke::new(2.0, Color32::from_rgb(90, 84, 70));
        s.visuals.window_shadow = egui::Shadow::NONE;
        s.visuals.popup_shadow = egui::Shadow::NONE;
        s.visuals.selection.bg_fill = Color32::from_rgb(140, 100, 40);
        // обычный текст светлее стандартного: мелкие подписи должны читаться
        s.visuals.widgets.noninteractive.fg_stroke.color = Color32::from_gray(205);
        s.visuals.weak_text_color = Some(Color32::from_gray(150));
        s.spacing.item_spacing = EVec2::new(8.0, 5.0);
        s.interaction.selectable_labels = false; // иначе мышь выделяет надписи, как текст
        // полоса прокрутки видна всегда: иначе непонятно, что список длиннее окна
        s.spacing.scroll.floating_allocated_width = 10.0;
        s.spacing.scroll.dormant_background_opacity = 0.4;
        s.spacing.scroll.dormant_handle_opacity = 0.6;
    });
}

pub fn country_chip(ui: &mut egui::Ui, world: &World, c: CountryId) {
    let (rect, _) = ui.allocate_exact_size(EVec2::new(14.0, 14.0), egui::Sense::hover());
    ui.painter()
        .rect_filled(rect, 0.0, color32(world.countries[c].color));
    ui.painter().rect_stroke(
        rect,
        0.0,
        Stroke::new(1.0, Color32::BLACK),
        egui::StrokeKind::Inside,
    );
}

pub fn bar(ui: &mut egui::Ui, frac: f32, text: String) {
    ui.add(
        egui::ProgressBar::new(frac.clamp(0.0, 1.0))
            .text(text)
            .desired_width(220.0)
            .corner_radius(0.0),
    );
}

pub fn draw(
    mut contexts: EguiContexts,
    mut game: ResMut<Game>,
    mut styled: Local<bool>,
    mut label_cache: Local<LabelCache>,
    camera: Single<(&Transform, &Projection), With<MainCamera>>,
) -> Result {
    let ctx = contexts.ctx_mut()?;
    if !*styled {
        style(ctx);
        *styled = true;
    }
    let (camera, projection) = *camera;
    let scale = match projection {
        Projection::Orthographic(o) => o.scale,
        _ => 1.0,
    };
    let game = &mut *game;

    crate::labels::draw(ctx, game, &mut label_cache, camera, scale);

    match game.screen {
        Screen::ChooseCountry => choose_country(ctx, game),
        Screen::Playing => {
            top_bar(ctx, game);
            crate::region_panel::draw(ctx, game);
            country_window(ctx, game);
            construction_window(ctx, game);
            production_window(ctx, game);
            war_panel(ctx, game);
            news_panel(ctx, game);
            newspaper(ctx, game);
        }
    }
    if let Some((text, _)) = &game.toast {
        egui::Area::new("toast".into())
            .order(egui::Order::Foreground) // поверх окон, иначе сообщение не видно
            .anchor(Align2::CENTER_BOTTOM, [0.0, -150.0])
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(Color32::from_rgb(58, 48, 26))
                    .stroke(Stroke::new(2.0, GOLD))
                    .inner_margin(8.0)
                    .show(ui, |ui| {
                        let text = RichText::new(text).color(Color32::WHITE).size(15.0);
                        ui.add(egui::Label::new(text).extend());
                    });
            });
    }
    Ok(())
}

fn choose_country(ctx: &egui::Context, game: &mut Game) {
    egui::Window::new("Пиксельная стратегия 1936")
        .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
        .collapsible(false)
        .resizable(false)
        .default_width(680.0)
        .show(ctx, |ui| {
            ui.label(
                RichText::new("1 января 1936 года. Выберите страну.")
                    .size(18.0)
                    .color(GOLD),
            );
            ui.label("Остальными странами управляет ИИ. Победы нет: игра идёт, сколько захотите.");
            ui.add_space(6.0);
            let world = &game.world;
            let mut order: Vec<CountryId> = (0..world.countries.len()).collect();
            order.sort_by(|&a, &b| {
                let fa = world.civilian_factories(a) + world.military_factories(a);
                let fb = world.civilian_factories(b) + world.military_factories(b);
                fb.total_cmp(&fa)
            });
            let mut chosen = None;
            egui::ScrollArea::vertical()
                .max_height(470.0)
                .show(ui, |ui| {
                    egui::Grid::new("countries")
                        .striped(true)
                        .spacing([14.0, 6.0])
                        .show(ui, |ui| {
                            ui.label("");
                            ui.label(RichText::new("Страна").strong());
                            ui.label(RichText::new("Правитель").strong());
                            ui.label(RichText::new("Области").strong());
                            ui.label(RichText::new("Заводы гражд./воен.").strong());
                            ui.label(RichText::new("Дивизии").strong());
                            ui.label("");
                            ui.end_row();
                            for c in order {
                                let country = &world.countries[c];
                                country_chip(ui, world, c);
                                ui.label(&country.name);
                                ui.label(&country.leader);
                                ui.label(world.area_count(c).to_string());
                                ui.label(format!(
                                    "{:.0} / {:.0}",
                                    world.civilian_factories(c),
                                    world.military_factories(c)
                                ));
                                ui.label(format!("{:.0}", country.army()));
                                if ui.button("Играть").clicked() {
                                    chosen = Some(c);
                                }
                                ui.end_row();
                            }
                        });
                });
            if let Some(c) = chosen {
                game.world.player = Some(c);
                game.screen = Screen::Playing;
                game.paused = true;
                game.country_window = None;
                game.dirty = true;
            }
        });
}

fn top_bar(ctx: &egui::Context, game: &mut Game) {
    let Some(me) = game.world.player else { return };
    egui::Area::new("top".into())
        .anchor(Align2::LEFT_TOP, [0.0, 0.0])
        .show(ctx, |ui| {
            let width = ctx.content_rect().width();
            egui::Frame::new()
                .fill(Color32::from_rgb(22, 24, 30))
                .stroke(Stroke::new(2.0, Color32::from_rgb(90, 84, 70)))
                .inner_margin(egui::Margin::symmetric(10, 6))
                .show(ui, |ui| {
                    ui.set_width(width - 24.0);
                    ui.horizontal(|ui| {
                        country_chip(ui, &game.world, me);
                        let country = &game.world.countries[me];
                        if ui
                            .link(RichText::new(&country.name).strong().size(16.0))
                            .on_hover_text(format!("{}. Страница страны", country.leader))
                            .clicked()
                        {
                            game.country_window = Some(me);
                        }
                        ui.separator();
                        time_controls(ui, game);
                        ui.separator();
                        let world = &game.world;
                        let country = &world.countries[me];
                        ui.label(format!(
                            "Заводы: {:.0} / {:.0}",
                            world.civilian_factories(me),
                            world.military_factories(me)
                        ))
                        .on_hover_text("Гражданские / военные");
                        ui.label(format!("Дивизии: {:.0}", country.army()));
                        ui.label(format!("Живая сила: {:.0} тыс.", country.manpower));
                        ui.separator();
                        ui.toggle_value(&mut game.show_construction, "Стройка");
                        ui.toggle_value(&mut game.show_production, "Производство");
                        ui.separator();
                        map_mode_picker(ui, game);
                    });
                });
        });
}

/// Дата, пауза и скорость.
fn time_controls(ui: &mut egui::Ui, game: &mut Game) {
    let date = game.world.date;
    ui.label(RichText::new(date.text()).size(17.0).color(GOLD));
    ui.label(format!("({})", date.season().name()));
    let pause_text = if game.paused {
        "▶ Пуск"
    } else {
        "⏸ Пауза"
    };
    if ui.button(pause_text).on_hover_text("Пробел").clicked() {
        game.paused = !game.paused;
    }
    for s in 1..=5 {
        if ui
            .selectable_label(game.speed == s, format!("{s}"))
            .on_hover_text("Скорость (клавиши 1–5)")
            .clicked()
        {
            game.speed = s;
        }
    }
}

/// Выбор режима карты, а для карты ресурсов ещё и самого ресурса.
fn map_mode_picker(ui: &mut egui::Ui, game: &mut Game) {
    egui::ComboBox::from_id_salt("mapmode")
        .width(130.0)
        .selected_text(format!("Карта: {}", game.map_mode.name()))
        .show_ui(ui, |ui| {
            for m in MapMode::ALL {
                if ui
                    .selectable_value(&mut game.map_mode, m, m.name())
                    .clicked()
                {
                    game.dirty = true;
                }
            }
        });
    if game.map_mode != MapMode::Resources {
        return;
    }
    egui::ComboBox::from_id_salt("resource")
        .width(110.0)
        .selected_text(game.resource.name())
        .show_ui(ui, |ui| {
            for r in Resource::ALL {
                if ui
                    .selectable_value(&mut game.resource, r, r.name())
                    .clicked()
                {
                    game.dirty = true;
                }
            }
        });
}

/// Что игрок нажал на странице страны.
enum CountryAction {
    SetMode(EconomyMode),
    DeclareWar,
    OfferPeace,
}

fn country_window(ctx: &egui::Context, game: &mut Game) {
    let Some(c) = game.country_window else { return };
    let Some(me) = game.world.player else { return };
    let mut open = true;
    let mut action: Option<CountryAction> = None;
    egui::Window::new(game.world.countries[c].name.clone())
        .id("country".into())
        .open(&mut open)
        .anchor(Align2::LEFT_TOP, [LEFT, TOP])
        .resizable(false)
        .collapsible(false)
        .default_width(340.0)
        .show(ctx, |ui| {
            let world = &game.world;
            let country = &world.countries[c];
            ui.horizontal(|ui| {
                country_chip(ui, world, c);
                ui.label(format!("Правитель: {}", country.leader));
            });
            if !country.alive {
                ui.label(RichText::new("Страна капитулировала.").color(ALARM));
                return;
            }
            country_facts(ui, world, c);
            let enemies = world.enemies(c);
            if enemies.is_empty() {
                ui.label("Ни с кем не воюет.");
            } else {
                let names: Vec<&str> = enemies
                    .iter()
                    .map(|&e| world.countries[e].name.as_str())
                    .collect();
                ui.label(RichText::new(format!("Воюет с: {}", names.join(", "))).color(ALARM));
            }
            ui.separator();
            if c == me {
                action = economy_choice(ui, world, me).map(CountryAction::SetMode);
            } else if world.at_war(me, c) {
                // второй щелчок двойного попадает уже в эту кнопку: его не считаем
                let button = ui.button("Предложить белый мир");
                if button.clicked() && !button.double_clicked() {
                    action = Some(CountryAction::OfferPeace);
                }
            } else if world.countries[me].alive {
                let neighbor = world.neighbor_countries(me).contains(&c);
                let why = "Общей границы нет: воевать можно только с соседями.";
                let text = RichText::new("Объявить войну").color(Color32::from_rgb(255, 120, 100));
                let button = ui
                    .add_enabled(neighbor, egui::Button::new(text))
                    .on_disabled_hover_text(why);
                if button.clicked() && !button.double_clicked() {
                    action = Some(CountryAction::DeclareWar);
                }
                if !neighbor {
                    ui.label(RichText::new(why).weak());
                }
            }
        });
    match action {
        Some(CountryAction::SetMode(mode)) => game.world.set_mode(me, mode),
        Some(CountryAction::DeclareWar) => {
            match game.world.declare_war(me, c) {
                Ok(()) => game.toast(format!("Война: {}", game.world.countries[c].name)),
                Err(e) => game.toast(e),
            }
            game.dirty = true;
        }
        Some(CountryAction::OfferPeace) => {
            if game.world.offer_peace(me, c) {
                game.toast("Мир заключён");
                game.dirty = true;
            } else {
                game.toast("Противник отказался от мира");
            }
        }
        None => {}
    }
    if !open {
        game.country_window = None;
    }
}

/// Главные числа страны: земля, люди, заводы, армия, ресурсы.
fn country_facts(ui: &mut egui::Ui, world: &World, c: CountryId) {
    let country = &world.countries[c];
    let capital = match &world.map.provinces[country.capital].city {
        Some(city) => city,
        None => &world.map.area_of(country.capital).name,
    };
    egui::Grid::new("country_facts")
        .num_columns(2)
        .spacing([12.0, 4.0])
        .show(ui, |ui| {
            let mut row = |name: &str, value: String| {
                ui.label(RichText::new(name).weak());
                ui.label(value);
                ui.end_row();
            };
            row("Столица", capital.clone());
            row(
                "Земля",
                format!(
                    "областей: {}, провинций: {}",
                    world.area_count(c),
                    world.province_count(c)
                ),
            );
            row("Население", format!("{:.1} млн", world.population(c)));
            row(
                "Заводы",
                format!(
                    "гражданских {:.0}, военных {:.0}",
                    world.civilian_factories(c),
                    world.military_factories(c)
                ),
            );
            row(
                "Армия",
                format!(
                    "дивизий {:.0}, из них танковых {:.0}",
                    country.army(),
                    country.armor
                ),
            );
            row("Живая сила", format!("{:.0} тыс.", country.manpower));
            row("Экономика", country.mode.name().to_lowercase());
        });
    ui.separator();
    ui.label(
        RichText::new("Ресурсы страны (добыча)")
            .strong()
            .color(GOLD),
    );
    egui::Grid::new("country_resources")
        .num_columns(4)
        .spacing([12.0, 4.0])
        .show(ui, |ui| {
            for (i, r) in Resource::ALL.into_iter().enumerate() {
                let total: u32 = world
                    .areas
                    .iter()
                    .filter(|a| a.controller == c)
                    .map(|a| a.resources[i] as u32)
                    .sum();
                ui.label(RichText::new(r.name()).weak());
                ui.label(total.to_string());
                if i % 2 == 1 {
                    ui.end_row();
                }
            }
        });
    ui.separator();
}

/// Выбор курса экономики своей страны. Возвращает курс, который выбрал игрок.
fn economy_choice(ui: &mut egui::Ui, world: &World, me: CountryId) -> Option<EconomyMode> {
    let country = &world.countries[me];
    let mut chosen = None;
    ui.label(RichText::new("Курс экономики").strong().color(GOLD));
    if let Some((target, days)) = country.mode_target {
        ui.label(format!("Переход: {} (ещё {days} дн.)", target.name()));
    }
    for m in EconomyMode::ALL {
        let effect = format!(
            "техника ×{:.2}, стройка ×{:.2}, призыв {:.1}% в год",
            m.military_output(),
            m.construction_speed(),
            m.manpower_per_year() * 100.0
        );
        if ui.radio(country.mode == m, m.name()).clicked() {
            chosen = Some(m);
        }
        ui.label(RichText::new(effect).weak().size(11.5));
    }
    ui.label(RichText::new("Повышение идёт 45 дней, понижение 15.").weak());
    chosen
}

/// Где идёт стройка: область, а для укреплений ещё и провинция.
fn build_place(world: &World, b: &Construction) -> String {
    let area = &world.map.area_of(b.province).name;
    if b.kind.for_province() {
        format!("{area}, {}", world.map.province_title(b.province))
    } else {
        area.clone() // в имени уже бывает слово «область» или «бановина»
    }
}

fn construction_window(ctx: &egui::Context, game: &mut Game) {
    if !game.show_construction {
        return;
    }
    let Some(me) = game.world.player else { return };
    let mut open = true;
    let mut cancel = None;
    let mut up = None;
    egui::Window::new("Стройка")
        .open(&mut open)
        .default_pos([SECOND_COLUMN, TOP])
        .default_width(400.0)
        .collapsible(false)
        .show(ctx, |ui| {
            let world = &game.world;
            let country = &world.countries[me];
            let total = world.civilian_factories(me);
            let mut free = world.construction_factories(me);
            ui.label(format!(
                "Гражданских заводов {total:.0}. Строят {free}, остальные делают товары для населения ({:.0}%).",
                country.mode.consumer_share() * 100.0
            ));
            ui.label(RichText::new("Кликните провинцию, чтобы добавить стройку.").color(GOLD));
            ui.label(
                RichText::new(format!(
                    "Одну стройку ведут не больше {MAX_FACTORIES_PER_PROJECT} заводов, верхние в очереди первыми."
                ))
                .weak(),
            );
            ui.separator();
            if country.queue.is_empty() {
                ui.label("Очередь пуста.");
            }
            let speed = country.mode.construction_speed();
            egui::ScrollArea::vertical().max_height(230.0).show(ui, |ui| {
                for (i, b) in country.queue.iter().enumerate() {
                    // заводы раздаются по очереди так же, как это делает мир каждый день
                    let workers = free.min(MAX_FACTORIES_PER_PROJECT);
                    free -= workers;
                    let cost = world.build_cost(b.kind, b.province);
                    let left = (cost - b.progress).max(0.0);
                    let status = if workers == 0 {
                        "ждёт свободных заводов".to_string()
                    } else {
                        let days = (left / (workers as f32 * speed)).ceil();
                        format!("заводов: {workers}, ещё {days:.0} дн.")
                    };
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(format!("{}. {}", i + 1, b.kind.name())).strong());
                        ui.label(build_place(world, b));
                    });
                    ui.horizontal(|ui| {
                        let done = b.progress / cost;
                        bar(ui, done, format!("{:.0}%, {status}", done * 100.0));
                        ui.label(RichText::new(format!("цена {cost:.0}")).weak()).on_hover_text(
                            "Сколько дней работы одного завода нужно на стройку. В горах и болотах дороже, с хорошими дорогами дешевле.",
                        );
                        if i > 0 && ui.small_button("выше").on_hover_text("Поднять в очереди").clicked() {
                            up = Some(i);
                        }
                        if ui.small_button("отменить").clicked() {
                            cancel = Some(i);
                        }
                    });
                }
            });
        });
    if let Some(i) = up {
        game.world.move_build_up(me, i);
    }
    if let Some(i) = cancel {
        game.world.cancel_build(me, i);
    }
    if !open {
        game.show_construction = false;
    }
}

fn production_window(ctx: &egui::Context, game: &mut Game) {
    if !game.show_production {
        return;
    }
    let Some(me) = game.world.player else { return };
    let mut open = true;
    let mut set_factories: Option<(usize, u32)> = None;
    let mut set_kind: Option<(usize, Equipment)> = None;
    let mut remove = None;
    let mut add = false;
    egui::Window::new("Производство")
        .open(&mut open)
        .default_pos([SECOND_COLUMN, SECOND_ROW])
        .default_width(400.0)
        .collapsible(false)
        .show(ctx, |ui| {
            let world = &game.world;
            let country = &world.countries[me];
            let free = world.free_military_factories(me);
            ui.label(format!(
                "Военных заводов {:.0}, свободных {free}. Живая сила: {:.0} тыс. (10 тыс. на дивизию).",
                world.military_factories(me),
                country.manpower
            ));
            ui.label(RichText::new("Линия набирает опыт, пока выпускает одно и то же. Смена техники теряет опыт.").weak());
            ui.separator();
            egui::ScrollArea::vertical().max_height(230.0).show(ui, |ui| {
            for (i, line) in country.lines.iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(format!("Линия {}:", i + 1));
                    egui::ComboBox::from_id_salt(("kind", i)).selected_text(line.kind.name()).show_ui(ui, |ui| {
                        for k in Equipment::ALL {
                            if ui.selectable_label(line.kind == k, k.name()).clicked() {
                                set_kind = Some((i, k));
                            }
                        }
                    });
                    if ui.small_button("убрать").clicked() {
                        remove = Some(i);
                    }
                });
                ui.horizontal(|ui| {
                    if ui.small_button("-").clicked() && line.factories > 0 {
                        set_factories = Some((i, line.factories - 1));
                    }
                    ui.label(format!("заводов: {}", line.factories));
                    if ui.small_button("+").clicked() && free > 0 {
                        set_factories = Some((i, line.factories + 1));
                    }
                    if ui.small_button("все").on_hover_text("Отдать все свободные заводы").clicked() {
                        set_factories = Some((i, line.factories + free));
                    }
                });
                bar(ui, line.efficiency, format!("опыт линии {:.0}%", line.efficiency * 100.0));
                let per_day = line.factories as f32 * line.efficiency * country.mode.military_output();
                let days = if per_day > 0.0 { ((line.kind.cost() - line.progress).max(0.0) / per_day).ceil() } else { f32::INFINITY };
                bar(
                    ui,
                    line.progress / line.kind.cost(),
                    if days.is_finite() { format!("следующая дивизия через {days:.0} дн.") } else { "стоит".into() },
                );
                ui.separator();
            }
            });
            if ui.button("+ Новая линия").clicked() {
                add = true;
            }
        });
    if let Some((i, n)) = set_factories {
        game.world.set_line_factories(me, i, n);
    }
    if let Some((i, k)) = set_kind {
        game.world.set_line_kind(me, i, k);
    }
    if let Some(i) = remove {
        game.world.remove_line(me, i);
    }
    if add {
        game.world.add_line(me, Equipment::Infantry);
    }
    if !open {
        game.show_production = false;
    }
}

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

/// Враг: его армия и кто чью землю занял.
fn enemy_row(ui: &mut egui::Ui, world: &World, me: CountryId, e: CountryId) {
    let enemy = &world.countries[e];
    ui.horizontal(|ui| {
        country_chip(ui, world, e);
        ui.label(RichText::new(&enemy.name).strong());
        ui.label(format!("дивизий: {:.0}", enemy.army()));
    });
    let (areas, provinces) = taken(world, e, me);
    ui.label(format!(
        "Мы заняли: областей {areas}, провинций {provinces}"
    ));
    let (areas, provinces) = taken(world, me, e);
    ui.label(format!(
        "Заняли у нас: областей {areas}, провинций {provinces}"
    ));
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

/// Внизу справа: панель области растёт только до верха этого окна.
fn war_panel(ctx: &egui::Context, game: &mut Game) {
    let Some(me) = game.world.player else { return };
    let enemies = game.world.enemies(me);
    if enemies.is_empty() || !game.world.countries[me].alive {
        return;
    }
    let mut offensive = None;
    let mut cancel_order = None;
    let mut select = None;
    egui::Window::new("Война")
        .anchor(Align2::RIGHT_BOTTOM, [-10.0, -10.0])
        .resizable(false)
        .collapsible(true)
        .default_width(300.0)
        .show(ctx, |ui| {
            let world = &game.world;
            let country = &world.countries[me];
            egui::ScrollArea::vertical()
                .id_salt("enemies")
                .max_height(140.0)
                .show(ui, |ui| {
                    for &e in &enemies {
                        enemy_row(ui, world, me, e);
                    }
                });
            ui.separator();
            if let Some(climate) = front_weather(world, me, &enemies) {
                let mut text = format!(
                    "Погода на фронте: {}. Наступление медленнее на {:.0}%",
                    climate.name.unwrap_or_default(),
                    (1.0 - climate.speed) * 100.0
                );
                if climate.losses > 1.0 {
                    text += &format!(", потери больше на {:.0}%", (climate.losses - 1.0) * 100.0);
                }
                ui.label(RichText::new(text + ".").color(ALARM));
            }
            ui.label("Доля сил в наступлении:");
            let mut share = country.offensive * 100.0;
            let slider = egui::Slider::new(&mut share, 0.0..=100.0)
                .suffix("%")
                .fixed_decimals(0);
            if ui.add(slider).changed() {
                offensive = Some(share / 100.0);
            }
            let battles = &world.battles;
            let mine = battles.iter().filter(|b| b.attacker == me).count();
            let theirs = battles
                .iter()
                .filter(|b| world.provinces[b.target].controller == me)
                .count();
            ui.label(format!(
                "Наши удары: {mine}, удары врага: {theirs}. Остальные войска держат границу."
            ));
            ui.separator();
            ui.label(RichText::new("Приказы атаковать").strong().color(GOLD));
            if country.attack_orders.is_empty() {
                ui.label(RichText::new("Приказов нет: войска сами выбирают, где легче.").weak());
            } else if country.offensive < 0.01 {
                ui.label(RichText::new(NO_OFFENSIVE).color(ALARM));
            }
            egui::ScrollArea::vertical()
                .max_height(110.0)
                .show(ui, |ui| {
                    for &p in &country.attack_orders {
                        ui.horizontal(|ui| {
                            if ui.small_button("отменить").clicked() {
                                cancel_order = Some(p);
                            }
                            let place = format!(
                                "{}, {}",
                                world.map.area_of(p).name,
                                world.map.province_title(p)
                            );
                            if ui.link(place).on_hover_text("Показать на карте").clicked()
                            {
                                select = Some(p);
                            }
                            let battle = battles.iter().find(|b| b.attacker == me && b.target == p);
                            ui.label(match battle {
                                Some(b) => {
                                    let done = b.progress + b.rate * game.day_fraction();
                                    format!("{:.0}%", done.min(1.0) * 100.0)
                                }
                                None => "ждёт".to_string(),
                            });
                        });
                    }
                });
        });
    if let Some(share) = offensive {
        game.world.set_offensive(me, share);
    }
    if let Some(p) = cancel_order {
        if let Err(e) = game.world.toggle_attack_order(me, p) {
            game.toast(e);
        }
        game.dirty = true;
    }
    if let Some(p) = select {
        game.selected = Some(p);
        game.dirty = true;
    }
}

/// Новости в левом нижнем углу, над ними легенда карты.
fn news_panel(ctx: &egui::Context, game: &mut Game) {
    egui::Area::new("news".into())
        .anchor(Align2::LEFT_BOTTOM, [LEFT, -10.0])
        .show(ctx, |ui| {
            let frame = egui::Frame::new()
                .fill(Color32::from_rgb(20, 22, 28))
                .inner_margin(8.0);
            if !matches!(game.map_mode, MapMode::Political | MapMode::Areas) {
                frame.show(ui, |ui| legend(ui, game));
            }
            frame.show(ui, |ui| {
                ui.set_max_width(560.0); // новость влезает в строку и не лезет на страницу страны
                ui.label(RichText::new("Новости").strong().color(GOLD));
                for n in game.world.news.iter().rev().take(5) {
                    ui.label(RichText::new(format!("{}: {}", n.date.text(), n.text)).size(12.5));
                }
            });
        });
}

/// Квадрат цвета в легенде карты.
fn swatch(ui: &mut egui::Ui, color: [u8; 3]) {
    let (rect, _) = ui.allocate_exact_size(EVec2::splat(12.0), egui::Sense::hover());
    ui.painter().rect_filled(rect, 0.0, color32(color));
}

/// Полоса цветов от `from` до `to` с подписями по краям.
fn color_scale(ui: &mut egui::Ui, from: &str, colors: impl Iterator<Item = [u8; 3]>, to: &str) {
    ui.horizontal(|ui| {
        ui.label(from);
        ui.spacing_mut().item_spacing.x = 0.0;
        for color in colors {
            swatch(ui, color);
        }
        ui.add_space(8.0);
        ui.label(to);
    });
}

/// Что значат цвета карты в нынешнем режиме.
fn legend(ui: &mut egui::Ui, game: &Game) {
    let title = |ui: &mut egui::Ui, text: String| {
        ui.label(RichText::new(text).strong().color(GOLD));
    };
    match game.map_mode {
        MapMode::Political | MapMode::Areas => {}
        MapMode::Terrain => {
            title(ui, "Рельеф".into());
            ui.horizontal(|ui| {
                for t in Terrain::ALL {
                    swatch(ui, terrain_color(t));
                    ui.label(t.name());
                }
            });
        }
        MapMode::Industry => {
            title(ui, "Заводы в области".into());
            color_scale(ui, "0", (0..=12).map(industry_color), "12 и больше");
        }
        MapMode::Resources => {
            title(ui, format!("Добыча: {}", game.resource.name()));
            let colors = (0..=10).map(|n| resource_color(game.resource, n));
            color_scale(ui, "нет", colors, "10");
        }
        MapMode::Infrastructure => {
            title(ui, "Дороги и порты области".into());
            let colors = (0..=MAX_INFRASTRUCTURE).map(infrastructure_color);
            color_scale(ui, "0", colors, &MAX_INFRASTRUCTURE.to_string());
        }
    }
}

fn newspaper(ctx: &egui::Context, game: &mut Game) {
    let Some(paper) = game.world.newspaper.clone() else {
        return;
    };
    let mut close = false;
    let mut restart = false;
    egui::Window::new("newspaper")
        .title_bar(false)
        .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
        .resizable(false)
        .frame(
            egui::Frame::new()
                .fill(PAPER)
                .stroke(Stroke::new(3.0, INK))
                .inner_margin(18.0),
        )
        .default_width(480.0)
        .show(ctx, |ui| {
            ui.vertical_centered(|ui| {
                ui.label(
                    RichText::new("ЕВРОПЕЙСКИЙ ВЕСТНИК")
                        .size(26.0)
                        .strong()
                        .color(INK),
                );
                ui.label(RichText::new(paper.date.text()).color(INK));
            });
            ui.add(egui::Separator::default().spacing(10.0));
            ui.label(
                RichText::new(&paper.headline)
                    .size(22.0)
                    .strong()
                    .color(INK),
            );
            ui.add_space(6.0);
            ui.label(RichText::new(&paper.text).size(15.0).color(INK));
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if ui.button("Продолжить").clicked() {
                    close = true;
                }
                let lost = game
                    .world
                    .player
                    .map(|p| !game.world.countries[p].alive)
                    .unwrap_or(false);
                if lost && ui.button("Начать заново").clicked() {
                    restart = true;
                }
            });
        });
    if close {
        game.world.newspaper = None;
    }
    if restart {
        *game = Game::new();
    }
}
