//! Окно слева: «Страна», «Стройка» или «Производство». Открыто одно за раз,
//! переключают его кнопки верхней панели.

use bevy_egui::egui;
use egui::{Align2, RichText, Vec2};
use sim::CountryId;

use crate::Game;
use crate::kit::{self, BIG, EDGE, LEFT_WIDTH, PADDING, TOP};

/// Прежнее имя ширины, пока им пользуется news.rs.
#[allow(dead_code)]
pub const WIDTH: f32 = LEFT_WIDTH;

/// Шапка вместе с просветом под ней.
const HEADER: f32 = 32.0;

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
    let title = match tab {
        Dock::Country(c) if c == me => "Страна",
        Dock::Country(_) => "Дипломатия",
        Dock::Construction => "Стройка",
        Dock::Production => "Производство",
    };
    // до низа экрана, дальше прокрутка
    let screen = ctx.content_rect().height();
    let room = (screen - TOP - EDGE - 2.0 * PADDING - HEADER).max(200.0);
    let mut closed = false;
    kit::panel(ctx, "dock", Align2::LEFT_TOP, Vec2::new(EDGE, TOP), |ui| {
        ui.set_width(LEFT_WIDTH);
        closed = kit::header(ui, |ui| {
            ui.label(RichText::new(title).size(BIG));
        });
        ui.add_space(3.0);
        egui::ScrollArea::vertical()
            .id_salt(title)
            .max_height(room)
            // без этого egui оставил бы высоту прошлой вкладки и включил прокрутку зря
            .min_scrolled_height(room)
            .show(ui, |ui| {
                ui.set_width(LEFT_WIDTH);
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
