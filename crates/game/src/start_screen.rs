//! Выбор страны в начале игры.

use bevy_egui::egui;
use egui::{Align2, RichText};
use sim::CountryId;

use crate::kit::{GOLD, country_chip};
use crate::{Game, Screen};

pub fn draw(ctx: &egui::Context, game: &mut Game) {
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
                game.dock = None;
                game.dirty = true;
            }
        });
}
