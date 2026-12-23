//! Газета: важная новость, которая ставит игру на паузу.

use bevy_egui::egui;
use egui::{Align, Align2, Layout, RichText, Stroke, Ui};

use crate::Game;
use crate::kit::{self, BORDER, CARD, INK, PIXEL, PixelButton, SMALL, WEAK};

/// Ширина текста газеты.
const WIDTH: f32 = 380.0;
/// Размер заголовка: крупнее всего остального в игре.
const HEADLINE: f32 = 28.0;

/// Толстая линия на всю ширину газеты.
fn rule(ui: &mut Ui) {
    let size = egui::Vec2::new(WIDTH, PIXEL);
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    ui.painter().rect_filled(rect, 0.0, INK);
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
    egui::Area::new("newspaper".into())
        .order(egui::Order::Foreground)
        .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            kit::pixel_box(ui, CARD, BORDER, 16, |ui| {
                ui.set_width(WIDTH);
                ui.spacing_mut().item_spacing.y = 6.0;
                ui.horizontal(|ui| {
                    ui.label("ЕВРОПЕЙСКИЙ ВЕСТНИК");
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let date = RichText::new(paper.date.text());
                        ui.label(date.size(SMALL).color(WEAK));
                    });
                });
                rule(ui);
                ui.label(RichText::new(&paper.headline).size(HEADLINE));
                let (rect, _) =
                    ui.allocate_exact_size(egui::Vec2::new(WIDTH, 1.0), egui::Sense::hover());
                ui.painter()
                    .hline(rect.x_range(), rect.center().y, Stroke::new(1.0, WEAK));
                ui.label(&paper.text);
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    let main = PixelButton::new("Продолжить").on(true);
                    close = ui
                        .add(main.min_size([150.0, 30.0]))
                        .on_hover_text("Закрыть газету. Время стоит на паузе, пробел его запустит")
                        .clicked();
                    if lost {
                        let again = PixelButton::new("Начать заново").min_size([150.0, 30.0]);
                        restart = ui
                            .add(again)
                            .on_hover_text("Эта игра закончится, вы снова выберете страну")
                            .clicked();
                    }
                });
            });
        });
    if close {
        game.world.newspaper = None;
    }
    if restart {
        *game = Game::new();
    }
}
