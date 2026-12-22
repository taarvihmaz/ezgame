//! Газета: важная новость, которая ставит игру на паузу.

use bevy_egui::egui;
use egui::{Align, Align2, Button, Color32, Layout, RichText, Stroke, Vec2};

use crate::Game;

const PAPER: Color32 = Color32::from_rgb(232, 224, 200);
const INK: Color32 = Color32::from_rgb(30, 26, 20);
/// Ширина текста газеты.
const WIDTH: f32 = 360.0;

fn ink(text: &str, size: f32) -> RichText {
    RichText::new(text).size(size).color(INK)
}

pub fn draw(ctx: &egui::Context, game: &mut Game) {
    let Some(paper) = game.world.newspaper.clone() else {
        return;
    };
    // после поражения можно начать заново
    let lost = game
        .world
        .player
        .is_some_and(|p| !game.world.countries[p].alive);
    let mut close = false;
    let mut restart = false;
    // закрывается только кнопкой: щелчок мимо или клавиша газету не прячут
    egui::Window::new("newspaper")
        .title_bar(false)
        .order(egui::Order::Foreground)
        .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
        .resizable(false)
        .frame(
            egui::Frame::new()
                .fill(PAPER)
                .stroke(Stroke::new(2.0, INK))
                .inner_margin(14.0),
        )
        .show(ctx, |ui| {
            ui.set_width(WIDTH);
            ui.visuals_mut().widgets.noninteractive.bg_stroke = Stroke::new(1.0, INK);
            ui.horizontal(|ui| {
                ui.label(ink("ЕВРОПЕЙСКИЙ ВЕСТНИК", 14.0).strong());
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(ink(&paper.date.text(), 13.0));
                });
            });
            ui.separator();
            ui.label(ink(&paper.headline, 19.0).strong());
            ui.add_space(2.0);
            ui.label(ink(&paper.text, 14.0));
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let text = RichText::new("Продолжить").color(PAPER).size(14.0).strong();
                let main = Button::new(text).fill(INK).min_size(Vec2::new(150.0, 26.0));
                close = ui
                    .add(main)
                    .on_hover_text("Закрыть газету. Время стоит на паузе, пробел его запустит.")
                    .clicked();
                if lost {
                    let again = Button::new(ink("Начать заново", 14.0))
                        .fill(PAPER)
                        .stroke(Stroke::new(1.0, INK))
                        .min_size(Vec2::new(0.0, 26.0));
                    restart = ui
                        .add(again)
                        .on_hover_text("Эта игра закончится, вы снова выберете страну.")
                        .clicked();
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
