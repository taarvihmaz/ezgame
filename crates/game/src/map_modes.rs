//! Режимы карты и легенда в правом нижнем углу.

use bevy_egui::egui;
use egui::{Align2, Color32, RichText, Sense, Stroke, StrokeKind, Ui, Vec2};
use sim::{MAX_INFRASTRUCTURE, Resource, Terrain};

use crate::icons::Icon;
use crate::kit::{self, EDGE, GOLD, INK, PixelButton, SMALL, color32};
use crate::map_paint::{industry_color, infrastructure_color, resource_color, terrain_color};
use crate::{Game, MapMode};

/// Имя окна для egui: по нему новости узнают, где окно начинается.
pub const WINDOW: &str = "map_modes";
/// Ширина содержимого всех окон справа.
pub const WIDTH: f32 = 250.0;
/// Промежуток между кнопками.
const GAP: f32 = 4.0;

pub fn draw(ctx: &egui::Context, game: &mut Game) {
    let before = (game.map_mode, game.resource);
    let corner = Vec2::splat(-EDGE);
    kit::panel(ctx, WINDOW, Align2::RIGHT_BOTTOM, corner, |ui| {
        ui.set_width(WIDTH);
        ui.spacing_mut().item_spacing = Vec2::splat(GAP);
        if !matches!(game.map_mode, MapMode::Political | MapMode::Areas) {
            legend(ui, game);
            ui.add_space(2.0);
        }
        if game.map_mode == MapMode::Resources {
            ui.horizontal(|ui| {
                for r in Resource::ALL {
                    let tip = format!("Где добывают: {}", r.name());
                    let on = game.resource == r;
                    if button(ui, resource_icon(r), on, Resource::ALL.len(), &tip) {
                        game.resource = r;
                    }
                }
            });
        }
        ui.horizontal(|ui| {
            for m in MapMode::ALL {
                let on = game.map_mode == m;
                if button(ui, mode_icon(m), on, MapMode::ALL.len(), mode_tip(m)) {
                    game.map_mode = m;
                }
            }
        });
    });
    if before != (game.map_mode, game.resource) {
        game.dirty = true;
    }
}

/// Кнопка-значок в ряду из `count` кнопок на всю ширину окна.
fn button(ui: &mut Ui, icon: Icon, on: bool, count: usize, tip: &str) -> bool {
    let width = ((WIDTH + GAP) / count as f32 - GAP).floor();
    let button = PixelButton::new("").icon(icon).on(on);
    ui.add(button.min_size([width, 32.0]))
        .on_hover_text(tip)
        .clicked()
}

fn mode_icon(mode: MapMode) -> Icon {
    match mode {
        MapMode::Political => Icon::Political,
        MapMode::Areas => Icon::Areas,
        MapMode::Terrain => Icon::Terrain,
        MapMode::Industry => Icon::Civilian,
        MapMode::Resources => Icon::Coal,
        MapMode::Infrastructure => Icon::Road,
    }
}

fn mode_tip(mode: MapMode) -> &'static str {
    match mode {
        MapMode::Political => "Карта стран: кто чем владеет",
        MapMode::Areas => "Карта областей: границы каждой области",
        MapMode::Terrain => "Карта рельефа: леса, горы, болота",
        MapMode::Industry => "Карта промышленности: сколько заводов в области",
        MapMode::Resources => "Карта ресурсов: где что добывают",
        MapMode::Infrastructure => "Карта инфраструктуры: дороги и порты",
    }
}

fn resource_icon(resource: Resource) -> Icon {
    match resource {
        Resource::Coal => Icon::Coal,
        Resource::Iron => Icon::Iron,
        Resource::Oil => Icon::Oil,
        Resource::Rare => Icon::Rare,
        Resource::Grain => Icon::Grain,
    }
}

/// Квадрат цвета в легенде.
fn swatch(ui: &mut Ui, color: [u8; 3]) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(12.0), Sense::hover());
    ui.painter().rect_filled(rect, 0.0, color32(color));
    ui.painter()
        .rect_stroke(rect, 0.0, Stroke::new(1.0, INK), StrokeKind::Inside);
}

/// Название карты и полоса цветов от `from` до `to` во всю ширину.
fn color_scale(ui: &mut Ui, title: &str, from: &str, colors: Vec<[u8; 3]>, to: &str) {
    ui.label(RichText::new(title).color(GOLD));
    ui.horizontal(|ui| {
        let small = |text: &str| RichText::new(text).size(SMALL);
        let font = egui::FontId::proportional(SMALL);
        let end = ui
            .painter()
            .layout_no_wrap(to.to_owned(), font, Color32::PLACEHOLDER);
        ui.label(small(from));
        let width = ui.available_width() - end.size().x - GAP;
        let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 12.0), Sense::hover());
        let step = width / colors.len() as f32;
        for (i, &color) in colors.iter().enumerate() {
            let mut part = rect;
            part.min.x = (rect.left() + i as f32 * step).round();
            part.max.x = (rect.left() + (i + 1) as f32 * step).round();
            ui.painter().rect_filled(part, 0.0, color32(color));
        }
        ui.painter()
            .rect_stroke(rect, 0.0, Stroke::new(1.0, INK), StrokeKind::Inside);
        ui.label(small(to));
    });
}

/// Что значат цвета карты в нынешнем режиме.
fn legend(ui: &mut Ui, game: &Game) {
    match game.map_mode {
        MapMode::Political | MapMode::Areas => {}
        MapMode::Terrain => {
            const COLUMNS: usize = 3;
            egui::Grid::new("terrain legend")
                .min_col_width((WIDTH - 2.0 * GAP) / COLUMNS as f32)
                .spacing([GAP, 0.0])
                .show(ui, |ui| {
                    for (i, t) in Terrain::ALL.into_iter().enumerate() {
                        ui.horizontal(|ui| {
                            swatch(ui, terrain_color(t));
                            ui.label(RichText::new(t.name()).size(SMALL));
                        });
                        if i % COLUMNS == COLUMNS - 1 {
                            ui.end_row();
                        }
                    }
                });
        }
        MapMode::Industry => {
            let colors = (0..=12).map(industry_color).collect();
            color_scale(ui, "Заводы в области", "0", colors, "12+");
        }
        MapMode::Resources => {
            let title = format!("Добыча: {}", game.resource.name());
            let colors = (0..=10).map(|n| resource_color(game.resource, n));
            color_scale(ui, &title, "нет", colors.collect(), "10");
        }
        MapMode::Infrastructure => {
            let colors = (0..=MAX_INFRASTRUCTURE).map(infrastructure_color);
            let most = MAX_INFRASTRUCTURE.to_string();
            color_scale(ui, "Дороги и порты области", "0", colors.collect(), &most);
        }
    }
}
