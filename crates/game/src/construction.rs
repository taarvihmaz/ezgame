//! Вкладка «Стройка»: очередь гражданских заводов.

use bevy_egui::egui;
use egui::{Align, Color32, Layout, RichText, Ui};
use sim::{
    BuildKind, Construction, Country, CountryId, Date, EconomyMode, MAX_FACTORIES_PER_PROJECT,
    MAX_INFRASTRUCTURE, ProvinceId, World,
};

use crate::Game;
use crate::icons::{self, Icon};
use crate::kit::{
    self, BIG, CARD, CIVILIAN, EMPTY, FORT, GOLD, LINE, MILITARY, PixelButton, QUEUED, RED, SMALL,
    plural,
};

/// Дальше этого срока вперёд не считаем.
const HORIZON: u32 = 3650;

const HOW_TO_ADD: &str = "Щёлкните свою область на карте и выберите, что построить.";

/// Прогноз для одной стройки, в днях от сегодня.
#[derive(Clone, Default)]
struct Forecast {
    /// Сколько заводов получит в ближайший день.
    workers: u32,
    start: Option<u32>,
    finish: Option<u32>,
}

enum Action {
    Up(usize),
    Top(usize),
    Cancel(usize),
    Select(ProvinceId),
}

/// Режим экономики через `day` дней с учётом начатого перехода.
pub fn mode_on(country: &Country, day: u32) -> EconomyMode {
    match country.mode_target {
        Some((mode, left)) if day >= left => mode,
        _ => country.mode,
    }
}

pub fn date_after(date: Date, days: u32) -> Date {
    (0..days).fold(date, |d, _| d.next())
}

/// Проживает очередь вперёд так же, как World::step_day: заводы раздаются сверху вниз,
/// освободившиеся сразу переходят к следующим, а готовые стройки помогают остальным.
fn forecast(world: &World, c: CountryId) -> Vec<Forecast> {
    let country = &world.countries[c];
    let queue = &country.queue;
    let area_of = |b: &Construction| world.map.provinces[b.province].area;
    let mut out = vec![Forecast::default(); queue.len()];
    let mut done: Vec<f32> = queue.iter().map(|b| b.progress).collect();
    let mut costs: Vec<f32> = queue
        .iter()
        .map(|b| world.build_cost(b.kind, b.province))
        .collect();
    let mut roads: Vec<u32> = queue
        .iter()
        .map(|b| world.areas[area_of(b)].infrastructure)
        .collect();
    let mut civilian = world.civilian_factories(c);
    for day in 1..=HORIZON {
        if out.iter().all(|f| f.finish.is_some()) {
            break;
        }
        let mode = mode_on(country, day);
        let mut free = (civilian * (1.0 - mode.consumer_share())).floor() as u32;
        let mut finished = Vec::new();
        for (i, f) in out.iter_mut().enumerate() {
            if f.finish.is_some() {
                continue;
            }
            let n = free.min(MAX_FACTORIES_PER_PROJECT);
            free -= n;
            if day == 1 {
                f.workers = n;
            }
            if n > 0 {
                f.start.get_or_insert(day);
            }
            done[i] += n as f32 * mode.construction_speed();
            if done[i] >= costs[i] {
                f.finish = Some(day);
                finished.push(i);
            }
        }
        for i in finished {
            match queue[i].kind {
                BuildKind::CivilianFactory => civilian += 1.0,
                BuildKind::Infrastructure => {
                    // новые дороги удешевляют остальные стройки области (см. build_cost)
                    let price = |level: u32| 0.7 + 0.1 * level as f32;
                    for j in 0..queue.len() {
                        if area_of(&queue[j]) == area_of(&queue[i]) && roads[j] < MAX_INFRASTRUCTURE
                        {
                            costs[j] *= price(roads[j]) / price(roads[j] + 1);
                            roads[j] += 1;
                        }
                    }
                }
                _ => {}
            }
        }
    }
    out
}

/// Где идёт стройка: область, а для укреплений провинция.
fn build_place(world: &World, b: &Construction) -> String {
    if b.kind.for_province() {
        kit::short_name(world, b.province)
    } else {
        world.map.area_of(b.province).name.clone() // в имени уже бывает слово «область»
    }
}

/// Значок и цвет полосы для вида постройки.
fn look(kind: BuildKind) -> (Icon, Color32) {
    match kind {
        BuildKind::CivilianFactory => (Icon::Civilian, CIVILIAN),
        BuildKind::MilitaryFactory => (Icon::Military, MILITARY),
        BuildKind::Infrastructure => (Icon::Road, QUEUED),
        BuildKind::Fort => (Icon::Fort, FORT),
    }
}

pub fn content(ui: &mut Ui, game: &mut Game) {
    let Some(me) = game.world.player else { return };
    let world = &game.world;
    let queue = &world.countries[me].queue;
    let plan = forecast(world, me);
    let busy: u32 = plan.iter().map(|f| f.workers).sum();
    summary(ui, world, me, busy);
    ui.add_space(4.0);
    if queue.is_empty() {
        ui.label(format!("Очередь пуста. {HOW_TO_ADD}"));
        ui.add_space(4.0);
        return;
    }
    let mut action = None;
    for (i, (b, f)) in queue.iter().zip(&plan).enumerate() {
        kit::pixel_box(ui, CARD, LINE, 7, |ui| {
            ui.set_width(ui.available_width());
            job(ui, world, me, i, b, f, &mut action);
        });
    }
    match action {
        Some(Action::Up(i)) => game.world.move_build_up(me, i),
        Some(Action::Top(i)) => (1..=i).rev().for_each(|k| game.world.move_build_up(me, k)),
        Some(Action::Cancel(i)) => game.world.cancel_build(me, i),
        Some(Action::Select(p)) => {
            game.selected = Some(p);
            game.dirty = true;
        }
        None => {}
    }
}

/// Сколько заводов строит и сколько простаивает.
fn summary(ui: &mut Ui, world: &World, me: CountryId, busy: u32) {
    let mode = world.countries[me].mode;
    let builders = world.construction_factories(me);
    let free = builders.saturating_sub(busy);
    let details = format!(
        "Строят {busy} из {builders} заводов.\nВсего гражданских заводов {:.0}, часть из них \
         делает товары для населения ({:.0}%, зависит от курса экономики).\nОдну стройку ведут \
         не больше {MAX_FACTORIES_PER_PROJECT} заводов, верхние в очереди получают их первыми.",
        world.civilian_factories(me),
        mode.consumer_share() * 100.0
    );
    ui.horizontal(|ui| {
        icons::show(ui, Icon::Civilian).on_hover_text(&details);
        ui.label(RichText::new(format!("{busy} / {builders}")).size(BIG))
            .on_hover_text(&details);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let (text, hover) = if builders == 0 {
                (RichText::new("строить некому").color(RED), details.clone())
            } else if free > 0 {
                let text = format!("свободно {free}");
                let hover = format!("Эти заводы простаивают. {HOW_TO_ADD}");
                (RichText::new(text).color(GOLD), hover)
            } else {
                let hover = "Новые стройки подождут, пока закончатся верхние.";
                (RichText::new("все заняты").weak(), hover.into())
            };
            ui.label(text).on_hover_text(hover);
        });
    });
    kit::factory_strip(ui, busy, free, CIVILIAN).on_hover_text(details);
}

/// Одна стройка: что и когда, где и сколькими заводами, полоса.
fn job(
    ui: &mut Ui,
    world: &World,
    me: CountryId,
    i: usize,
    b: &Construction,
    f: &Forecast,
    action: &mut Option<Action>,
) {
    let cost = world.build_cost(b.kind, b.province);
    let part = (b.progress / cost).clamp(0.0, 1.0);
    let len = world.countries[me].queue.len();
    // длина очереди в номере: после готовой стройки строки сдвигаются, и вопрос сбрасывается
    let id = egui::Id::new(("cancel", i, len, b.kind.name(), b.province));
    let asking = kit::confirming(ui, id);
    let (icon, color) = look(b.kind);
    let about = format!(
        "{}. Готово {:.0} из {cost:.0} заводо-дней ({:.0}%).\nВ горах и болотах строить \
         дороже, с хорошими дорогами дешевле.",
        b.kind.name(),
        b.progress,
        part * 100.0
    );
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        icons::show(ui, icon).on_hover_text(&about);
        if !asking {
            ui.label(b.kind.name()).on_hover_text(&about);
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let hover = "Отменить стройку: сделанная работа пропадёт";
            if kit::cross_button(ui, id, "Отменить?", hover) {
                *action = Some(Action::Cancel(i));
            }
            if asking {
                return;
            }
            let up = ui
                .add_enabled(i > 0, PixelButton::new("").icon(Icon::Up))
                .on_hover_text("Выше в очереди. С клавишей Shift сразу на первое место")
                .on_disabled_hover_text("Уже первая в очереди");
            if up.clicked() {
                let top = ui.input(|i| i.modifiers.shift);
                *action = Some(if top { Action::Top(i) } else { Action::Up(i) });
            }
            time_left(ui, world.date, f);
        });
    });
    ui.horizontal(|ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let text = match (f.workers, f.start) {
                (0, Some(day)) => format!("начнут через {} дн.", day - 1),
                (0, None) => "нет заводов".into(),
                (n, _) => format!("{n} {}", plural(n, "завод", "завода", "заводов")),
            };
            ui.label(RichText::new(text).weak().size(SMALL))
            .on_hover_text(format!(
                "Сколько заводов работает на этой стройке (не больше {MAX_FACTORIES_PER_PROJECT})"
            ));
            // место занимает остаток строки, длинное название обрезается многоточием
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                let place = RichText::new(build_place(world, b))
                    .size(SMALL)
                    .color(CIVILIAN);
                let place = egui::Label::new(place)
                    .truncate()
                    .sense(egui::Sense::click());
                let hover = format!("{}. Показать на карте", world.map.area_of(b.province).name);
                let place = ui
                    .add(place)
                    .on_hover_text(hover)
                    .on_hover_cursor(egui::CursorIcon::PointingHand);
                if place.clicked() {
                    *action = Some(Action::Select(b.province));
                }
            });
        });
    });
    let color = if f.workers == 0 {
        color.lerp_to_gamma(EMPTY, 0.5)
    } else {
        color
    };
    kit::thin_bar(ui, part, color).on_hover_text(about);
}

/// Срок стройки справа в первой строке.
fn time_left(ui: &mut Ui, date: Date, f: &Forecast) {
    let ready = f.finish.map(|day| {
        format!(
            "Будет готово через {day} дн.: {}, если очередь не менять",
            date_after(date, day).text()
        )
    });
    let text = match f.finish {
        _ if f.workers == 0 => RichText::new("ждёт").weak(),
        Some(day) => RichText::new(format!("{day} дн.")),
        None => RichText::new("> 10 лет").weak(),
    };
    ui.label(text)
        .on_hover_text(ready.unwrap_or_else(|| "Готово будет больше чем через 10 лет".into()));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Сроки в окне совпадают с тем, что потом происходит в мире.
    #[test]
    fn forecast_matches_world() {
        let mut world = World::new_1936(1936);
        let me = world.country_by_code("GER").unwrap();
        world.player = Some(me);
        world.set_mode(me, EconomyMode::Partial);
        let sites: Vec<ProvinceId> = (0..world.areas.len())
            .filter(|&a| world.areas[a].controller == me)
            .map(|a| world.map.areas[a].seat)
            .collect();
        for &p in sites.iter().take(5) {
            let _ = world.queue_build(me, BuildKind::Infrastructure, p);
            let _ = world.queue_build(me, BuildKind::CivilianFactory, p);
            let _ = world.queue_build(me, BuildKind::Fort, p);
        }
        let plan = forecast(&world, me);
        assert!(plan.len() > 10);
        let mut expected: Vec<u32> = plan.iter().map(|f| f.finish.unwrap()).collect();
        expected.sort();
        let mut real = Vec::new();
        for day in 1..=*expected.last().unwrap() {
            let before = world.countries[me].queue.len();
            world.step_day();
            let after = world.countries[me].queue.len();
            real.extend(std::iter::repeat_n(day, before - after));
        }
        assert_eq!(expected, real);
    }
}
