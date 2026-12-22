//! Окно слева с вкладками «Страна», «Стройка», «Производство».
//! Открыта одна вкладка за раз, поэтому окна не закрывают карту и друг друга.

use bevy_egui::egui;
use egui::{Align2, RichText};
use sim::CountryId;

use crate::Game;
use crate::kit::{self, EDGE, SMALL, TOP};

/// Ширина содержимого окна.
pub const WIDTH: f32 = 300.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Dock {
    Country(CountryId),
    Construction,
    Production,
}

pub fn draw(ctx: &egui::Context, game: &mut Game) {
    let (Some(tab), Some(me)) = (game.dock, game.world.player) else {
        return;
    };
    // снизу слева новости: окно до них не доходит, длинное содержимое прокручивается
    let room = (ctx.content_rect().height() - TOP - 130.0).max(200.0);
    let mut closed = false;
    kit::window("dock")
        .anchor(Align2::LEFT_TOP, [EDGE, TOP])
        .show(ctx, |ui| {
            ui.set_width(WIDTH);
            closed = kit::header(ui, |ui| tabs(ui, game, tab, me));
            ui.separator();
            egui::ScrollArea::vertical()
                .id_salt(match tab {
                    Dock::Country(_) => "country",
                    Dock::Construction => "construction",
                    Dock::Production => "production",
                })
                .max_height(room)
                .show(ui, |ui| {
                    ui.set_width(WIDTH);
                    match tab {
                        Dock::Country(c) => crate::country::content(ui, game, c),
                        Dock::Construction => crate::construction::content(ui, game),
                        Dock::Production => crate::production::content(ui, game),
                    }
                });
        });
    if closed {
        game.dock = None;
    }
}

fn tabs(ui: &mut egui::Ui, game: &mut Game, tab: Dock, me: CountryId) {
    let jobs = game.world.countries[me].queue.len();
    let building = if jobs > 0 {
        format!("Стройка {jobs}")
    } else {
        "Стройка".to_string()
    };
    for (target, name, key) in [
        (Dock::Country(me), "Страна".to_string(), "Z"),
        (Dock::Construction, building, "X"),
        (Dock::Production, "Производство".to_string(), "C"),
    ] {
        if ui
            .selectable_label(tab == target, name)
            .on_hover_text(RichText::new(format!("Клавиша {key}")).size(SMALL))
            .clicked()
        {
            game.dock = Some(target);
        }
    }
}
