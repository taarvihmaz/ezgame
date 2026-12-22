//! Верхняя строка: страна, время, главные числа, кнопки окон, режим карты.

use bevy_egui::egui;
use egui::{Align2, Color32, RichText, Stroke};
use sim::Resource;

use crate::dock::Dock;
use crate::kit::{GOLD, country_chip};
use crate::{Game, MapMode};

pub fn draw(ctx: &egui::Context, game: &mut Game) {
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
                            game.dock = Some(Dock::Country(me));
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
                        for (tab, name) in [
                            (Dock::Construction, "Стройка"),
                            (Dock::Production, "Производство"),
                        ] {
                            if ui.selectable_label(game.dock == Some(tab), name).clicked() {
                                game.toggle_dock(tab);
                            }
                        }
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
