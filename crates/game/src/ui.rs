//! Порядок окон на экране. Сами окна лежат в отдельных файлах, общие детали в `kit`.

use bevy::prelude::*;
use bevy_egui::{EguiContexts, egui};

use crate::kit::{CARD, EDGE, GOLD, INK, LEFT_TOTAL, TEXT, TOP};
use crate::labels::LabelCache;
use crate::map_view::MainCamera;
use crate::{Game, Screen};

pub fn draw(
    mut contexts: EguiContexts,
    mut game: ResMut<Game>,
    mut styled: Local<bool>,
    mut label_cache: Local<LabelCache>,
    camera: Single<(&Transform, &Projection), With<MainCamera>>,
) -> Result {
    let ctx = contexts.ctx_mut()?;
    if !*styled {
        crate::kit::style(ctx);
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
        Screen::ChooseCountry => crate::start_screen::draw(ctx, game),
        Screen::Playing => {
            crate::top_bar::draw(ctx, game);
            crate::alerts::draw(ctx, game);
            crate::map_modes::draw(ctx, game);
            crate::region_panel::draw(ctx, game);
            crate::dock::draw(ctx, game);
            // справа снизу вверх: каждое следующее окно смотрит, где началось предыдущее
            crate::news::draw(ctx, game);
            crate::war_panel::draw(ctx, game);
            crate::newspaper::draw(ctx, game);
            crate::map_tip::draw(ctx, game);
        }
    }
    if let Some((text, _)) = &game.toast {
        toast(ctx, game, text);
    }
    Ok(())
}

/// Короткое сообщение сверху посередине, ниже ряда предупреждений.
/// Если посередине тесно, сдвигается между окном слева и окном «Война».
fn toast(ctx: &egui::Context, game: &Game, text: &str) {
    const MARGIN: egui::Margin = egui::Margin::symmetric(12, 6);
    const ALERTS: f32 = 42.0; // высота ряда предупреждений с отступом
    let screen = ctx.content_rect();
    let at_war = game
        .world
        .player
        .is_some_and(|me| game.world.countries[me].alive && !game.world.enemies(me).is_empty());
    let mut left = screen.left() + EDGE;
    if game.dock.is_some() {
        left += LEFT_TOTAL + EDGE;
    }
    let mut right = screen.right() - EDGE;
    if at_war && let Some(war) = ctx.memory(|m| m.area_rect(crate::war_panel::WINDOW)) {
        right = war.left() - EDGE;
    }
    let font = egui::FontId::proportional(TEXT);
    let wrap = (right - left).min(440.0) - MARGIN.sum().x;
    let galley = ctx.fonts_mut(|f| f.layout(text.to_owned(), font, INK, wrap));
    let width = galley.size().x + MARGIN.sum().x;
    let x = (screen.center().x - width / 2.0)
        .min(right - width)
        .max(left);
    egui::Area::new("toast".into())
        .order(egui::Order::Foreground) // поверх окон, иначе сообщение не видно
        .interactable(false)
        .fixed_pos([x.round(), TOP + ALERTS])
        .show(ctx, |ui| {
            crate::kit::pixel_box(ui, CARD, GOLD, MARGIN, |ui| {
                ui.add(egui::Label::new(galley));
            });
        });
}
