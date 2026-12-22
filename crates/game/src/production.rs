//! Вкладка «Производство»: линии военных заводов.

use bevy_egui::egui;
use egui::RichText;
use sim::Equipment;

use crate::Game;
use crate::kit::bar;

pub fn content(ui: &mut egui::Ui, game: &mut Game) {
    let Some(me) = game.world.player else { return };
    let mut set_factories: Option<(usize, u32)> = None;
    let mut set_kind: Option<(usize, Equipment)> = None;
    let mut remove = None;
    let mut add = false;
    let world = &game.world;
    let country = &world.countries[me];
    let free = world.free_military_factories(me);
    ui.label(format!(
        "Военных заводов {:.0}, свободных {free}. Живая сила: {:.0} тыс. (10 тыс. на дивизию).",
        world.military_factories(me),
        country.manpower
    ));
    ui.label(
        RichText::new(
            "Линия набирает опыт, пока выпускает одно и то же. Смена техники теряет опыт.",
        )
        .weak(),
    );
    ui.separator();
    egui::ScrollArea::vertical()
        .max_height(230.0)
        .show(ui, |ui| {
            for (i, line) in country.lines.iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(format!("Линия {}:", i + 1));
                    egui::ComboBox::from_id_salt(("kind", i))
                        .selected_text(line.kind.name())
                        .show_ui(ui, |ui| {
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
                    if ui
                        .small_button("все")
                        .on_hover_text("Отдать все свободные заводы")
                        .clicked()
                    {
                        set_factories = Some((i, line.factories + free));
                    }
                });
                bar(
                    ui,
                    line.efficiency,
                    format!("опыт линии {:.0}%", line.efficiency * 100.0),
                );
                let per_day =
                    line.factories as f32 * line.efficiency * country.mode.military_output();
                let days = if per_day > 0.0 {
                    ((line.kind.cost() - line.progress).max(0.0) / per_day).ceil()
                } else {
                    f32::INFINITY
                };
                bar(
                    ui,
                    line.progress / line.kind.cost(),
                    if days.is_finite() {
                        format!("следующая дивизия через {days:.0} дн.")
                    } else {
                        "стоит".into()
                    },
                );
                ui.separator();
            }
        });
    if ui.button("+ Новая линия").clicked() {
        add = true;
    }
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
}
