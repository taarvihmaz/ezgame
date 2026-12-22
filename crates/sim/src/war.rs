//! Война в стиле OpenFront: фишек нет, фронт ползёт по провинциям.
//! Каждый день страна, у которой есть доля сил в наступлении, давит на соседние
//! вражеские провинции. Бой копит прогресс; на 100% провинция переходит к атакующему.

use crate::climate::Climate;
use crate::map::{AreaId, ProvinceId};
use crate::types::*;
use crate::world::World;

/// Сколько дивизий нужно на один участок наступления.
const DIVISIONS_PER_ATTACK: f32 = 3.0;
const MAX_ATTACKS: usize = 16;
/// Форсирование реки: удар слабее на четверть, переправу наводят два дня.
pub const RIVER_ATTACK: f32 = 0.75;
pub const RIVER_DELAY: u32 = 2;

/// Какую долю провинции на равнине летом занимают за день, если её никто не защищает.
/// Пустую провинцию занимают за две недели, при равных силах уходит вдвое больше.
const FRONT_SPEED: f32 = 0.085;
/// Бой, которому при нынешней скорости осталось больше стольких дней, считается
/// безнадёжным: без прямого приказа войска поищут цель полегче.
const HOPELESS_DAYS: f32 = 150.0;
/// Какую долю дивизий теряют за день стороны при равном бое на равнине.
const ATTACKER_LOSSES: f32 = 0.010;
const DEFENDER_LOSSES: f32 = 0.008;

pub(crate) fn step(world: &mut World) {
    world.update_garrisons();
    plan_battles(world);
    world.update_garrisons(); // кто сегодня пошёл в наступление, тот уже не стоит в гарнизоне
    fight(world);
    check_capitulations(world);
    drop_stale_orders(world);
    world.update_garrisons();
}

/// Во сколько раз провинция помогает обороне: рельеф, укрепления, столица.
fn protection(world: &World, p: ProvinceId) -> f32 {
    let prov = &world.provinces[p];
    let capital = world.countries[prov.controller].capital == p;
    world.map.provinces[p].terrain.defense()
        * (1.0 + 0.25 * prov.fort as f32)
        * if capital { 1.15 } else { 1.0 }
}

/// Сила обороны провинции: дивизии, танки, рельеф, укрепления, столица.
pub fn defense(world: &World, p: ProvinceId) -> f32 {
    let tanks = world.map.provinces[p].terrain.tanks();
    let prov = &world.provinces[p];
    prov.garrison * world.countries[prov.controller].quality_on(tanks) * protection(world, p)
}

/// Удар из `from` в `to` идёт через реку, которая не замёрзла.
pub fn river_crossing(world: &World, from: ProvinceId, to: ProvinceId) -> bool {
    world.map.river_between(from, to) && !Climate::at(&world.map, to, world.date).frozen
}

/// Откуда бить по провинции: лучше по суше и не через реку.
struct Front {
    target: ProvinceId,
    from: ProvinceId,
    by_sea: bool,
    by_river: bool,
}

fn frontier(world: &World, a: CountryId) -> Vec<Front> {
    let mut hostile = vec![false; world.countries.len()];
    for e in world.enemies(a) {
        hostile[e] = true;
    }
    let mut out = Vec::new();
    for (target, p) in world.provinces.iter().enumerate() {
        if !hostile[p.controller] {
            continue;
        }
        let best = world
            .map
            .neighbors(target)
            .filter(|&(n, _)| world.provinces[n].controller == a)
            .map(|(from, by_sea)| Front {
                target,
                from,
                by_sea,
                by_river: !by_sea && river_crossing(world, from, target),
            })
            .min_by_key(|f| (f.by_sea, f.by_river, f.from));
        out.extend(best);
    }
    out
}

/// Приказы, которые уже выполнены или потеряли смысл, снимаются.
fn drop_stale_orders(world: &mut World) {
    for a in 0..world.countries.len() {
        let country = &world.countries[a];
        if country.attack_orders.is_empty() && country.reinforce_orders.is_empty() {
            continue;
        }
        let enemies = world.enemies(a);
        let provinces = &world.provinces;
        let country = &mut world.countries[a];
        country
            .attack_orders
            .retain(|&p| enemies.contains(&provinces[p].controller));
        country
            .reinforce_orders
            .retain(|&p| provinces[p].controller == a);
    }
}

/// Бои, в которых больше не с кем драться (мир, капитуляция, землю взял союзник), кончаются.
pub(crate) fn drop_stale_battles(world: &mut World) {
    let mut battles = std::mem::take(&mut world.battles);
    battles.retain(|b| {
        world.countries[b.attacker].alive
            && world.at_war(b.attacker, world.provinces[b.target].controller)
    });
    world.battles = battles;
}

/// Какие провинции страна штурмует сегодня. Сначала идут приказы, потом начатые бои,
/// потом новые цели полегче.
fn plan_battles(world: &mut World) {
    drop_stale_orders(world);
    drop_stale_battles(world);

    for a in 0..world.countries.len() {
        let country = &world.countries[a];
        let committed = country.army() * country.offensive;
        let at_war = world.wars.iter().any(|w| w.involves(a));
        if !country.alive || !at_war || committed < 0.3 {
            world.battles.retain(|b| b.attacker != a);
            continue;
        }
        let targets = frontier(world, a);
        let wanted = ((committed / DIVISIONS_PER_ATTACK).ceil() as usize)
            .clamp(1, MAX_ATTACKS)
            .min(targets.len());

        let mut mine: Vec<Battle> = Vec::new();
        world.battles.retain(|b| {
            if b.attacker == a {
                mine.push(b.clone());
            }
            b.attacker != a
        });

        // (очередь, оценка, бой): меньше значит раньше
        let mut plan: Vec<(u8, f32, Battle)> = targets
            .iter()
            .map(|front| {
                let ordered = world.countries[a].attack_orders.contains(&front.target);
                let running = mine.iter().find(|b| b.target == front.target);
                let battle = match running {
                    Some(b) => reroute(world, b, front),
                    None => new_battle(a, front),
                };
                let hopeless =
                    battle.rate > 0.0 && (1.0 - battle.progress) / battle.rate > HOPELESS_DAYS;
                let (turn, score) = if ordered {
                    (0, -battle.progress)
                } else if running.is_some() && !hopeless {
                    (1, -battle.progress)
                } else {
                    (2, target_score(world, a, front))
                };
                (turn, score, battle)
            })
            .collect();
        plan.sort_by(|x, y| {
            (x.0.cmp(&y.0))
                .then(x.1.total_cmp(&y.1))
                .then(x.2.target.cmp(&y.2.target))
        });
        plan.truncate(wanted);
        world.battles.extend(plan.into_iter().map(|(_, _, b)| b));
    }
}

fn new_battle(attacker: CountryId, front: &Front) -> Battle {
    Battle {
        target: front.target,
        attacker,
        from: front.from,
        by_sea: front.by_sea,
        by_river: front.by_river,
        crossing: if front.by_river { RIVER_DELAY } else { 0 },
        progress: 0.0,
        rate: 0.0,
    }
}

/// Начатый бой продолжается, но дорога могла измениться: река замёрзла или растаяла,
/// провинцию, откуда шёл удар, отбили, рядом взяли место, откуда бить удобнее.
fn reroute(world: &World, b: &Battle, best: &Front) -> Battle {
    let mut b = b.clone();
    let lost = world.provinces[b.from].controller != b.attacker;
    let river = !b.by_sea && river_crossing(world, b.from, b.target);
    let (from, by_sea, by_river) = if lost || (best.by_sea, best.by_river) < (b.by_sea, river) {
        (best.from, best.by_sea, best.by_river)
    } else {
        (b.from, b.by_sea, river)
    };
    b.crossing = match (by_river, b.by_river && b.from == from) {
        (false, _) => 0,
        (true, true) => b.crossing, // переправу уже наводят или навели
        (true, false) => RIVER_DELAY,
    };
    (b.from, b.by_sea, b.by_river) = (from, by_sea, by_river);
    b
}

/// Насколько трудна цель: войска сами выбирают, где легче. Меньше значит лучше.
fn target_score(world: &World, a: CountryId, f: &Front) -> f32 {
    let area = world.map.provinces[f.target].area;
    let mut score =
        (0.2 + defense(world, f.target)) / world.map.provinces[f.target].terrain.speed();
    if f.by_sea {
        score *= 2.0;
    }
    if f.by_river {
        score /= RIVER_ATTACK;
    }
    // столица врага притягивает удар
    let enemy = &world.countries[world.provinces[f.target].controller];
    if enemy.capital == f.target {
        score *= 0.5;
    }
    // область выгодно добрать целиком: только тогда переходят её заводы
    let held = world.held_in_area(area, a) as f32 / world.map.areas[area].provinces.len() as f32;
    score * (1.0 - 0.4 * held)
}

/// Скорость боя: какая доля провинции занимается за день и чем её тормозит земля.
struct Ground {
    speed: f32,
    losses: f32,
}

fn ground(world: &World, b: &Battle) -> Ground {
    let def = &world.map.provinces[b.target];
    let climate = Climate::at(&world.map, b.target, world.date);
    let roads = 0.85 + 0.05 * world.areas[def.area].infrastructure as f32;
    let terrain = if climate.frozen && def.terrain == crate::Terrain::Marsh {
        0.7 // замёрзшее болото проходимо почти как лес
    } else {
        def.terrain.speed()
    };
    Ground {
        speed: terrain * climate.speed * roads * if b.by_sea { 0.5 } else { 1.0 },
        losses: climate.losses,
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

    let mut updates: Vec<f32> = Vec::with_capacity(world.battles.len());
    for b in world.battles.iter() {
        if b.crossing > 0 {
            updates.push(0.0); // пока наводят переправу, боя ещё нет
            continue;
        }
        let attacker = &world.countries[b.attacker];
        let att_divisions =
            attacker.army() * attacker.offensive / per_attacker[b.attacker].max(1) as f32;
        let terrain = world.map.provinces[b.target].terrain;
        let quality = attacker.quality_on(terrain.tanks());
        let river = if b.by_river { RIVER_ATTACK } else { 1.0 };
        let att = att_divisions * quality * river;
        let defender = world.provinces[b.target].controller;
        let def = defense(world, b.target);
        let ground = ground(world, b);

        updates.push(FRONT_SPEED * att / (att + def.max(0.01)) * ground.speed);

        // потери: атакующий теряет больше, особенно на укреплениях и в горах,
        // а обороняющегося те же укрепления и горы берегут
        let fight = att.min(def) * ground.losses;
        let fort = world.provinces[b.target].fort as f32;
        losses[b.attacker] +=
            ATTACKER_LOSSES * fight * terrain.defense() * (1.0 + 0.2 * fort) / quality;
        let own_quality = world.countries[defender].quality_on(terrain.tanks());
        losses[defender] += DEFENDER_LOSSES * fight / (own_quality * protection(world, b.target));
    }
    for (b, rate) in world.battles.iter_mut().zip(updates) {
        b.rate = rate;
        b.crossing = b.crossing.saturating_sub(1);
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
    if captured.is_empty() {
        return;
    }
    for (p, a) in captured {
        // землю страны, с которой мы не воюем, не захватываем, а освобождаем:
        // она сразу возвращается хозяину
        let owner = world.owner_of(p);
        let liberated = owner != a && !world.at_war(owner, a);
        world.provinces[p].controller = if liberated { owner } else { a };
        world.provinces[p].fort = world.provinces[p].fort.saturating_sub(1); // бой ломает укрепления
        world.battles.retain(|b| b.target != p);
    }
    for (area, before, now) in world.update_area_control() {
        // взяли область у врага игрока или у самого игрока: об этом стоит знать
        if world.is_player(before) || world.is_player(now) {
            let (name, who) = (&world.map.areas[area].name, &world.countries[now].name);
            let text = if world.areas[area].owner == now {
                format!("{name}: область освобождена, ею снова управляет {who}.")
            } else {
                format!("{name}: область занята целиком, теперь ею управляет {who}.")
            };
            world.add_news(text);
        }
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

/// Кому достаётся область сдавшейся страны: тому, кто занял в ней больше провинций.
fn area_winner(world: &World, a: AreaId, loser: CountryId) -> Option<CountryId> {
    let mut best: Option<(usize, CountryId)> = None;
    for &p in &world.map.areas[a].provinces {
        let c = world.provinces[p].controller;
        if c == loser {
            continue;
        }
        let held = world.held_in_area(a, c);
        if best.is_none_or(|(n, id)| held > n || (held == n && c < id)) {
            best = Some((held, c));
        }
    }
    best.map(|(_, c)| c)
}

/// Страна сдаётся: её земли делят те, кто их занял, остальное забирает взявший столицу.
pub fn capitulate(world: &mut World, loser: CountryId, captor: CountryId) {
    let mut winners = Vec::new();
    for a in 0..world.areas.len() {
        if world.areas[a].owner == loser {
            let winner = area_winner(world, a, loser).unwrap_or(captor);
            if !winners.contains(&winner) {
                winners.push(winner);
            }
            world.areas[a].owner = winner;
            world.areas[a].controller = winner;
            for i in 0..world.map.areas[a].provinces.len() {
                let p = world.map.areas[a].provinces[i];
                let holder = world.provinces[p].controller;
                if !world.at_war(holder, winner) || holder == loser {
                    world.provinces[p].controller = winner;
                }
            }
        }
    }
    winners.sort_by_key(|&w| w != captor); // взявший столицу назван первым, если ему что-то досталось
    // чужую землю, которую держал проигравший, получает её законный владелец
    for p in 0..world.provinces.len() {
        if world.provinces[p].controller == loser {
            world.provinces[p].controller = world.owner_of(p);
        }
    }
    world.update_area_control();
    let c = &mut world.countries[loser];
    c.alive = false;
    c.infantry = 0.0;
    c.armor = 0.0;
    c.queue.clear();
    c.lines.clear();
    c.attack_orders.clear();
    c.reinforce_orders.clear();
    world.end_wars(|w| w.involves(loser));
    drop_stale_battles(world);
    let ln = world.countries[loser].name.clone();
    let names: Vec<&str> = winners
        .iter()
        .map(|&w| world.countries[w].name.as_str())
        .collect();
    let cn = names.join(", ");
    let fate = if winners.len() == 1 {
        "Земли страны достаются победителю"
    } else {
        "Земли страны делят победители"
    };
    world.add_news(format!("Капитуляция: {ln}. {fate} ({cn})."));
    if world.is_player(loser) {
        world.newspaper = Some(Newspaper {
            date: world.date,
            headline: format!("КАПИТУЛЯЦИЯ: {}", ln.to_uppercase()),
            text: format!(
                "Столица пала. Правительство подписало капитуляцию. {fate} ({cn}). \
                 Вы можете смотреть, как идёт история дальше, или начать заново."
            ),
        });
    }
}
