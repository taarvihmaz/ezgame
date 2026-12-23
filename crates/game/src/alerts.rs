//! Значки предупреждений под верхней панелью: что требует внимания игрока.

use bevy_egui::egui;
use egui::{Align2, FontId, Pos2, Rect, Sense, Ui, Vec2};
use sim::{CountryId, MAX_FACTORIES_PER_PROJECT, MEN_PER_DIVISION, ProvinceId, World};

use crate::Game;
use crate::dock::Dock;
use crate::icons::{self, Icon};
use crate::kit::{
    BORDER, CARD, EDGE, HOVER, INK, LEFT_TOTAL, RED, SMALL, TOP, pixel_rect, plural, short_name,
};

const SIZE: Vec2 = Vec2::new(40.0, 40.0);
/// Сколько провинций называем в подсказке.
const NAMES: usize = 5;

/// Куда ведёт щелчок.
enum Goal {
    Open(Dock),
    /// По очереди выбирает эти провинции.
    Visit(Vec<ProvinceId>),
}

struct Alert {
    icon: Icon,
    count: u32,
    /// Угроза от врага: красная рамка.
    danger: bool,
    hint: String,
    goal: Goal,
}

pub fn draw(ctx: &egui::Context, game: &mut Game) {
    let Some(me) = game.world.player else { return };
    if !game.world.countries[me].alive {
        return;
    }
    let mut alerts = threats(&game.world, me);
    alerts.extend(idle(&game.world, me));
    if alerts.is_empty() {
        return;
    }
    let left = if game.dock.is_some() {
        2.0 * EDGE + LEFT_TOTAL
    } else {
        EDGE
    };
    egui::Area::new("alerts".into())
        .anchor(Align2::LEFT_TOP, [left, TOP])
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                for alert in alerts {
                    if badge(ui, &alert) {
                        go(game, alert.goal);
                    }
                }
            });
        });
}

/// Угрозы от врага: столица, удары по нам, занятые земли.
fn threats(world: &World, me: CountryId) -> Vec<Alert> {
    let mut out = Vec::new();
    let enemies = world.enemies(me);
    if enemies.is_empty() {
        return out;
    }
    let capital = world.countries[me].capital;
    let hostile = |p: ProvinceId| enemies.contains(&world.provinces[p].controller);
    // самые близкие к захвату провинции первыми
    let mut battles: Vec<_> = world
        .battles
        .iter()
        .filter(|b| b.attacker != me && world.provinces[b.target].controller == me)
        .collect();
    battles.sort_by(|a, b| b.progress.total_cmp(&a.progress));
    let mut attacked: Vec<ProvinceId> = Vec::new();
    for battle in &battles {
        if !attacked.contains(&battle.target) {
            attacked.push(battle.target);
        }
    }

    let near = world
        .map
        .neighbors(capital)
        .filter(|&(n, _)| hostile(n))
        .count() as u32;
    let held = world.provinces[capital].controller == me;
    let stormed = attacked.contains(&capital);
    if held && (stormed || near > 0) {
        let state = if stormed {
            "Враг штурмует столицу!"
        } else {
            "Враг рядом со столицей."
        };
        out.push(Alert {
            icon: Icon::Capital,
            count: near.max(1),
            danger: true,
            hint: format!(
                "{state}\nСтолица: {}\nПотеряете её, и страна сдастся. Стяните туда войска.",
                short_name(world, capital)
            ),
            goal: Goal::Visit(vec![capital]),
        });
    }
    if !attacked.is_empty() {
        out.push(Alert {
            icon: Icon::War,
            count: attacked.len() as u32,
            danger: true,
            hint: format!(
                "Враг наступает на наши провинции: {}\n{}\nЩелчок показывает их по очереди.",
                attacked.len(),
                names(world, &attacked)
            ),
            goal: Goal::Visit(attacked),
        });
    }
    let lost: Vec<ProvinceId> = (0..world.provinces.len())
        .filter(|&p| hostile(p) && world.owner_of(p) == me)
        .collect();
    if !lost.is_empty() {
        out.push(Alert {
            icon: Icon::Alert,
            count: lost.len() as u32,
            danger: true,
            hint: format!(
                "Враг занял наши провинции: {}\n{}\nЩелчок показывает их по очереди.",
                lost.len(),
                names(world, &lost)
            ),
            goal: Goal::Visit(lost),
        });
    }
    out
}

/// Простои в экономике.
fn idle(world: &World, me: CountryId) -> Vec<Alert> {
    let mut out = Vec::new();
    let country = &world.countries[me];
    let busy = country.queue.len() as u32 * MAX_FACTORIES_PER_PROJECT;
    let builders = world.construction_factories(me).saturating_sub(busy);
    let factories = |n: u32| plural(n, "завод", "завода", "заводов");
    if builders > 0 {
        out.push(Alert {
            icon: Icon::Build,
            count: builders,
            danger: false,
            hint: format!(
                "Строители без дела: {builders} {}\n\
                 Щёлкните свою область на карте и выберите, что построить.",
                factories(builders)
            ),
            goal: Goal::Open(Dock::Construction),
        });
    }
    let free = world.free_military_factories(me);
    let empty = country.lines.iter().filter(|l| l.factories == 0).count() as u32;
    if free > 0 {
        out.push(Alert {
            icon: Icon::Military,
            count: free,
            danger: false,
            hint: format!(
                "Военные заводы без дела: {free} {}\nДайте им линию в «Производстве».",
                factories(free)
            ),
            goal: Goal::Open(Dock::Production),
        });
    } else if empty > 0 {
        out.push(Alert {
            icon: Icon::Produce,
            count: empty,
            danger: false,
            hint: format!(
                "Линии без заводов: {empty}\nОни стоят. Дайте им заводы или уберите линию."
            ),
            goal: Goal::Open(Dock::Production),
        });
    }
    let waiting = country.lines.iter().filter(|l| l.factories > 0).count() as u32;
    if waiting > 0 && country.manpower < MEN_PER_DIVISION {
        out.push(Alert {
            icon: Icon::Manpower,
            count: waiting,
            danger: false,
            hint: format!(
                "Не хватает людей для новых дивизий\n\
                 В запасе {:.0} тыс., на дивизию нужно {MEN_PER_DIVISION:.0} тыс.\n\
                 Линий ждут: {waiting}. Военный курс экономики даёт больше людей.",
                country.manpower
            ),
            goal: Goal::Open(Dock::Country(me)),
        });
    }
    out
}

fn names(world: &World, list: &[ProvinceId]) -> String {
    let shown: Vec<String> = list
        .iter()
        .take(NAMES)
        .map(|&p| short_name(world, p))
        .collect();
    let mut text = shown.join(", ");
    if list.len() > NAMES {
        text += &format!(" и ещё {}", list.len() - NAMES);
    }
    text
}

/// Квадратная плашка: значок, под ним число. Возвращает true, если щёлкнули.
fn badge(ui: &mut Ui, alert: &Alert) -> bool {
    let (rect, response) = ui.allocate_exact_size(SIZE, Sense::click());
    let fill = if response.hovered() { HOVER } else { CARD };
    let (border, ink) = if alert.danger {
        (RED, RED)
    } else {
        (BORDER, INK)
    };
    ui.painter().add(pixel_rect(rect, fill, border));
    let x = (rect.center().x - icons::ICON / 2.0).round();
    let at = Pos2::new(x, rect.top() + 4.0);
    icons::paint(ui.painter(), at, alert.icon, true);
    let bottom = Rect::from_min_max(Pos2::new(rect.left(), rect.top() + 20.0), rect.max);
    ui.painter().text(
        bottom.center(),
        Align2::CENTER_CENTER,
        alert.count,
        FontId::proportional(SMALL),
        ink,
    );
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(&alert.hint)
        .clicked()
}

fn go(game: &mut Game, goal: Goal) {
    match goal {
        Goal::Open(tab) => game.dock = Some(tab),
        Goal::Visit(list) => {
            // уже выбрана одна из них: переходим к следующей
            let current = list.iter().position(|&p| game.selected == Some(p));
            let next = current.map_or(0, |i| (i + 1) % list.len());
            game.selected = Some(list[next]);
            game.dirty = true;
        }
    }
}
