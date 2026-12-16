//! Простой ИИ стран. Раз в месяц решает: что строить, что выпускать, с кем воевать.

use crate::date::Date;
use crate::map::ProvinceId;
use crate::types::*;
use crate::world::World;

/// Раньше этой даты ИИ не начинает войн, чтобы игрок успел осмотреться.
const FIRST_AI_WAR: Date = Date {
    year: 1936,
    month: 7,
    day: 1,
};

pub(crate) fn monthly(world: &mut World) {
    for c in 0..world.countries.len() {
        if !world.countries[c].alive || world.is_player(c) {
            continue;
        }
        economy_mode(world, c);
        construction(world, c);
        production(world, c);
        war(world, c);
    }
    // ИИ между собой мирятся, если война тянется больше полутора лет
    let day = world.day;
    let stale: Vec<(CountryId, CountryId)> = world
        .wars
        .iter()
        .filter(|w| {
            !world.is_player(w.attacker) && !world.is_player(w.defender) && day - w.since_day > 540
        })
        .map(|w| (w.attacker, w.defender))
        .collect();
    for (a, b) in stale {
        world.make_peace(a, b);
    }
}

fn enemy_strength(world: &World, c: CountryId) -> f32 {
    world.enemies(c).iter().map(|&e| world.strength(e)).sum()
}

fn economy_mode(world: &mut World, c: CountryId) {
    let country = &world.countries[c];
    let at_war = !world.enemies(c).is_empty();
    let wanted = if at_war {
        if world.strength(c) < enemy_strength(world, c) {
            EconomyMode::Full
        } else {
            EconomyMode::War
        }
    } else if country.aggression >= 0.2 && world.date.year >= 1937 {
        EconomyMode::Partial
    } else {
        EconomyMode::Peace
    };
    let busy = country.mode_target.is_some();
    if wanted != country.mode && !busy {
        world.set_mode(c, wanted);
    }
}

fn best_province(world: &World, c: CountryId) -> Option<ProvinceId> {
    (0..world.provinces.len())
        .filter(|&p| world.provinces[p].owner == c && world.provinces[p].controller == c)
        .filter(|&p| world.used_slots(p) < world.slots(p))
        .max_by_key(|&p| (world.map.provinces[p].industry, std::cmp::Reverse(p)))
}

fn threatened_province(world: &World, c: CountryId) -> Option<ProvinceId> {
    // своя провинция на границе с более сильным соседом
    let my = world.strength(c);
    (0..world.provinces.len())
        .filter(|&p| world.provinces[p].controller == c && world.provinces[p].fort < 3)
        .find(|&p| {
            world.map.neighbors(p).any(|(n, sea)| {
                let o = world.provinces[n].controller;
                !sea && o != c && world.strength(o) > my * 1.5
            })
        })
}

fn construction(world: &mut World, c: CountryId) {
    let mut guard = 0;
    while world.countries[c].queue.len() < 2 && guard < 4 {
        guard += 1;
        let civ = world.civilian_factories(c);
        let mil = world.military_factories(c);
        let roll = world.rng.unit();
        let kind = if roll < 0.15 && threatened_province(world, c).is_some() {
            BuildKind::Fort
        } else if civ < 6.0 || civ < mil * 1.1 {
            BuildKind::CivilianFactory
        } else {
            BuildKind::MilitaryFactory
        };
        let place = if kind == BuildKind::Fort {
            threatened_province(world, c)
        } else {
            best_province(world, c)
        };
        let Some(p) = place else { break };
        if world.queue_build(c, kind, p).is_err() {
            break;
        }
    }
}

fn production(world: &mut World, c: CountryId) {
    if world.countries[c].lines.is_empty() && world.military_factories(c) >= 1.0 {
        world.add_line(c, Equipment::Infantry);
    }
    let total = world.military_factories(c).floor() as u32;
    let wants_armor = total >= 15 && world.countries[c].aggression >= 0.15;
    if wants_armor
        && !world.countries[c]
            .lines
            .iter()
            .any(|l| l.kind == Equipment::Armor)
    {
        // отдаём четверть заводов под танки
        let take = total / 4;
        if let Some(first) = world.countries[c].lines.first_mut() {
            first.factories = first.factories.saturating_sub(take);
        }
        world.countries[c]
            .lines
            .push(ProductionLine::new(Equipment::Armor, 0));
        let idx = world.countries[c].lines.len() - 1;
        world.set_line_factories(c, idx, take);
    }
    let free = world.free_military_factories(c);
    if free > 0
        && let Some(first) = world.countries[c].lines.first_mut()
    {
        first.factories += free;
    }
}

fn war(world: &mut World, c: CountryId) {
    let mine = world.strength(c);
    let enemies = world.strength_of_enemies(c);
    if !world.enemies(c).is_empty() {
        let share = if mine > enemies * 1.2 {
            0.6
        } else if mine > enemies * 0.7 {
            0.35
        } else {
            0.1
        };
        world.countries[c].offensive = share;
        return;
    }
    world.countries[c].offensive = 0.0;
    let aggression = world.countries[c].aggression;
    if aggression <= 0.0 || world.date < FIRST_AI_WAR {
        return;
    }
    let target = world
        .neighbor_countries(c)
        .into_iter()
        .filter(|&o| world.countries[o].alive && mine > world.strength(o) * 2.5)
        .min_by(|&x, &y| {
            world
                .strength(x)
                .total_cmp(&world.strength(y))
                .then(x.cmp(&y))
        });
    if let Some(t) = target
        && world.rng.unit() < aggression * 0.25
    {
        let _ = world.declare_war(c, t);
        world.countries[c].offensive = 0.6;
    }
}

impl World {
    fn strength_of_enemies(&self, c: CountryId) -> f32 {
        enemy_strength(self, c)
    }
}
