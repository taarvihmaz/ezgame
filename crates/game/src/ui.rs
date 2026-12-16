//! Панели игры на egui: верхняя строка, провинция, страна, стройка, производство, газета.

use bevy::prelude::*;
use bevy_egui::{EguiContexts, egui};
use egui::{Align2, Color32, CornerRadius, RichText, Stroke, Vec2 as EVec2};
use sim::{BuildKind, CountryId, EconomyMode, Equipment, World};

use crate::map_view::{MainCamera, cell_to_world};
use crate::{Game, MapMode, Screen};

const PAPER: Color32 = Color32::from_rgb(232, 224, 200);
const INK: Color32 = Color32::from_rgb(30, 26, 20);
const GOLD: Color32 = Color32::from_rgb(230, 196, 110);

fn color32(c: [u8; 3]) -> Color32 {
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
        s.spacing.item_spacing = EVec2::new(8.0, 5.0);
    });
}

fn country_chip(ui: &mut egui::Ui, world: &World, c: CountryId) {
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

fn bar(ui: &mut egui::Ui, frac: f32, text: String) {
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
    camera: Single<(&Camera, &GlobalTransform, &Projection), With<MainCamera>>,
) -> Result {
    let ctx = contexts.ctx_mut()?;
    if !*styled {
        style(ctx);
        *styled = true;
    }
    let (cam, cam_tf, projection) = *camera;
    let scale = match projection {
        Projection::Orthographic(o) => o.scale,
        _ => 1.0,
    };
    let game = &mut *game;

    map_labels(ctx, game, cam, cam_tf, scale);

    match game.screen {
        Screen::ChooseCountry => choose_country(ctx, game),
        Screen::Playing => {
            top_bar(ctx, game);
            province_window(ctx, game);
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
            .anchor(Align2::CENTER_BOTTOM, [0.0, -150.0])
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(Color32::from_rgb(120, 40, 30))
                    .inner_margin(8.0)
                    .show(ui, |ui| {
                        ui.label(RichText::new(text).color(Color32::WHITE).size(15.0));
                    });
            });
    }
    Ok(())
}

/// Подписи на карте: дивизии в провинциях и названия стран.
fn map_labels(
    ctx: &egui::Context,
    game: &Game,
    cam: &Camera,
    cam_tf: &GlobalTransform,
    scale: f32,
) {
    let world = &game.world;
    let painter = ctx.layer_painter(egui::LayerId::background());
    let to_screen = |x: f32, y: f32| -> Option<egui::Pos2> {
        let p = cell_to_world(world, x, y);
        cam.world_to_viewport(cam_tf, p.extend(0.0))
            .ok()
            .map(|v| egui::pos2(v.x, v.y))
    };
    let cell_px = crate::map_view::CELL / scale; // сколько точек экрана на одну клетку

    // названия стран
    if game.map_mode == MapMode::Political || cell_px < 6.0 {
        // подписываем каждый связный кусок суши страны: кусок со столицей всегда,
        // остальные (колонии, захваченное) только если они крупные
        let n = world.provinces.len();
        let mut seen = vec![false; n];
        let mut parts: Vec<(CountryId, f32, f32, f32, bool)> = Vec::new();
        for start in 0..n {
            if seen[start] {
                continue;
            }
            let c = world.provinces[start].controller;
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
                has_capital |= world.countries[c].capital == p;
                for &q in &def.land_neighbors {
                    if !seen[q] && world.provinces[q].controller == c {
                        seen[q] = true;
                        stack.push(q);
                    }
                }
            }
            parts.push((c, sx / cells, sy / cells, cells, has_capital));
        }
        for (c, x, y, cells, has_capital) in parts {
            let country = &world.countries[c];
            if !country.alive || (!has_capital && cells < 350.0) {
                continue;
            }
            let size = (cells.sqrt() * cell_px * 0.16).clamp(9.0, 34.0);
            if size < 10.0 && cells < 400.0 {
                continue;
            }
            if let Some(pos) = to_screen(x, y) {
                let text = country.name.to_uppercase();
                let font = egui::FontId::proportional(size);
                painter.text(
                    pos + EVec2::new(1.5, 1.5),
                    Align2::CENTER_CENTER,
                    &text,
                    font.clone(),
                    Color32::from_black_alpha(170),
                );
                painter.text(
                    pos,
                    Align2::CENTER_CENTER,
                    &text,
                    font,
                    Color32::from_white_alpha(225),
                );
            }
        }
    }

    // дивизии числом внутри провинций
    if cell_px >= 3.5 {
        for (i, p) in world.provinces.iter().enumerate() {
            let divisions = p.garrison
                + world
                    .battles
                    .iter()
                    .filter(|b| b.from == i && b.attacker == p.controller)
                    .map(|b| {
                        let a = &world.countries[b.attacker];
                        let count = world
                            .battles
                            .iter()
                            .filter(|x| x.attacker == b.attacker)
                            .count()
                            .max(1);
                        a.army() * a.offensive / count as f32
                    })
                    .sum::<f32>();
            if divisions < 0.5 {
                continue;
            }
            let def = &world.map.provinces[i];
            let Some(pos) = to_screen(def.label.0 as f32, def.label.1 as f32) else {
                continue;
            };
            let text = format!("{}", divisions.round() as i64);
            let font = egui::FontId::monospace(11.0);
            let galley = painter.layout_no_wrap(text, font, Color32::WHITE);
            let rect = egui::Rect::from_center_size(pos, galley.size() + EVec2::new(6.0, 2.0));
            let color = color32(world.countries[p.controller].color);
            painter.rect_filled(rect, 0.0, Color32::from_rgb(20, 20, 24));
            painter.rect_stroke(rect, 0.0, Stroke::new(1.0, color), egui::StrokeKind::Inside);
            painter.galley(rect.min + EVec2::new(3.0, 1.0), galley, Color32::WHITE);
        }
        // бои: красная метка в атакуемой провинции
        for b in &world.battles {
            let def = &world.map.provinces[b.target];
            if let Some(pos) = to_screen(def.label.0 as f32, def.label.1 as f32 - 2.5) {
                let r = egui::Rect::from_center_size(pos, EVec2::splat(7.0));
                painter.rect_filled(r, 0.0, Color32::from_rgb(220, 40, 30));
                painter.rect_stroke(
                    r,
                    0.0,
                    Stroke::new(1.0, Color32::BLACK),
                    egui::StrokeKind::Outside,
                );
            }
        }
    }
}

fn choose_country(ctx: &egui::Context, game: &mut Game) {
    egui::Window::new("Пиксельная стратегия 1936")
        .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
        .collapsible(false)
        .resizable(false)
        .default_width(620.0)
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
                            ui.label(RichText::new("Заводы гражд./воен.").strong());
                            ui.label(RichText::new("Дивизии").strong());
                            ui.label("");
                            ui.end_row();
                            for c in order {
                                let country = &world.countries[c];
                                country_chip(ui, world, c);
                                ui.label(&country.name);
                                ui.label(&country.leader);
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
                        let world = &game.world;
                        let country = &world.countries[me];
                        country_chip(ui, world, me);
                        if ui
                            .link(RichText::new(&country.name).strong().size(16.0))
                            .clicked()
                        {
                            game.country_window = Some(me);
                        }
                        ui.label(RichText::new(&country.leader).weak());
                        ui.separator();
                        ui.label(RichText::new(world.date.text()).size(17.0).color(GOLD));
                        ui.label(format!("({})", world.date.season().name()));
                        ui.separator();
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
                        ui.separator();
                        let world = &game.world;
                        let country = &world.countries[me];
                        ui.label(format!(
                            "Гражд. заводы: {:.0}",
                            world.civilian_factories(me)
                        ));
                        ui.label(format!("Воен. заводы: {:.0}", world.military_factories(me)));
                        ui.label(format!("Дивизии: {:.0}", country.army()));
                        ui.label(format!("Живая сила: {:.0} тыс.", country.manpower));
                        ui.separator();
                        if ui
                            .selectable_label(game.show_construction, "Стройка")
                            .clicked()
                        {
                            game.show_construction = !game.show_construction;
                        }
                        if ui
                            .selectable_label(game.show_production, "Производство")
                            .clicked()
                        {
                            game.show_production = !game.show_production;
                        }
                        let modes = [MapMode::Political, MapMode::Terrain, MapMode::Industry];
                        egui::ComboBox::from_id_salt("mapmode")
                            .selected_text(format!("Карта: {}", game.map_mode.name()))
                            .show_ui(ui, |ui| {
                                for m in modes {
                                    if ui
                                        .selectable_value(&mut game.map_mode, m, m.name())
                                        .clicked()
                                    {
                                        game.dirty = true;
                                    }
                                }
                            });
                    });
                });
        });
}

fn province_window(ctx: &egui::Context, game: &mut Game) {
    let Some(p) = game.selected else { return };
    let me = game.world.player;
    let mut open = true;
    let mut build: Option<BuildKind> = None;
    let def = game.world.map.provinces[p].clone();
    egui::Window::new(format!("{} ", def.name))
        .id("province".into())
        .open(&mut open)
        .anchor(Align2::LEFT_TOP, [10.0, 60.0])
        .resizable(false)
        .collapsible(false)
        .default_width(300.0)
        .show(ctx, |ui| {
            let world = &game.world;
            let prov = &world.provinces[p];
            ui.horizontal(|ui| {
                country_chip(ui, world, prov.controller);
                ui.label(format!(
                    "Контроль: {}",
                    world.countries[prov.controller].name
                ));
            });
            if prov.occupied() {
                ui.label(
                    RichText::new(format!(
                        "Оккупирована. Законный владелец: {}",
                        world.countries[prov.owner].name
                    ))
                    .color(Color32::from_rgb(230, 120, 90)),
                );
            }
            ui.separator();
            ui.label(RichText::new("Область (экономика)").strong().color(GOLD));
            ui.label(format!("Население: {:.1} млн", def.population));
            ui.label(format!("Гражданские заводы: {}", prov.civilian));
            ui.label(format!("Военные заводы: {}", prov.military));
            ui.label(format!(
                "Места под заводы: {} из {}",
                world.used_slots(p),
                world.slots(p)
            ));
            ui.separator();
            ui.label(RichText::new("Провинция (тактика)").strong().color(GOLD));
            ui.label(format!("Рельеф: {}", def.terrain.name()));
            ui.label(format!("Укрепления: {} из {}", prov.fort, sim::MAX_FORT));
            ui.label(format!("Дивизии здесь: {:.1}", prov.garrison));
            if def.capital && world.countries[prov.owner].capital == p {
                ui.label("Столица. Если её взять, страна капитулирует.");
            }
            for b in world.battles.iter().filter(|b| b.target == p) {
                ui.label(
                    RichText::new(format!(
                        "Идёт бой! Наступает: {}",
                        world.countries[b.attacker].name
                    ))
                    .color(Color32::from_rgb(240, 90, 70)),
                );
                bar(ui, b.progress, format!("{:.0}%", b.progress * 100.0));
            }
            if Some(prov.controller) == me {
                ui.separator();
                ui.label(RichText::new("Построить здесь").strong());
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Гражданский завод").clicked() {
                        build = Some(BuildKind::CivilianFactory);
                    }
                    if ui.button("Военный завод").clicked() {
                        build = Some(BuildKind::MilitaryFactory);
                    }
                    if ui.button("Укрепление").clicked() {
                        build = Some(BuildKind::Fort);
                    }
                });
            }
        });
    if let (Some(kind), Some(me)) = (build, me) {
        match game.world.queue_build(me, kind, p) {
            Ok(()) => {
                game.toast(format!("{}: добавлено в очередь стройки", kind.name()));
                game.show_construction = true;
            }
            Err(e) => game.toast(e),
        }
    }
    if !open {
        game.selected = None;
        game.dirty = true;
    }
}

fn country_window(ctx: &egui::Context, game: &mut Game) {
    let Some(c) = game.country_window else { return };
    let Some(me) = game.world.player else { return };
    let mut open = true;
    let mut action: Option<&str> = None;
    let mut new_mode: Option<EconomyMode> = None;
    egui::Window::new(game.world.countries[c].name.clone())
        .id("country".into())
        .open(&mut open)
        .anchor(Align2::RIGHT_TOP, [-10.0, 60.0])
        .resizable(false)
        .collapsible(false)
        .default_width(320.0)
        .show(ctx, |ui| {
            let world = &game.world;
            let country = &world.countries[c];
            ui.horizontal(|ui| {
                country_chip(ui, world, c);
                ui.label(format!("Правитель: {}", country.leader));
            });
            if !country.alive {
                ui.label(
                    RichText::new("Страна капитулировала.").color(Color32::from_rgb(230, 120, 90)),
                );
                return;
            }
            ui.label(format!("Провинций: {}", world.province_count(c)));
            ui.label(format!("Население: {:.1} млн", world.population(c)));
            ui.label(format!(
                "Заводы: гражданских {:.0}, военных {:.0}",
                world.civilian_factories(c),
                world.military_factories(c)
            ));
            ui.label(format!(
                "Армия: {:.0} дивизий (танковых {:.0})",
                country.army(),
                country.armor
            ));
            ui.label(format!("Экономика: {}", country.mode.name()));
            let enemies = world.enemies(c);
            if enemies.is_empty() {
                ui.label("Ни с кем не воюет.");
            } else {
                let names: Vec<&str> = enemies
                    .iter()
                    .map(|&e| world.countries[e].name.as_str())
                    .collect();
                ui.label(
                    RichText::new(format!("Воюет с: {}", names.join(", ")))
                        .color(Color32::from_rgb(240, 110, 80)),
                );
            }
            ui.separator();
            if c == me {
                ui.label(RichText::new("Курс экономики").strong().color(GOLD));
                if let Some((target, days)) = country.mode_target {
                    ui.label(format!("Переход: {} (ещё {days} дн.)", target.name()));
                }
                for m in EconomyMode::ALL {
                    let current = country.mode == m;
                    let text = format!(
                        "{}  (техника ×{:.2}, стройка ×{:.2}, призыв {:.1}%/год)",
                        m.name(),
                        m.military_output(),
                        m.construction_speed(),
                        m.manpower_per_year() * 100.0
                    );
                    if ui.radio(current, text).clicked() {
                        new_mode = Some(m);
                    }
                }
                ui.label(RichText::new("Повышение идёт 45 дней, понижение 15.").weak());
            } else if world.at_war(me, c) {
                if ui.button("Предложить белый мир").clicked() {
                    action = Some("peace");
                }
            } else if world.countries[me].alive {
                if ui
                    .button(RichText::new("Объявить войну").color(Color32::from_rgb(255, 120, 100)))
                    .clicked()
                {
                    action = Some("war");
                }
                if !world.neighbor_countries(me).contains(&c) {
                    ui.label(
                        RichText::new("Общей границы нет: воевать можно только с соседями.").weak(),
                    );
                }
            }
        });
    if let Some(m) = new_mode {
        game.world.set_mode(me, m);
    }
    match action {
        Some("war") => {
            if game.world.declare_war(me, c).is_ok() {
                game.toast(format!("Война: {}", game.world.countries[c].name));
                game.dirty = true;
            }
        }
        Some("peace") => {
            if game.world.offer_peace(me, c) {
                game.toast("Мир заключён");
                game.dirty = true;
            } else {
                game.toast("Противник отказался от мира");
            }
        }
        _ => {}
    }
    if !open {
        game.country_window = None;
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
        .default_pos([10.0, 420.0])
        .default_width(420.0)
        .collapsible(false)
        .show(ctx, |ui| {
            let world = &game.world;
            let country = &world.countries[me];
            let total = world.civilian_factories(me);
            let free = world.construction_factories(me);
            ui.label(format!(
                "Гражданских заводов {total:.0}. Строят {free}, остальные делают товары для населения ({:.0}%).",
                country.mode.consumer_share() * 100.0
            ));
            ui.label(RichText::new("На одну стройку идёт не больше 10 заводов. Добавить стройку: кликните провинцию.").weak());
            ui.separator();
            if country.queue.is_empty() {
                ui.label("Очередь пуста.");
            }
            egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
                for (i, b) in country.queue.iter().enumerate() {
                    ui.horizontal(|ui| {
                        ui.label(format!("{}. {} — {}", i + 1, b.kind.name(), world.map.provinces[b.province].name));
                    });
                    ui.horizontal(|ui| {
                        let frac = b.progress / b.kind.cost();
                        bar(ui, frac, format!("{:.0}%  заводов: {}", frac * 100.0, b.assigned));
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
        .default_pos([460.0, 420.0])
        .default_width(430.0)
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

fn war_panel(ctx: &egui::Context, game: &mut Game) {
    let Some(me) = game.world.player else { return };
    let enemies = game.world.enemies(me);
    if enemies.is_empty() || !game.world.countries[me].alive {
        return;
    }
    egui::Window::new("Война")
        .anchor(Align2::RIGHT_BOTTOM, [-10.0, -10.0])
        .resizable(false)
        .collapsible(true)
        .default_width(300.0)
        .show(ctx, |ui| {
            for &e in &enemies {
                ui.horizontal(|ui| {
                    country_chip(ui, &game.world, e);
                    ui.label(format!(
                        "{}: {:.0} дивизий",
                        game.world.countries[e].name,
                        game.world.countries[e].army()
                    ));
                });
            }
            let mut share = game.world.countries[me].offensive * 100.0;
            ui.label("Доля сил в наступлении:");
            if ui
                .add(egui::Slider::new(&mut share, 0.0..=100.0).suffix("%"))
                .changed()
            {
                game.world.set_offensive(me, share / 100.0);
            }
            let mine = game
                .world
                .battles
                .iter()
                .filter(|b| b.attacker == me)
                .count();
            let theirs = game
                .world
                .battles
                .iter()
                .filter(|b| game.world.provinces[b.target].controller == me)
                .count();
            ui.label(format!(
                "Наступаем на {mine} участках, враг давит на {theirs}."
            ));
            ui.label(RichText::new("Остальные войска сами встают в оборону на границе.").weak());
        });
}

fn news_panel(ctx: &egui::Context, game: &mut Game) {
    egui::Area::new("news".into())
        .anchor(Align2::LEFT_BOTTOM, [10.0, -10.0])
        .show(ctx, |ui| {
            egui::Frame::new()
                .fill(Color32::from_rgba_unmultiplied(20, 22, 28, 220))
                .inner_margin(8.0)
                .show(ui, |ui| {
                    ui.set_max_width(460.0);
                    ui.label(RichText::new("Новости").strong().color(GOLD));
                    for n in game.world.news.iter().rev().take(5) {
                        ui.label(
                            RichText::new(format!("{} — {}", n.date.text(), n.text)).size(12.5),
                        );
                    }
                });
        });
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
