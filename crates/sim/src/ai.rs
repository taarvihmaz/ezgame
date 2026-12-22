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

/// ИИ нападает на соседа, если сильнее его хотя бы во столько раз.
const EASY_PREY_RATIO: f32 = 2.5;
/// Сосед, который сильнее во столько раз, уже опасен.
const DANGEROUS_RATIO: f32 = 1.5;
/// После стольких дней войны ИИ между собой мирятся.
const STALE_WAR_DAYS: u32 = 540;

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
    // война тянется слишком долго, и никто не побеждает
    let day = world.day;
    let stale: Vec<(CountryId, CountryId)> = world
        .wars
        .iter()
        .filter(|w| {
            !world.is_player(w.attacker)
                && !world.is_player(w.defender)
                && day - w.since_day > STALE_WAR_DAYS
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
    } else if world.date.year >= 1937 && (country.aggression >= 0.2 || threatened(world, c)) {
        EconomyMode::Partial
    } else {
        EconomyMode::Peace
    };
    let busy = country.mode_target.is_some();
    if wanted != country.mode && !busy {
        world.set_mode(c, wanted);
    }
}

/// Рядом воинственный сосед намного сильнее: пора вооружаться.
fn threatened(world: &World, c: CountryId) -> bool {
    let mine = world.strength(c);
    world
        .neighbor_countries(c)
        .into_iter()
        .any(|o| world.countries[o].aggression >= 0.1 && world.strength(o) > mine * DANGEROUS_RATIO)
}

/// Где строить заводы: в самой развитой области со свободными местами.
fn best_area_seat(world: &World, c: CountryId) -> Option<ProvinceId> {
    (0..world.areas.len())
        .filter(|&a| world.areas[a].owner == c && world.areas[a].controller == c)
        .filter(|&a| world.used_slots(a) < world.slots(a))
        .max_by_key(|&a| (world.map.areas[a].industry, std::cmp::Reverse(a)))
        .map(|a| world.map.areas[a].seat)
}

/// Где улучшать дороги: в самой промышленной области, где они ещё слабые.
fn weak_roads(world: &World, c: CountryId) -> Option<ProvinceId> {
    (0..world.areas.len())
        .filter(|&a| world.areas[a].owner == c && world.areas[a].controller == c)
        .filter(|&a| world.areas[a].infrastructure < 4)
        .max_by_key(|&a| (world.areas[a].factories(), std::cmp::Reverse(a)))
        .map(|a| world.map.areas[a].seat)
}

fn threatened_province(world: &World, c: CountryId) -> Option<ProvinceId> {
    // своя провинция на границе с более сильным соседом, где укрепления слабее всего
    let my = world.strength(c);
    let danger: Vec<bool> = (0..world.countries.len())
        .map(|o| o != c && world.strength(o) > my * 1.5)
        .collect();
    (0..world.provinces.len())
        .filter(|&p| world.provinces[p].controller == c && world.provinces[p].fort < 3)
        .filter(|&p| {
            world
                .map
                .neighbors(p)
                .any(|(n, sea)| !sea && danger[world.provinces[n].controller])
        })
        .min_by_key(|&p| (world.provinces[p].fort, p))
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
        } else if roll < 0.25 && weak_roads(world, c).is_some() {
            BuildKind::Infrastructure
        } else if civ < 6.0 || civ < mil * 1.1 {
            BuildKind::CivilianFactory
        } else {
            BuildKind::MilitaryFactory
        };
        let place = match kind {
            BuildKind::Fort => threatened_province(world, c),
            BuildKind::Infrastructure => weak_roads(world, c),
            _ => best_area_seat(world, c),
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

/// Какую долю войск ИИ держит в наступлении: сильный давит, слабый сидит в обороне.
pub(crate) fn offensive_share(world: &World, c: CountryId) -> f32 {
    if world.enemies(c).is_empty() {
        return 0.0;
    }
    let (mine, enemies) = (world.strength(c), enemy_strength(world, c));
    if mine > enemies * 1.2 {
        0.6
    } else if mine > enemies * 0.7 {
        0.35
    } else {
        0.1
    }
}

fn war(world: &mut World, c: CountryId) {
    world.countries[c].offensive = offensive_share(world, c);
    if !world.enemies(c).is_empty() {
        return;
    }
    let mine = world.strength(c);
    let aggression = world.countries[c].aggression;
    let resting = world.day < world.countries[c].rest_until;
    if aggression <= 0.0 || resting || world.date < FIRST_AI_WAR {
        return;
    }
    let target = world
        .neighbor_countries(c)
        .into_iter()
        .filter(|&o| world.countries[o].alive && mine > world.strength(o) * EASY_PREY_RATIO)
        .min_by(|&x, &y| {
            world
                .strength(x)
                .total_cmp(&world.strength(y))
                .then(x.cmp(&y))
        });
    if let Some(t) = target
        && world.rng.unit() < aggression * 0.25
    {
        // соседство и мир уже проверены, отказа быть не может
        let _ = world.declare_war(c, t);
    }
}
