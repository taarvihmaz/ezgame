//! Порядок окон на экране. Сами окна лежат в отдельных файлах, общие детали в `kit`.

use bevy::prelude::*;
use bevy_egui::{EguiContexts, egui};
use egui::{Color32, Stroke, Vec2};

use crate::kit::{EDGE, GOLD, TOP};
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
            crate::war_panel::draw(ctx, game);
            crate::news::draw(ctx, game);
            crate::newspaper::draw(ctx, game);
            crate::map_tip::draw(ctx, game);
        }
    }
    if let Some((text, _)) = &game.toast {
        toast(ctx, game, text);
    }
    Ok(())
}

/// Короткое сообщение внизу. Встаёт между новостями и окном «Война», а если там тесно, над ними.
fn toast(ctx: &egui::Context, game: &Game, text: &str) {
    const MARGIN: Vec2 = Vec2::new(10.0, 6.0);
    let screen = ctx.content_rect();
    let font = egui::FontId::proportional(14.0);
    let wrap = (screen.width() - 2.0 * EDGE).min(440.0) - 2.0 * MARGIN.x;
    let galley = ctx.fonts_mut(|f| f.layout(text.to_owned(), font, Color32::WHITE, wrap));
    let size = galley.size() + 2.0 * MARGIN;

    let place = |id: &str| ctx.memory(|m| m.area_rect(egui::Id::new(id)));
    let news = place("news");
    let at_war = game
        .world
        .player
        .is_some_and(|me| game.world.countries[me].alive && !game.world.enemies(me).is_empty());
    let war = place(crate::war_panel::WINDOW).filter(|_| at_war);
    let left = news.map_or(screen.left(), |r| r.right()) + EDGE;
    let right = war.map_or(screen.right(), |r| r.left()) - EDGE;
    let mut x = screen.center().x - size.x / 2.0;
    let mut bottom = screen.bottom() - EDGE;
    if right - left >= size.x {
        x = x.clamp(left, right - size.x);
    } else {
        // поднимаемся только над теми окнами, которые закрыли бы
        for rect in [news, war].into_iter().flatten() {
            if rect.left() < x + size.x && rect.right() > x {
                bottom = bottom.min(rect.top() - EDGE);
            }
        }
    }
    let y = (bottom - size.y).max(TOP);
    egui::Area::new("toast".into())
        .order(egui::Order::Foreground) // поверх окон, иначе сообщение не видно
        .interactable(false)
        .fixed_pos([x, y])
        .show(ctx, |ui| {
            egui::Frame::new()
                .fill(Color32::from_rgb(58, 48, 26))
                .stroke(Stroke::new(1.0, GOLD))
                .inner_margin(MARGIN)
                .show(ui, |ui| ui.add(egui::Label::new(galley)));
        });
}
