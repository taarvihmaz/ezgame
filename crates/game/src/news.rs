//! Новости и легенда карты в левом нижнем углу.

use bevy_egui::egui;
use egui::{Align2, Color32, RichText, Vec2};
use sim::{MAX_INFRASTRUCTURE, Terrain};

use crate::kit::{EDGE, GOLD, color32};
use crate::map_paint::{industry_color, infrastructure_color, resource_color, terrain_color};
use crate::{Game, MapMode};

/// Новости в левом нижнем углу, над ними легенда карты.
pub fn draw(ctx: &egui::Context, game: &mut Game) {
    egui::Area::new("news".into())
        .anchor(Align2::LEFT_BOTTOM, [EDGE, -EDGE])
        .show(ctx, |ui| {
            let frame = egui::Frame::new()
                .fill(Color32::from_rgb(20, 22, 28))
                .inner_margin(8.0);
            if !matches!(game.map_mode, MapMode::Political | MapMode::Areas) {
                frame.show(ui, |ui| legend(ui, game));
            }
            frame.show(ui, |ui| {
                ui.set_max_width(560.0); // новость влезает в строку и не лезет на страницу страны
                ui.label(RichText::new("Новости").strong().color(GOLD));
                for n in game.world.news.iter().rev().take(5) {
                    ui.label(RichText::new(format!("{}: {}", n.date.text(), n.text)).size(12.5));
                }
            });
        });
}

/// Квадрат цвета в легенде карты.
fn swatch(ui: &mut egui::Ui, color: [u8; 3]) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(12.0), egui::Sense::hover());
    ui.painter().rect_filled(rect, 0.0, color32(color));
}

/// Полоса цветов от `from` до `to` с подписями по краям.
fn color_scale(ui: &mut egui::Ui, from: &str, colors: impl Iterator<Item = [u8; 3]>, to: &str) {
    ui.horizontal(|ui| {
        ui.label(from);
        ui.spacing_mut().item_spacing.x = 0.0;
        for color in colors {
            swatch(ui, color);
        }
        ui.add_space(8.0);
        ui.label(to);
    });
}

/// Что значат цвета карты в нынешнем режиме.
fn legend(ui: &mut egui::Ui, game: &Game) {
    let title = |ui: &mut egui::Ui, text: String| {
        ui.label(RichText::new(text).strong().color(GOLD));
    };
    match game.map_mode {
        MapMode::Political | MapMode::Areas => {}
        MapMode::Terrain => {
            title(ui, "Рельеф".into());
            ui.horizontal(|ui| {
                for t in Terrain::ALL {
                    swatch(ui, terrain_color(t));
                    ui.label(t.name());
                }
            });
        }
        MapMode::Industry => {
            title(ui, "Заводы в области".into());
            color_scale(ui, "0", (0..=12).map(industry_color), "12 и больше");
        }
        MapMode::Resources => {
            title(ui, format!("Добыча: {}", game.resource.name()));
            let colors = (0..=10).map(|n| resource_color(game.resource, n));
            color_scale(ui, "нет", colors, "10");
        }
        MapMode::Infrastructure => {
            title(ui, "Дороги и порты области".into());
            let colors = (0..=MAX_INFRASTRUCTURE).map(infrastructure_color);
            color_scale(ui, "0", colors, &MAX_INFRASTRUCTURE.to_string());
        }
    }
}
