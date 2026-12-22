//! Вкладка «Производство»: линии военных заводов.

use bevy_egui::egui;
use egui::{Align, Button, Layout, RichText, Stroke, Ui, Vec2};
use sim::{CountryId, Equipment, MEN_PER_DIVISION, ProductionLine, World};

use crate::Game;
use crate::construction::{date_after, mode_on};
use crate::kit::{self, EMPTY, GOLD, MILITARY, RED, SMALL, plural};

/// На сколько дней вперёд считаем выпуск.
const YEAR: u32 = 365;

/// Прогноз для одной линии на год вперёд.
#[derive(Clone, Default)]
struct Forecast {
    /// Через сколько дней выйдет следующая дивизия.
    next: Option<u32>,
    /// Сколько дивизий выйдет за год.
    year: u32,
}

enum Action {
    Add,
    Remove(usize),
    Factories(usize, u32),
    Kind(usize, Equipment),
}

/// Проживает год вперёд так же, как World::step_day: опыт растёт каждый день, люди
/// приходят первого числа. Второе значение: день, когда линиям впервые не хватит людей.
fn forecast(world: &World, c: CountryId, people_matter: bool) -> (Vec<Forecast>, Option<u32>) {
    let country = &world.countries[c];
    let mut lines = country.lines.clone();
    let mut out = vec![Forecast::default(); lines.len()];
    let mut men = country.manpower;
    let mut short = None;
    let people = world.population(c) * 1000.0;
    let mut date = world.date;
    for day in 1..=YEAR {
        date = date.next();
        let mode = mode_on(country, day);
        for (line, f) in lines.iter_mut().zip(&mut out) {
            if line.factories == 0 {
                continue;
            }
            line.progress += line.factories as f32 * line.efficiency * mode.military_output();
            line.efficiency += (1.0 - line.efficiency) * 0.01;
            let cost = line.kind.cost();
            while line.progress >= cost {
                if people_matter && men < MEN_PER_DIVISION {
                    line.progress = cost;
                    short.get_or_insert(day);
                    break;
                }
                line.progress -= cost;
                men -= MEN_PER_DIVISION;
                f.next.get_or_insert(day);
                f.year += 1;
            }
        }
        if date.day == 1 {
            men += people * mode.manpower_per_year() / 12.0;
        }
    }
    (out, short)
}

pub fn content(ui: &mut Ui, game: &mut Game) {
    let Some(me) = game.world.player else { return };
    let world = &game.world;
    let country = &world.countries[me];
    let free = world.free_military_factories(me);
    let (plan, short) = forecast(world, me, true);
    let (dream, _) = forecast(world, me, false);
    let mut action = None;

    factories_row(ui, world, me, free);
    manpower_row(ui, world, me, short);
    ui.add_space(2.0);
    if add_button(ui, free) {
        action = Some(Action::Add);
    }
    if country.lines.is_empty() {
        ui.add_space(4.0);
        ui.label(RichText::new("Новых дивизий нет: нет ни одной линии").strong());
        ui.label(if world.military_factories(me) < 1.0 {
            "Сначала постройте военный завод: щёлкните свою область на карте."
        } else {
            "Добавьте линию и дайте ей заводы, тогда пойдут новые дивизии."
        });
    }
    for (i, line) in country.lines.iter().enumerate() {
        ui.separator();
        let year = (plan[i].year, dream[i].year);
        line_block(ui, i, country.lines.len(), line, free, &mut action);
        output_rows(ui, line, plan[i].next, year, country.manpower);
    }
    match action {
        Some(Action::Add) => game.world.add_line(me, Equipment::Infantry),
        Some(Action::Remove(i)) => game.world.remove_line(me, i),
        Some(Action::Factories(i, n)) => game.world.set_line_factories(me, i, n),
        Some(Action::Kind(i, k)) => game.world.set_line_kind(me, i, k),
        None => {}
    }
}

// ---------- сводка ----------

fn factories_row(ui: &mut Ui, world: &World, me: CountryId, free: u32) {
    let total = world.military_factories(me).floor() as u32;
    ui.horizontal(|ui| {
        let text = format!(
            "{total} {}",
            plural(total, "военный завод", "военных завода", "военных заводов")
        );
        ui.label(RichText::new(text).strong())
            .on_hover_text("Выпускают новые дивизии. Заводы в занятых областях дают половину.");
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if free > 0 {
                ui.label(
                    RichText::new(format!("свободно {free}"))
                        .color(GOLD)
                        .strong(),
                )
                .on_hover_text("Эти заводы простаивают: отдайте их линии или начните новую.");
            } else if total > 0 {
                ui.label(RichText::new("все заняты").weak())
                    .on_hover_text("Чтобы усилить одну линию, снимите заводы с другой.");
            }
        });
    });
}

fn manpower_row(ui: &mut Ui, world: &World, me: CountryId, short: Option<u32>) {
    let country = &world.countries[me];
    let divisions = (country.manpower / MEN_PER_DIVISION).floor() as u32;
    let monthly = world.population(me) * 1000.0 * country.mode.manpower_per_year() / 12.0;
    let hover = format!(
        "На каждую дивизию уходит {MEN_PER_DIVISION:.0} тыс. человек.\nКаждый месяц приходит \
         ещё {monthly:.0} тыс. Чем военнее курс экономики, тем больше призыв."
    );
    ui.horizontal(|ui| {
        ui.label(format!("Живая сила: {:.0} тыс.", country.manpower))
            .on_hover_text(&hover);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let word = plural(divisions, "дивизию", "дивизии", "дивизий");
            let text = RichText::new(format!("хватит на {divisions} {word}"));
            let text = if divisions == 0 {
                text.color(RED)
            } else {
                text.weak()
            };
            ui.label(text).on_hover_text(&hover);
        });
    });
    // строка есть всегда, чтобы кнопки ниже не прыгали под курсором
    let (text, color) = match short {
        None => (
            format!("Призыв +{monthly:.0} тыс. в месяц, линиям хватает"),
            None,
        ),
        Some(day) if day <= 1 => ("Людей не хватает: линии ждут призыва".into(), Some(RED)),
        Some(day) => (
            format!("Людей хватит на {} дн., дальше линии будут ждать", day - 1),
            Some(if day <= 30 { RED } else { GOLD }),
        ),
    };
    let text = RichText::new(text).size(SMALL);
    let text = color.map_or(text.clone().weak(), |c| text.color(c));
    let hover = match short {
        None => hover,
        Some(day) => format!(
            "При нынешнем выпуске запас кончится {}.\n{hover}\nКурс меняется на вкладке «Страна».",
            date_after(world.date, day).text()
        ),
    };
    ui.label(text).on_hover_text(hover);
}

/// Кнопка новой линии: золотая, когда есть кому работать.
fn add_button(ui: &mut Ui, free: u32) -> bool {
    let size = Vec2::new(ui.available_width(), 22.0);
    if free == 0 {
        let button = Button::new(RichText::new("+ Новая линия").weak()).min_size(size);
        return ui
            .add(button)
            .on_hover_text(
                "Свободных заводов нет: новая линия будет стоять, пока не дадите ей заводы.",
            )
            .clicked();
    }
    let word = plural(free, "завод", "завода", "заводов");
    let text = RichText::new(format!("+ Новая линия: {free} {word}")).color(GOLD);
    ui.add(
        Button::new(text.strong())
            .min_size(size)
            .stroke(Stroke::new(1.0, GOLD)),
    )
    .on_hover_text("Новая линия заберёт все свободные заводы и начнёт выпускать пехоту.")
    .clicked()
}

// ---------- линия ----------

fn kind_name(kind: Equipment) -> &'static str {
    match kind {
        Equipment::Infantry => "Пехота",
        Equipment::Armor => "Танки",
    }
}

fn kind_hover(kind: Equipment, chosen: bool) -> String {
    let mut text = format!(
        "{}: {:.0} заводо-дней и {MEN_PER_DIVISION:.0} тыс. человек.",
        kind.name(),
        kind.cost()
    );
    if kind == Equipment::Armor {
        text += "\nНа равнине намного сильнее пехоты, в горах, лесу и болотах преимущество меньше.";
    }
    if !chosen {
        text += "\nСмена техники: линия потеряет больше половины опыта и начатую дивизию.";
    }
    text
}

/// Верхняя строка линии: что выпускает, сколько заводов, убрать.
fn line_block(
    ui: &mut Ui,
    i: usize,
    count: usize,
    line: &ProductionLine,
    free: u32,
    action: &mut Option<Action>,
) {
    let id = egui::Id::new(("line", i, count));
    let asking = kit::confirming(ui, id);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 3.0;
        for kind in Equipment::ALL {
            let chosen = line.kind == kind;
            let button = Button::selectable(chosen, kind_name(kind)).frame_when_inactive(true);
            let button = ui.add(button).on_hover_text(kind_hover(kind, chosen));
            if button.clicked() && !chosen {
                *action = Some(Action::Kind(i, kind));
            }
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let hover = "Убрать линию: заводы освободятся, опыт и начатая дивизия пропадут";
            if kit::remove_button(ui, id, "Убрать?", hover) {
                *action = Some(Action::Remove(i));
            }
            if !asking {
                ui.add_space(6.0);
                factory_buttons(ui, i, line, free, action);
            }
        });
    });
}

/// Заводы линии: «- 5 +» и «все». Раскладка справа налево.
fn factory_buttons(
    ui: &mut Ui,
    i: usize,
    line: &ProductionLine,
    free: u32,
    action: &mut Option<Action>,
) {
    let none_free = "Свободных военных заводов нет";
    let step = if ui.input(|i| i.modifiers.shift) {
        5
    } else {
        1
    };
    let all = ui
        .add_enabled(free > 0, Button::new("все"))
        .on_hover_text(format!("Отдать линии все свободные заводы ({free})"))
        .on_disabled_hover_text(none_free);
    if all.clicked() {
        *action = Some(Action::Factories(i, line.factories + free));
    }
    let more = ui
        .add_enabled(free > 0, kit::icon("+"))
        .on_hover_text("Добавить завод (с клавишей Shift сразу 5)")
        .on_disabled_hover_text(none_free);
    if more.clicked() {
        *action = Some(Action::Factories(i, line.factories + step.min(free)));
    }
    let number = RichText::new(line.factories.to_string()).strong();
    ui.add_sized([24.0, 18.0], egui::Label::new(number))
        .on_hover_text("Военных заводов на линии");
    let less = ui
        .add_enabled(line.factories > 0, kit::icon("-"))
        .on_hover_text("Снять завод (с клавишей Shift сразу 5)")
        .on_disabled_hover_text("На линии нет заводов");
    if less.clicked() {
        *action = Some(Action::Factories(i, line.factories.saturating_sub(step)));
    }
    ui.label(RichText::new("заводы").weak().size(SMALL));
}

/// Темп словами. Мало дивизий считаем за год, много за месяц.
fn pace(year: u32) -> String {
    if year >= 24 {
        format!("≈ {:.0} в месяц", year as f32 / 12.0)
    } else {
        format!("≈ {year} в год")
    }
}

/// Нижняя строка линии: срок или причина простоя, темп, опыт. Под ней полоса дивизии.
fn output_rows(
    ui: &mut Ui,
    line: &ProductionLine,
    next: Option<u32>,
    (year, dream): (u32, u32),
    men: f32,
) {
    let cost = line.kind.cost();
    let waits = line.progress >= cost && men < MEN_PER_DIVISION;
    let idle = line.factories == 0;
    ui.horizontal(|ui| {
        let text = match next {
            _ if idle => RichText::new("Стоит: нет заводов").color(RED),
            Some(day) if waits => {
                RichText::new(format!("Стоит: нет людей, ещё {day} дн.")).color(RED)
            }
            None if waits => RichText::new("Стоит: нет людей").color(RED),
            Some(day) => RichText::new(format!("Дивизия через {day} дн.")),
            None => RichText::new("Дивизия больше чем через год").weak(),
        };
        let hover = if idle {
            "Дайте линии заводы кнопкой «+» или «все»."
        } else if waits {
            "Дивизия готова, но не хватает живой силы. Новые люди приходят первого числа; \
             военный курс экономики увеличит призыв."
        } else {
            "Когда выйдет следующая дивизия. Она сразу попадёт в армию."
        };
        ui.label(text.size(SMALL + 0.5)).on_hover_text(hover);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let skill = format!("опыт {:.0}%", line.efficiency * 100.0);
            ui.label(RichText::new(skill).weak().size(SMALL))
                .on_hover_text(
                    "Линия работает в полную силу при 100%. Опыт растёт каждый день, пока она \
                     выпускает одно и то же, а смена техники его отнимает.",
                );
            if idle {
                return;
            }
            let mut hover = format!(
                "За ближайший год: {year} {}.",
                plural(year, "дивизия", "дивизии", "дивизий")
            );
            if year < dream {
                hover += &format!(" Если бы хватало людей: {dream}.");
            }
            ui.label(RichText::new(pace(year)).size(SMALL))
                .on_hover_text(hover);
        });
    });
    let color = if idle || waits {
        MILITARY.lerp_to_gamma(EMPTY, 0.5)
    } else {
        MILITARY
    };
    let part = (line.progress / cost).clamp(0.0, 1.0);
    kit::thin_bar(ui, part, color)
        .on_hover_text(format!("Следующая дивизия готова на {:.0}%", part * 100.0));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Срок и число дивизий в окне совпадают с тем, что потом выпускает мир.
    #[test]
    fn forecast_matches_world() {
        let mut world = World::new_1936(1936);
        let me = world.country_by_code("GER").unwrap();
        world.player = Some(me);
        world.countries[me].manpower = 30.0; // чтобы линии ждали людей
        world.set_line_factories(me, 0, 9);
        world.add_line(me, Equipment::Armor);
        let (plan, short) = forecast(&world, me, true);
        assert!(short.is_some());
        let made = |w: &World| (w.countries[me].infantry, w.countries[me].armor);
        let start = made(&world);
        let mut next = [None, None];
        for day in 1..=YEAR {
            world.step_day();
            assert!(world.wars.iter().all(|w| !w.involves(me)));
            let now = made(&world);
            if now.0 > start.0 {
                next[0].get_or_insert(day);
            }
            if now.1 > start.1 {
                next[1].get_or_insert(day);
            }
        }
        let end = made(&world);
        assert_eq!(next[0], plan[0].next);
        assert_eq!(next[1], plan[1].next);
        assert_eq!((end.0 - start.0) as u32, plan[0].year);
        assert_eq!((end.1 - start.1) as u32, plan[1].year);
    }
}
