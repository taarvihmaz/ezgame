//! Окно «Война» внизу справа: враги, доля сил в наступлении, приказы.

use bevy_egui::egui;
use egui::{Align2, RichText};
use sim::{Climate, CountryId, World};

use crate::Game;
use crate::kit::{GOLD, NO_OFFENSIVE, RED, country_chip};

/// Сколько областей и провинций страны `owner` держит страна `holder`.
fn taken(world: &World, owner: CountryId, holder: CountryId) -> (usize, usize) {
    let areas = world
        .areas
        .iter()
        .filter(|a| a.owner == owner && a.controller == holder)
        .count();
    let provinces = (0..world.provinces.len())
        .filter(|&p| world.provinces[p].controller == holder && world.owner_of(p) == owner)
        .count();
    (areas, provinces)
}

/// Враг: его армия и кто чью землю занял.
fn enemy_row(ui: &mut egui::Ui, world: &World, me: CountryId, e: CountryId) {
    let enemy = &world.countries[e];
    ui.horizontal(|ui| {
        country_chip(ui, world, e);
        ui.label(RichText::new(&enemy.name).strong());
        ui.label(format!("дивизий: {:.0}", enemy.army()));
    });
    let (areas, provinces) = taken(world, e, me);
    ui.label(format!(
        "Мы заняли: областей {areas}, провинций {provinces}"
    ));
    let (areas, provinces) = taken(world, me, e);
    ui.label(format!(
        "Заняли у нас: областей {areas}, провинций {provinces}"
    ));
}

/// Самая плохая погода во вражеских провинциях, до которых мы можем дотянуться.
fn front_weather(world: &World, me: CountryId, enemies: &[CountryId]) -> Option<Climate> {
    (0..world.provinces.len())
        .filter(|&p| enemies.contains(&world.provinces[p].controller))
        .filter(|&p| {
            let mut around = world.map.neighbors(p);
            around.any(|(n, _)| world.provinces[n].controller == me)
        })
        .map(|p| Climate::at(&world.map, p, world.date))
        .filter(|climate| climate.name.is_some())
        .min_by(|a, b| a.speed.total_cmp(&b.speed))
}

/// Имя окна для egui: по нему панель области узнаёт, где окно начинается.
pub const WINDOW: &str = "war";

/// Внизу справа: панель области растёт только до верха этого окна.
pub fn draw(ctx: &egui::Context, game: &mut Game) {
    let Some(me) = game.world.player else { return };
    let enemies = game.world.enemies(me);
    if enemies.is_empty() || !game.world.countries[me].alive {
        return;
    }
    let mut offensive = None;
    let mut cancel_order = None;
    let mut select = None;
    egui::Window::new("Война")
        .id(egui::Id::new(WINDOW))
        .anchor(Align2::RIGHT_BOTTOM, [-10.0, -10.0])
        .resizable(false)
        .collapsible(true)
        .default_width(300.0)
        .show(ctx, |ui| {
            let world = &game.world;
            let country = &world.countries[me];
            egui::ScrollArea::vertical()
                .id_salt("enemies")
                .max_height(140.0)
                .show(ui, |ui| {
                    for &e in &enemies {
                        enemy_row(ui, world, me, e);
                    }
                });
            ui.separator();
            if let Some(climate) = front_weather(world, me, &enemies) {
                let mut text = format!(
                    "Погода на фронте: {}. Наступление медленнее на {:.0}%",
                    climate.name.unwrap_or_default(),
                    (1.0 - climate.speed) * 100.0
                );
                if climate.losses > 1.0 {
                    text += &format!(", потери больше на {:.0}%", (climate.losses - 1.0) * 100.0);
                }
                ui.label(RichText::new(text + ".").color(RED));
            }
            ui.label("Доля сил в наступлении:");
            let mut share = country.offensive * 100.0;
            let slider = egui::Slider::new(&mut share, 0.0..=100.0)
                .suffix("%")
                .fixed_decimals(0);
            if ui.add(slider).changed() {
                offensive = Some(share / 100.0);
            }
            let battles = &world.battles;
            let mine = battles.iter().filter(|b| b.attacker == me).count();
            let theirs = battles
                .iter()
                .filter(|b| world.provinces[b.target].controller == me)
                .count();
            ui.label(format!(
                "Наши удары: {mine}, удары врага: {theirs}. Остальные войска держат границу."
            ));
            ui.separator();
            ui.label(RichText::new("Приказы атаковать").strong().color(GOLD));
            if country.attack_orders.is_empty() {
                ui.label(RichText::new("Приказов нет: войска сами выбирают, где легче.").weak());
            } else if country.offensive < 0.01 {
                ui.label(RichText::new(NO_OFFENSIVE).color(RED));
            }
            egui::ScrollArea::vertical()
                .max_height(110.0)
                .show(ui, |ui| {
                    for &p in &country.attack_orders {
                        ui.horizontal(|ui| {
                            if ui.small_button("отменить").clicked() {
                                cancel_order = Some(p);
                            }
                            let place = format!(
                                "{}, {}",
                                world.map.area_of(p).name,
                                world.map.province_title(p)
                            );
                            if ui.link(place).on_hover_text("Показать на карте").clicked()
                            {
                                select = Some(p);
                            }
                            let battle = battles.iter().find(|b| b.attacker == me && b.target == p);
                            ui.label(match battle {
                                Some(b) => {
                                    let done = b.progress + b.rate * game.day_fraction();
                                    format!("{:.0}%", done.min(1.0) * 100.0)
                                }
                                None => "ждёт".to_string(),
                            });
                        });
                    }
                });
        });
    if let Some(share) = offensive {
        game.world.set_offensive(me, share);
    }
    if let Some(p) = cancel_order {
        if let Err(e) = game.world.toggle_attack_order(me, p) {
            game.toast(e);
        }
        game.dirty = true;
    }
    if let Some(p) = select {
        game.selected = Some(p);
        game.dirty = true;
    }
}
