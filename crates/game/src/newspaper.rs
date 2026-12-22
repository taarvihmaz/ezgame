//! Газета: важная новость, которая ставит игру на паузу.

use bevy_egui::egui;
use egui::{Align2, Color32, RichText, Stroke};

use crate::Game;

const PAPER: Color32 = Color32::from_rgb(232, 224, 200);
const INK: Color32 = Color32::from_rgb(30, 26, 20);

pub fn draw(ctx: &egui::Context, game: &mut Game) {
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
