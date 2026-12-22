//! Подсказка о месте при наведении на карту.

use bevy_egui::egui;
use egui::{Align2, Color32, RichText, Stroke, Ui, Vec2};
use sim::{MAX_FORT, MAX_INFRASTRUCTURE, ProvinceId, Resource};

use crate::kit::{GOLD, RED, country_chip};
use crate::region_panel::WIDTH;
use crate::{Game, MapMode};

pub fn draw(ctx: &egui::Context, game: &Game) {
    let world = &game.world;
    if world.newspaper.is_some() {
        return;
    }
    let (Some(p), Some(mouse)) = (game.hovered, ctx.pointer_hover_pos()) else {
        return;
    };
    // у панели, у правого и нижнего края рамка открывается в другую сторону
    let screen = ctx.content_rect();
    let panel_width = if game.selected.is_some() { WIDTH } else { 0.0 };
    let flip_x = mouse.x > screen.right() - panel_width - 260.0;
    let flip_y = mouse.y > screen.bottom() - 150.0;
    let pivot = match (flip_x, flip_y) {
        (false, false) => Align2::LEFT_TOP,
        (true, false) => Align2::RIGHT_TOP,
        (false, true) => Align2::LEFT_BOTTOM,
        (true, true) => Align2::RIGHT_BOTTOM,
    };
    let shift = Vec2::new(
        if flip_x { -12.0 } else { 16.0 },
        if flip_y { -8.0 } else { 16.0 },
    );
    egui::Area::new("map_tip".into())
        .order(egui::Order::Tooltip)
        .interactable(false)
        .pivot(pivot)
        .fixed_pos(mouse + shift)
        .show(ctx, |ui| {
            egui::Frame::new()
                .fill(Color32::from_rgb(22, 24, 30))
                .stroke(Stroke::new(1.0, Color32::from_rgb(90, 84, 70)))
                .inner_margin(egui::Margin::symmetric(8, 6))
                .show(ui, |ui| tip_text(ui, game, p));
        });
}

fn tip_text(ui: &mut Ui, game: &Game, p: ProvinceId) {
    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
    ui.spacing_mut().item_spacing = Vec2::new(6.0, 2.0);
    let world = &game.world;
    let def = &world.map.provinces[p];
    let prov = &world.provinces[p];
    let area = &world.areas[def.area];
    ui.horizontal(|ui| {
        let name = &world.map.areas[def.area].name;
        ui.label(RichText::new(name).color(GOLD).strong());
        let place = match &def.city {
            Some(city) => format!("город {city}"),
            None => def.terrain.name().to_string(),
        };
        ui.label(place);
    });
    ui.horizontal(|ui| {
        country_chip(ui, world, prov.controller);
        ui.label(&world.countries[prov.controller].name);
    });
    if world.is_occupied(p) {
        let owner = &world.countries[area.owner].name;
        ui.label(RichText::new(format!("Занято, законный владелец: {owner}")).color(RED));
    }
    let mut army = format!("Дивизии: {:.1}", prov.garrison);
    if prov.fort > 0 {
        army += &format!(", укрепления: {} из {MAX_FORT}", prov.fort);
    }
    ui.label(army);
    let extra = match game.map_mode {
        MapMode::Resources => {
            let i = Resource::ALL.iter().position(|&r| r == game.resource);
            let amount = area.resources[i.unwrap_or(0)];
            Some(format!("Добыча, {}: {amount} из 10", game.resource.name()))
        }
        MapMode::Infrastructure => Some(format!(
            "Инфраструктура: {} из {MAX_INFRASTRUCTURE}",
            area.infrastructure
        )),
        MapMode::Industry => Some(format!(
            "Заводы: {} гражд., {} воен.",
            area.civilian, area.military
        )),
        _ => None,
    };
    if let Some(text) = extra {
        ui.label(RichText::new(text).color(GOLD));
    }
}
