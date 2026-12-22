//! Вкладка «Страна»: главные числа, курс экономики, война и мир.

use bevy_egui::egui;
use egui::{Color32, RichText};
use sim::{CountryId, EconomyMode, Resource, World};

use crate::Game;
use crate::kit::{GOLD, RED, country_chip};

/// Что игрок нажал на странице страны.
enum CountryAction {
    SetMode(EconomyMode),
    DeclareWar,
    OfferPeace,
}

pub fn content(ui: &mut egui::Ui, game: &mut Game, c: CountryId) {
    let Some(me) = game.world.player else { return };
    let mut action: Option<CountryAction> = None;
    let world = &game.world;
    let country = &world.countries[c];
    ui.horizontal(|ui| {
        country_chip(ui, world, c);
        ui.label(format!("Правитель: {}", country.leader));
    });
    if !country.alive {
        ui.label(RichText::new("Страна капитулировала.").color(RED));
        return;
    }
    country_facts(ui, world, c);
    let enemies = world.enemies(c);
    if enemies.is_empty() {
        ui.label("Ни с кем не воюет.");
    } else {
        let names: Vec<&str> = enemies
            .iter()
            .map(|&e| world.countries[e].name.as_str())
            .collect();
        ui.label(RichText::new(format!("Воюет с: {}", names.join(", "))).color(RED));
    }
    ui.separator();
    if c == me {
        action = economy_choice(ui, world, me).map(CountryAction::SetMode);
    } else if world.at_war(me, c) {
        // второй щелчок двойного попадает уже в эту кнопку: его не считаем
        let button = ui.button("Предложить белый мир");
        if button.clicked() && !button.double_clicked() {
            action = Some(CountryAction::OfferPeace);
        }
    } else if world.countries[me].alive {
        let neighbor = world.neighbor_countries(me).contains(&c);
        let why = "Общей границы нет: воевать можно только с соседями.";
        let text = RichText::new("Объявить войну").color(Color32::from_rgb(255, 120, 100));
        let button = ui
            .add_enabled(neighbor, egui::Button::new(text))
            .on_disabled_hover_text(why);
        if button.clicked() && !button.double_clicked() {
            action = Some(CountryAction::DeclareWar);
        }
        if !neighbor {
            ui.label(RichText::new(why).weak());
        }
    }
    match action {
        Some(CountryAction::SetMode(mode)) => game.world.set_mode(me, mode),
        Some(CountryAction::DeclareWar) => {
            match game.world.declare_war(me, c) {
                Ok(()) => game.toast(format!("Война: {}", game.world.countries[c].name)),
                Err(e) => game.toast(e),
            }
            game.dirty = true;
        }
        Some(CountryAction::OfferPeace) => {
            if game.world.offer_peace(me, c) {
                game.toast("Мир заключён");
                game.dirty = true;
            } else {
                game.toast("Противник отказался от мира");
            }
        }
        None => {}
    }
}

/// Главные числа страны: земля, люди, заводы, армия, ресурсы.
fn country_facts(ui: &mut egui::Ui, world: &World, c: CountryId) {
    let country = &world.countries[c];
    let capital = match &world.map.provinces[country.capital].city {
        Some(city) => city,
        None => &world.map.area_of(country.capital).name,
    };
    egui::Grid::new("country_facts")
        .num_columns(2)
        .spacing([12.0, 4.0])
        .show(ui, |ui| {
            let mut row = |name: &str, value: String| {
                ui.label(RichText::new(name).weak());
                ui.label(value);
                ui.end_row();
            };
            row("Столица", capital.clone());
            row(
                "Земля",
                format!(
                    "областей: {}, провинций: {}",
                    world.area_count(c),
                    world.province_count(c)
                ),
            );
            row("Население", format!("{:.1} млн", world.population(c)));
            row(
                "Заводы",
                format!(
                    "гражданских {:.0}, военных {:.0}",
                    world.civilian_factories(c),
                    world.military_factories(c)
                ),
            );
            row(
                "Армия",
                format!(
                    "дивизий {:.0}, из них танковых {:.0}",
                    country.army(),
                    country.armor
                ),
            );
            row("Живая сила", format!("{:.0} тыс.", country.manpower));
            row("Экономика", country.mode.name().to_lowercase());
        });
    ui.separator();
    ui.label(
        RichText::new("Ресурсы страны (добыча)")
            .strong()
            .color(GOLD),
    );
    egui::Grid::new("country_resources")
        .num_columns(4)
        .spacing([12.0, 4.0])
        .show(ui, |ui| {
            for (i, r) in Resource::ALL.into_iter().enumerate() {
                let total: u32 = world
                    .areas
                    .iter()
                    .filter(|a| a.controller == c)
                    .map(|a| a.resources[i] as u32)
                    .sum();
                ui.label(RichText::new(r.name()).weak());
                ui.label(total.to_string());
                if i % 2 == 1 {
                    ui.end_row();
                }
            }
        });
    ui.separator();
}

/// Выбор курса экономики своей страны. Возвращает курс, который выбрал игрок.
fn economy_choice(ui: &mut egui::Ui, world: &World, me: CountryId) -> Option<EconomyMode> {
    let country = &world.countries[me];
    let mut chosen = None;
    ui.label(RichText::new("Курс экономики").strong().color(GOLD));
    if let Some((target, days)) = country.mode_target {
        ui.label(format!("Переход: {} (ещё {days} дн.)", target.name()));
    }
    for m in EconomyMode::ALL {
        let effect = format!(
            "техника ×{:.2}, стройка ×{:.2}, призыв {:.1}% в год",
            m.military_output(),
            m.construction_speed(),
            m.manpower_per_year() * 100.0
        );
        if ui.radio(country.mode == m, m.name()).clicked() {
            chosen = Some(m);
        }
        ui.label(RichText::new(effect).weak().size(11.5));
    }
    ui.label(RichText::new("Повышение идёт 45 дней, понижение 15.").weak());
    chosen
}
