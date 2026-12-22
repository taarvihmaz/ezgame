//! Вкладка «Стройка»: очередь гражданских заводов.

use bevy_egui::egui;
use egui::RichText;
use sim::{Construction, MAX_FACTORIES_PER_PROJECT, World};

use crate::Game;
use crate::kit::{GOLD, bar};

/// Где идёт стройка: область, а для укреплений ещё и провинция.
fn build_place(world: &World, b: &Construction) -> String {
    let area = &world.map.area_of(b.province).name;
    if b.kind.for_province() {
        format!("{area}, {}", world.map.province_title(b.province))
    } else {
        area.clone() // в имени уже бывает слово «область» или «бановина»
    }
}

pub fn content(ui: &mut egui::Ui, game: &mut Game) {
    let Some(me) = game.world.player else { return };
    let mut cancel = None;
    let mut up = None;
    let world = &game.world;
    let country = &world.countries[me];
    let total = world.civilian_factories(me);
    let mut free = world.construction_factories(me);
    ui.label(format!(
                "Гражданских заводов {total:.0}. Строят {free}, остальные делают товары для населения ({:.0}%).",
                country.mode.consumer_share() * 100.0
            ));
    ui.label(RichText::new("Кликните провинцию, чтобы добавить стройку.").color(GOLD));
    ui.label(
                RichText::new(format!(
                    "Одну стройку ведут не больше {MAX_FACTORIES_PER_PROJECT} заводов, верхние в очереди первыми."
                ))
                .weak(),
            );
    ui.separator();
    if country.queue.is_empty() {
        ui.label("Очередь пуста.");
    }
    let speed = country.mode.construction_speed();
    egui::ScrollArea::vertical().max_height(230.0).show(ui, |ui| {
                for (i, b) in country.queue.iter().enumerate() {
                    // заводы раздаются по очереди так же, как это делает мир каждый день
                    let workers = free.min(MAX_FACTORIES_PER_PROJECT);
                    free -= workers;
                    let cost = world.build_cost(b.kind, b.province);
                    let left = (cost - b.progress).max(0.0);
                    let status = if workers == 0 {
                        "ждёт свободных заводов".to_string()
                    } else {
                        let days = (left / (workers as f32 * speed)).ceil();
                        format!("заводов: {workers}, ещё {days:.0} дн.")
                    };
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(format!("{}. {}", i + 1, b.kind.name())).strong());
                        ui.label(build_place(world, b));
                    });
                    ui.horizontal(|ui| {
                        let done = b.progress / cost;
                        bar(ui, done, format!("{:.0}%, {status}", done * 100.0));
                        ui.label(RichText::new(format!("цена {cost:.0}")).weak()).on_hover_text(
                            "Сколько дней работы одного завода нужно на стройку. В горах и болотах дороже, с хорошими дорогами дешевле.",
                        );
                        if i > 0 && ui.small_button("выше").on_hover_text("Поднять в очереди").clicked() {
                            up = Some(i);
                        }
                        if ui.small_button("отменить").clicked() {
                            cancel = Some(i);
                        }
                    });
                }
            });
    if let Some(i) = up {
        game.world.move_build_up(me, i);
    }
    if let Some(i) = cancel {
        game.world.cancel_build(me, i);
    }
}
