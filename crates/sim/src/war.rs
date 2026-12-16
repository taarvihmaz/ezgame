//! Война в стиле OpenFront: фишек нет, фронт ползёт по провинциям.
//! Каждый день страна, у которой есть доля сил в наступлении, давит на соседние
//! вражеские провинции. Бой копит прогресс; на 100% провинция переходит к атакующему.

use crate::map::ProvinceId;
use crate::types::*;
use crate::world::World;

/// Сколько дивизий нужно на один участок наступления.
const DIVISIONS_PER_ATTACK: f32 = 5.0;
const MAX_ATTACKS: usize = 6;

pub(crate) fn step(world: &mut World) {
    world.update_garrisons();
    plan_battles(world);
    fight(world);
    check_capitulations(world);
    world.update_garrisons();
}

/// Сила обороны провинции.
pub fn defense(world: &World, p: ProvinceId) -> f32 {
    let def = &world.map.provinces[p];
    let prov = &world.provinces[p];
    let defender = &world.countries[prov.controller];
    let capital = if defender.capital == p { 1.25 } else { 1.0 };
    prov.garrison
        * defender.quality()
        * def.terrain.defense()
        * (1.0 + 0.25 * prov.fort as f32)
        * capital
}

fn frontier(world: &World, a: CountryId) -> Vec<(ProvinceId, ProvinceId, bool)> {
    // (цель, откуда, через море)
    let mut out: Vec<(ProvinceId, ProvinceId, bool)> = Vec::new();
    for (i, p) in world.provinces.iter().enumerate() {
        if p.controller != a {
            continue;
        }
        for (n, by_sea) in world.map.neighbors(i) {
            let enemy = world.provinces[n].controller;
            if enemy == a || !world.at_war(a, enemy) {
                continue;
            }
            match out.iter_mut().find(|t| t.0 == n) {
                Some(t) if t.2 && !by_sea => *t = (n, i, false), // по суше лучше, чем десант
                Some(_) => {}
                None => out.push((n, i, by_sea)),
            }
        }
    }
    out
}

fn plan_battles(world: &mut World) {
    // убираем бои, которые потеряли смысл
    let provinces = &world.provinces;
    let wars = &world.wars;
    world.battles.retain(|b| {
        let enemy = provinces[b.target].controller;
        provinces[b.from].controller == b.attacker
            && wars
                .iter()
                .any(|w| w.involves(b.attacker) && w.involves(enemy) && enemy != b.attacker)
    });

    for a in 0..world.countries.len() {
        let country = &world.countries[a];
        let committed = country.army() * country.offensive;
        let mine: Vec<usize> = world
            .battles
            .iter()
            .enumerate()
            .filter(|(_, b)| b.attacker == a)
            .map(|(i, _)| i)
            .collect();
        if !country.alive || committed < 0.3 || world.enemies(a).is_empty() {
            let set: Vec<usize> = mine;
            for &i in set.iter().rev() {
                world.battles.remove(i);
            }
            continue;
        }
        let targets = frontier(world, a);
        let wanted = ((committed / DIVISIONS_PER_ATTACK).ceil() as usize)
            .clamp(1, MAX_ATTACKS)
            .min(targets.len());

        // лишние бои (с наименьшим прогрессом) снимаем
        if mine.len() > wanted {
            let mut sorted = mine.clone();
            sorted.sort_by(|&x, &y| {
                world.battles[x]
                    .progress
                    .total_cmp(&world.battles[y].progress)
            });
            let mut drop: Vec<usize> = sorted[..mine.len() - wanted].to_vec();
            drop.sort_unstable();
            for &i in drop.iter().rev() {
                world.battles.remove(i);
            }
        }
        let have = world.battles.iter().filter(|b| b.attacker == a).count();
        if have < wanted {
            let mut candidates: Vec<(f32, ProvinceId, ProvinceId, bool)> = targets
                .into_iter()
                .filter(|(t, _, _)| {
                    !world
                        .battles
                        .iter()
                        .any(|b| b.attacker == a && b.target == *t)
                })
                .map(|(t, from, sea)| {
                    let mut score = defense(world, t) * if sea { 2.0 } else { 1.0 };
                    // столица врага притягивает удар
                    if world.countries[world.provinces[t].controller].capital == t {
                        score *= 0.7;
                    }
                    (score, t, from, sea)
                })
                .collect();
            candidates.sort_by(|x, y| x.0.total_cmp(&y.0).then(x.1.cmp(&y.1)));
            for (_, t, from, by_sea) in candidates.into_iter().take(wanted - have) {
                world.battles.push(Battle {
                    target: t,
                    attacker: a,
                    from,
                    by_sea,
                    progress: 0.0,
                    rate: 0.0,
                });
            }
        }
    }
}

fn fight(world: &mut World) {
    let n = world.countries.len();
    let mut per_attacker = vec![0usize; n];
    for b in &world.battles {
        per_attacker[b.attacker] += 1;
    }
    let mut losses = vec![0.0f32; n];
    let mut captured: Vec<(ProvinceId, CountryId)> = Vec::new();
    let season = world.date.army_speed();

    let mut updates: Vec<f32> = Vec::with_capacity(world.battles.len());
    for b in world.battles.iter() {
        let attacker = &world.countries[b.attacker];
        let att_divisions =
            attacker.army() * attacker.offensive / per_attacker[b.attacker].max(1) as f32;
        let att = att_divisions * attacker.quality();
        let defender = world.provinces[b.target].controller;
        let def = defense(world, b.target);
        let terrain = world.map.provinces[b.target].terrain;

        let base = if def < 0.05 {
            1.0 / 8.0
        } else {
            let ratio = att / def;
            (ratio / (1.0 + ratio)) * 2.0 / 30.0
        };
        let sea = if b.by_sea { 0.5 } else { 1.0 };
        updates.push(base * terrain.speed() * season * sea);

        // потери: атакующий теряет больше, особенно на укреплениях и в горах
        let fight = att.min(def);
        losses[b.attacker] +=
            0.010 * fight * terrain.defense() * (1.0 + 0.2 * world.provinces[b.target].fort as f32)
                / attacker.quality();
        losses[defender] += 0.008 * fight;
    }
    for (b, rate) in world.battles.iter_mut().zip(updates) {
        b.rate = rate;
        b.progress += rate;
        if b.progress >= 1.0 && !captured.iter().any(|c| c.0 == b.target) {
            captured.push((b.target, b.attacker));
        }
    }
    for (c, loss) in losses.into_iter().enumerate() {
        if loss > 0.0 {
            world.countries[c].lose_divisions(loss);
        }
    }
    for (p, a) in captured {
        world.provinces[p].controller = a;
        world.battles.retain(|b| b.target != p);
    }
}

fn check_capitulations(world: &mut World) {
    for c in 0..world.countries.len() {
        if !world.countries[c].alive || world.enemies(c).is_empty() {
            continue;
        }
        let capital = world.countries[c].capital;
        let holder = world.provinces[capital].controller;
        let lost_capital = holder != c && world.at_war(c, holder);
        let nothing_left = world.province_count(c) == 0;
        if lost_capital || nothing_left {
            let captor = if lost_capital {
                holder
            } else {
                world.enemies(c)[0]
            };
            capitulate(world, c, captor);
        }
    }
}

/// Страна сдаётся: её земли делят те, кто их занял, остальное забирает взявший столицу.
pub fn capitulate(world: &mut World, loser: CountryId, captor: CountryId) {
    for p in world.provinces.iter_mut() {
        if p.owner == loser {
            let new_owner = if p.controller != loser {
                p.controller
            } else {
                captor
            };
            p.owner = new_owner;
            p.controller = new_owner;
        } else if p.controller == loser {
            p.controller = p.owner;
        }
    }
    let c = &mut world.countries[loser];
    c.alive = false;
    c.infantry = 0.0;
    c.armor = 0.0;
    c.queue.clear();
    c.lines.clear();
    world.wars.retain(|w| !w.involves(loser));
    let provinces = &world.provinces;
    world
        .battles
        .retain(|b| b.attacker != loser && provinces[b.target].controller != b.attacker);
    let (ln, cn) = (
        world.countries[loser].name.clone(),
        world.countries[captor].name.clone(),
    );
    world.add_news(format!(
        "Капитуляция: {ln}. Земли страны достаются победителю ({cn})."
    ));
    if world.is_player(loser) {
        world.newspaper = Some(Newspaper {
            date: world.date,
            headline: format!("КАПИТУЛЯЦИЯ: {}", ln.to_uppercase()),
            text: format!(
                "Столица пала. Правительство подписало капитуляцию, земли страны забирает победитель ({cn}). \
                 Вы можете смотреть, как идёт история дальше, или начать заново."
            ),
        });
    }
}
