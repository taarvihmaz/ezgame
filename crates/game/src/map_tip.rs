//! Подсказка о месте при наведении на карту.

use bevy_egui::egui;
use egui::{Align2, Margin, RichText, Ui, Vec2};
use sim::{MAX_FORT, MAX_INFRASTRUCTURE, ProvinceId, Resource};

use crate::icons;
use crate::kit::{BORDER, GOLD, PANEL, RED, WEAK, pixel_box};
use crate::{Game, MapMode};

pub fn draw(ctx: &egui::Context, game: &Game) {
    let world = &game.world;
    if world.newspaper.is_some() {
        return;
    }
    let (Some(p), Some(mouse)) = (game.hovered, ctx.pointer_hover_pos()) else {
        return;
    };
    // у правого и нижнего края рамка открывается в другую сторону.
    // размер берём с прошлого кадра: текст под курсором почти не меняется
    let screen = ctx.content_rect();
    let id = egui::Id::new("map_tip");
    let size = ctx
        .memory(|m| m.area_rect(id))
        .map_or(Vec2::new(280.0, 70.0), |r| r.size());
    let flip_x =
        mouse.x + 16.0 + size.x > screen.right() - 4.0 && mouse.x - 12.0 - size.x > screen.left();
    let flip_y = mouse.y + 20.0 + size.y > screen.bottom() - 4.0;
    let pivot = match (flip_x, flip_y) {
        (false, false) => Align2::LEFT_TOP,
        (true, false) => Align2::RIGHT_TOP,
        (false, true) => Align2::LEFT_BOTTOM,
        (true, true) => Align2::RIGHT_BOTTOM,
    };
    let shift = Vec2::new(
        if flip_x { -12.0 } else { 16.0 },
        if flip_y { -8.0 } else { 20.0 },
    );
    egui::Area::new(id)
        .order(egui::Order::Tooltip)
        .interactable(false)
        .pivot(pivot)
        .fixed_pos(mouse + shift)
        .show(ctx, |ui| {
            pixel_box(ui, PANEL, BORDER, Margin::symmetric(8, 5), |ui| {
                tip_text(ui, game, p)
            });
        });
}

/// Первая строка: место, вторая: чья земля и войска, дальше только то, что важно здесь и сейчас.
fn tip_text(ui: &mut Ui, game: &Game, p: ProvinceId) {
    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
    ui.spacing_mut().item_spacing = Vec2::new(6.0, 1.0);
    ui.spacing_mut().interact_size.y = 0.0; // строки по высоте текста
    let world = &game.world;
    let def = &world.map.provinces[p];
    let prov = &world.provinces[p];
    let area = &world.areas[def.area];
    ui.horizontal(|ui| {
        let name = &world.map.areas[def.area].name;
        ui.label(name);
        let place = match &def.city {
            Some(city) => format!("город {city}"),
            None => def.terrain.name().to_string(),
        };
        ui.label(RichText::new(place).color(WEAK));
    });
    ui.horizontal(|ui| {
        icons::flag(ui, world, prov.controller, Vec2::new(18.0, 12.0));
        ui.label(&world.countries[prov.controller].name);
        let mut army = format!("дивизий {:.1}", prov.garrison);
        if prov.fort > 0 {
            army += &format!(", укрепления {} из {MAX_FORT}", prov.fort);
        }
        ui.label(RichText::new(army).color(WEAK));
    });
    if world.is_occupied(p) {
        let owner = &world.countries[area.owner].name;
        ui.label(RichText::new(format!("Занято. Законный владелец: {owner}")).color(RED));
    }
    let extra = match game.map_mode {
        MapMode::Resources => {
            let i = Resource::ALL.iter().position(|&r| r == game.resource);
            let amount = area.resources[i.unwrap_or(0)];
            Some(format!("Добыча, {}: {amount} из 10", game.resource.name()))
        }
        MapMode::Infrastructure => Some(format!(
            "Дороги и порты: {} из {MAX_INFRASTRUCTURE}",
            area.infrastructure
        )),
        MapMode::Industry => Some(format!(
            "Заводы: гражданских {}, военных {}",
            area.civilian, area.military
        )),
        _ => None,
    };
    if let Some(text) = extra {
        ui.label(RichText::new(text).color(GOLD));
    }
}
