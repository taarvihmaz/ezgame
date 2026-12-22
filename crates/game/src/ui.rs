//! Порядок окон на экране. Сами окна лежат в отдельных файлах, общие детали в `kit`.

use bevy::prelude::*;
use bevy_egui::{EguiContexts, egui};
use egui::{Align2, Color32, RichText, Stroke};

use crate::kit::GOLD;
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
            crate::region_panel::draw(ctx, game);
            crate::dock::draw(ctx, game);
            crate::war_panel::draw(ctx, game);
            crate::news::draw(ctx, game);
            crate::newspaper::draw(ctx, game);
            crate::map_tip::draw(ctx, game);
        }
    }
    if let Some((text, _)) = &game.toast {
        egui::Area::new("toast".into())
            .order(egui::Order::Foreground) // поверх окон, иначе сообщение не видно
            .anchor(Align2::CENTER_BOTTOM, [0.0, -150.0])
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(Color32::from_rgb(58, 48, 26))
                    .stroke(Stroke::new(2.0, GOLD))
                    .inner_margin(8.0)
                    .show(ui, |ui| {
                        let text = RichText::new(text).color(Color32::WHITE).size(15.0);
                        ui.add(egui::Label::new(text).extend());
                    });
            });
    }
    Ok(())
}
