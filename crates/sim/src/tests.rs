//! Проверки логики игры. Запуск: `cargo test -p sim`.
//! Отчёты по балансу и скорости: `cargo test -p sim report -- --ignored --nocapture`.

use crate::*;

fn world() -> World {
    World::new_1936(42)
}

fn id(w: &World, code: &str) -> CountryId {
    w.country_by_code(code).unwrap()
}

fn area(w: &World, name: &str) -> AreaId {
    w.map.areas.iter().position(|a| a.name == name).unwrap()
}

/// Главная провинция области с таким названием.
fn seat(w: &World, name: &str) -> ProvinceId {
    w.map.areas[area(w, name)].seat
}

fn code_of(w: &World, p: ProvinceId) -> &str {
    &w.map.area_of(p).country
}

/// Мир без страны игрока под ИИ: все страны, кроме воюющих, стоят тихо.
fn quiet_war(attacker: &str, defender: &str) -> (World, CountryId, CountryId) {
    let mut w = world();
    let (a, b) = (id(&w, attacker), id(&w, defender));
    w.player = Some(a);
    w.declare_war(a, b).unwrap();
    (w, a, b)
}

/// Отдаёт стране провинции силой, как будто их заняли в бою.
fn seize(w: &mut World, provinces: &[ProvinceId], to: CountryId) {
    for &p in provinces {
        w.provinces[p].controller = to;
    }
    w.update_area_control();
    w.update_garrisons();
}

/// То, что должно быть верно в любой день партии.
fn check_world(w: &World) {
    for (i, c) in w.countries.iter().enumerate() {
        assert!(c.army().is_finite() && c.army() >= 0.0, "{}: армия", c.name);
        assert!(c.manpower.is_finite() && c.manpower >= 0.0, "{}", c.name);
        if c.alive {
            assert_eq!(w.owner_of(c.capital), i, "{} без столицы", c.name);
            assert_eq!(w.provinces[c.capital].controller, i, "{}", c.name);
        } else {
            assert_eq!(w.province_count(i), 0, "{}: мёртвые и держат землю", c.name);
        }
    }
    for (a, state) in w.areas.iter().enumerate() {
        let name = &w.map.areas[a].name;
        assert!(w.countries[state.owner].alive, "{name}: владелец погиб");
        assert!(w.countries[state.controller].alive, "{name}: хозяин погиб");
        assert!(w.held_in_area(a, state.controller) > 0, "{name}: чужая");
        assert!(state.infrastructure <= MAX_INFRASTRUCTURE, "{name}");
        assert!(w.used_slots(a) <= w.slots(a), "{name}: заводов больше мест");
    }
    for (p, state) in w.provinces.iter().enumerate() {
        assert!(state.garrison.is_finite() && state.garrison >= 0.0);
        assert!(state.fort <= MAX_FORT);
        let owner = w.owner_of(p);
        assert!(
            owner == state.controller || w.at_war(owner, state.controller),
            "{}: чужие войска без войны",
            w.map.area_of(p).name
        );
    }
    for b in &w.battles {
        assert!(b.progress.is_finite() && (0.0..1.0).contains(&b.progress));
        let defender = w.provinces[b.target].controller;
        assert!(w.at_war(b.attacker, defender), "бой без войны");
    }
}

// ---------- карта и старт ----------

#[test]
fn map_and_countries_load() {
    let w = world();
    assert_eq!(w.map.areas.len(), 344);
    assert!(w.map.provinces.len() > 1000);
    assert_eq!(w.countries.len(), 30);
    let ger = id(&w, "GER");
    assert_eq!(w.countries[ger].name, "Германия");
    let berlin = &w.map.provinces[w.countries[ger].capital];
    assert_eq!(berlin.city.as_deref(), Some("Берлин"));
    assert!(w.civilian_factories(ger) > 20.0);
    assert!(w.military_factories(ger) > 20.0);
    check_world(&w);
}

#[test]
fn every_province_has_area_and_neighbor() {
    let w = world();
    for (i, p) in w.map.provinces.iter().enumerate() {
        let name = &w.map.areas[p.area].name;
        assert!(w.map.areas[p.area].provinces.contains(&i), "{name}");
        assert!(w.map.neighbors(i).count() > 0, "{name}: нет соседей");
        assert!(p.cells > 0, "{name}: пустая провинция");
        let (x, y) = p.label;
        assert_eq!(w.map.province_at(x as i32, y as i32), Some(i), "{name}");
    }
    let listed: usize = w.map.areas.iter().map(|a| a.provinces.len()).sum();
    assert_eq!(listed, w.map.provinces.len(), "провинция в двух областях");
    for a in &w.map.areas {
        assert!(a.provinces.contains(&a.seat), "{}", a.name);
    }
}

#[test]
fn neighborhood_is_symmetric() {
    let w = world();
    for (i, p) in w.map.provinces.iter().enumerate() {
        for &n in &p.land_neighbors {
            assert_ne!(n, i);
            assert!(w.map.provinces[n].land_neighbors.contains(&i), "{i} и {n}");
        }
        for &n in &p.sea_neighbors {
            assert!(w.map.provinces[n].sea_neighbors.contains(&i), "{i} и {n}");
        }
        for &n in &p.river_neighbors {
            assert!(p.land_neighbors.contains(&n), "река без границы: {i} и {n}");
            assert!(w.map.river_between(n, i), "река в одну сторону: {i} и {n}");
        }
    }
}

#[test]
fn capitals_are_cities() {
    let w = world();
    for (i, c) in w.countries.iter().enumerate() {
        let capital = &w.map.provinces[c.capital];
        assert_eq!(w.owner_of(c.capital), i, "{}", c.name);
        assert!(w.map.areas[capital.area].capital, "{}", c.name);
        assert_eq!(capital.terrain, Terrain::City, "{}", c.name);
        assert!(capital.city.is_some(), "{}", c.name);
    }
}

#[test]
fn population_matches_census() {
    let w = world();
    // млн человек вместе с колониями, которые есть на карте
    for (code, census) in [
        ("GER", 67.5),
        ("POL", 34.0),
        ("CZE", 15.1),
        ("AUT", 6.8),
        ("ROM", 19.2),
        ("HUN", 8.9),
        ("YUG", 14.9),
        ("ESP", 25.0),
    ] {
        let people = w.population(id(&w, code));
        assert!((people / census - 1.0).abs() < 0.03, "{code}: {people}");
    }
    for a in &w.map.areas {
        assert!(!a.unit.is_empty(), "{}: что это за единица?", a.name);
        assert!(w.areas[a.id].population > 0.0, "{}: никто не живёт", a.name);
    }
}

#[test]
fn maginot_line_guards_lorraine() {
    let w = world();
    let lorraine = area(&w, "Лотарингия");
    let mut forts = 0;
    for &p in &w.map.areas[lorraine].provinces {
        let faces_germany = w.map.provinces[p]
            .land_neighbors
            .iter()
            .any(|&n| code_of(&w, n) == "GER");
        assert_eq!(w.provinces[p].fort, if faces_germany { 4 } else { 0 });
        if faces_germany {
            forts += 1;
            let name = w.provinces[p].fort_name.as_deref();
            assert_eq!(name, Some("Линия Мажино"));
        }
    }
    assert!(forts > 0);
}

// ---------- экономика ----------

#[test]
fn construction_uses_at_most_ten_factories() {
    let mut w = world();
    let ger = id(&w, "GER");
    w.player = Some(ger);
    let ruhr = area(&w, "Рур");
    let site = w.map.areas[ruhr].seat;
    w.queue_build(ger, BuildKind::CivilianFactory, site)
        .unwrap();
    w.queue_build(ger, BuildKind::MilitaryFactory, site)
        .unwrap();
    let before = w.areas[ruhr].civilian;
    w.step_day();
    let q = &w.countries[ger].queue;
    assert_eq!(q[0].assigned, MAX_FACTORIES_PER_PROJECT);
    let free = w.construction_factories(ger);
    assert_eq!(q[1].assigned, (free - 10).min(10));
    let days = (w.build_cost(BuildKind::CivilianFactory, site) / 10.0).ceil() as u32;
    for _ in 1..days {
        assert_eq!(w.areas[ruhr].civilian, before);
        w.step_day();
    }
    assert_eq!(w.areas[ruhr].civilian, before + 1, "за {days} дней");
}

#[test]
fn building_in_mountains_costs_more() {
    let w = world();
    let find = |t: Terrain| {
        (0..w.map.provinces.len())
            .filter(|&p| w.map.provinces[p].terrain == t)
            .find(|&p| w.areas[w.map.provinces[p].area].infrastructure == 3)
            .unwrap()
    };
    let (plain, mountain) = (find(Terrain::Plains), find(Terrain::Mountains));
    let fort = |p| w.build_cost(BuildKind::Fort, p);
    assert_eq!(
        fort(plain),
        BuildKind::Fort.cost(),
        "уровень дорог 3: без надбавки"
    );
    assert!((fort(mountain) / fort(plain) - 2.0).abs() < 0.01);
    // заводы считаются по всей области: в Тироле дороже, чем в Ганновере
    let factory = |name| w.build_cost(BuildKind::CivilianFactory, seat(&w, name));
    assert!(factory("Тироль") > factory("Ганновер") * 1.2);
}

#[test]
fn infrastructure_grows_up_to_five() {
    let mut w = world();
    let ger = id(&w, "GER");
    w.player = Some(ger);
    let a = area(&w, "Ганновер");
    let site = w.map.areas[a].seat;
    let start = w.areas[a].infrastructure;
    assert!(start < MAX_INFRASTRUCTURE);
    let slots = w.slots(a);
    let cost = w.build_cost(BuildKind::CivilianFactory, site);
    for _ in start..MAX_INFRASTRUCTURE {
        w.queue_build(ger, BuildKind::Infrastructure, site).unwrap();
    }
    assert!(w.queue_build(ger, BuildKind::Infrastructure, site).is_err());
    for _ in 0..250 {
        w.step_day();
    }
    assert_eq!(w.areas[a].infrastructure, MAX_INFRASTRUCTURE);
    assert!(w.queue_build(ger, BuildKind::Infrastructure, site).is_err());
    assert_eq!(w.slots(a), slots + MAX_INFRASTRUCTURE - start);
    assert!(w.build_cost(BuildKind::CivilianFactory, site) < cost);
}

#[test]
fn factories_need_free_slots() {
    let mut w = world();
    let ger = id(&w, "GER");
    let a = area(&w, "Ганновер");
    let site = w.map.areas[a].seat;
    let free = w.slots(a) - w.used_slots(a);
    assert!(free > 0);
    for _ in 0..free {
        w.queue_build(ger, BuildKind::MilitaryFactory, site)
            .unwrap();
    }
    assert_eq!(w.used_slots(a), w.slots(a), "стройки тоже занимают места");
    let refused = w.queue_build(ger, BuildKind::CivilianFactory, site);
    assert!(refused.unwrap_err().contains("нет свободных мест"));
    // отмена стройки освобождает место
    w.cancel_build(ger, 0);
    w.queue_build(ger, BuildKind::CivilianFactory, site)
        .unwrap();
    // на чужой земле строить нельзя
    let paris = seat(&w, "Париж");
    for kind in [
        BuildKind::CivilianFactory,
        BuildKind::Infrastructure,
        BuildKind::Fort,
    ] {
        assert!(w.queue_build(ger, kind, paris).is_err());
    }
}

#[test]
fn lost_land_takes_its_construction_sites() {
    let (mut w, ger, aut) = quiet_war("AUT", "GER");
    let tirol = area(&w, "Тироль");
    let list = w.map.areas[tirol].provinces.clone();
    w.countries[ger].queue.clear();
    w.queue_build(ger, BuildKind::Infrastructure, list[0])
        .unwrap();
    w.queue_build(ger, BuildKind::Fort, list[0]).unwrap();
    // занята одна провинция: укрепление пропало, дороги области ещё строятся
    seize(&mut w, &list[..1], aut);
    w.step_day();
    assert_eq!(w.countries[ger].queue.len(), 1);
    seize(&mut w, &list, aut);
    w.step_day();
    assert!(w.countries[ger].queue.is_empty());
}

#[test]
fn production_lines_make_divisions_and_learn() {
    let mut w = world();
    let ger = id(&w, "GER");
    w.player = Some(ger);
    let army = w.countries[ger].army();
    let eff = w.countries[ger].lines[0].efficiency;
    let manpower = w.countries[ger].manpower;
    for _ in 0..30 {
        w.step_day();
    }
    let made = w.countries[ger].army() - army;
    assert!(made >= 1.0);
    let spent = manpower - w.countries[ger].manpower;
    assert_eq!(spent, made * MEN_PER_DIVISION, "до 1 февраля призыва нет");
    for _ in 30..60 {
        w.step_day();
    }
    assert!(w.countries[ger].army() > army + 3.0);
    assert!(w.countries[ger].lines[0].efficiency > eff);
    // смена техники теряет эффективность
    let before = w.countries[ger].lines[0].efficiency;
    w.set_line_kind(ger, 0, Equipment::Armor);
    assert!(w.countries[ger].lines[0].efficiency < before);
}

#[test]
fn production_lines_share_factories() {
    let mut w = world();
    let ger = id(&w, "GER");
    w.player = Some(ger);
    let total = w.military_factories(ger).floor() as u32;
    assert_eq!(w.countries[ger].lines[0].factories, total);
    assert_eq!(w.free_military_factories(ger), 0);
    w.set_line_factories(ger, 0, total - 5);
    w.add_line(ger, Equipment::Armor);
    assert_eq!(w.countries[ger].lines[1].factories, 5);
    w.set_line_factories(ger, 1, 1000);
    assert_eq!(w.countries[ger].lines[1].factories, 5, "лишних заводов нет");
    w.remove_line(ger, 1);
    assert_eq!(w.free_military_factories(ger), 5);
}

#[test]
fn economy_mode_switch_takes_time() {
    let mut w = world();
    let fra = id(&w, "FRA");
    w.player = Some(fra);
    w.set_mode(fra, EconomyMode::War);
    for day in 0..44 {
        w.step_day();
        if day == 20 {
            w.set_mode(fra, EconomyMode::War); // повторный клик срок не сбивает
        }
    }
    assert_eq!(w.countries[fra].mode, EconomyMode::Peace);
    w.step_day();
    assert_eq!(w.countries[fra].mode, EconomyMode::War);
    // назад быстрее: 15 дней
    w.set_mode(fra, EconomyMode::Peace);
    for _ in 0..15 {
        w.step_day();
    }
    assert_eq!(w.countries[fra].mode, EconomyMode::Peace);
}

// ---------- области и провинции на войне ----------

#[test]
fn area_changes_hands_only_as_a_whole() {
    let (mut w, ger, aut) = quiet_war("GER", "AUT");
    let tirol = area(&w, "Тироль");
    let list = w.map.areas[tirol].provinces.clone();
    assert!(list.len() > 1);
    let civilian = w.civilian_factories(aut);
    let military = w.military_factories(aut);
    let (german_civ, german_mil) = (w.civilian_factories(ger), w.military_factories(ger));
    let people = w.population(aut);

    seize(&mut w, &list[1..], ger);
    assert_eq!(w.areas[tirol].controller, aut, "одна провинция ещё своя");
    assert!(w.area_contested(tirol));
    assert!(w.is_occupied(list[1]));
    assert_eq!(w.civilian_factories(aut), civilian);
    assert_eq!(w.civilian_factories(ger), german_civ);

    seize(&mut w, &list, ger);
    let state = w.areas[tirol].clone();
    assert_eq!((state.owner, state.controller), (aut, ger));
    assert!(!w.area_contested(tirol));
    // заводы ушли вместе с областью, захватчику служит половина
    assert_eq!(w.civilian_factories(aut), civilian - state.civilian as f32);
    assert_eq!(w.military_factories(aut), military - state.military as f32);
    let half = |n: u32| n as f32 * 0.5;
    assert_eq!(w.civilian_factories(ger), german_civ + half(state.civilian));
    assert_eq!(w.military_factories(ger), german_mil + half(state.military));
    // население занятой области никому солдат не даёт
    assert!((w.population(aut) - (people - state.population)).abs() < 0.01);
    assert_eq!(w.area_manpower_per_year(tirol), 0.0);

    // отбили одну провинцию: область вернётся, только когда отобьют все
    seize(&mut w, &list[..1], aut);
    assert_eq!(w.areas[tirol].controller, ger);
    seize(&mut w, &list, aut);
    assert_eq!(w.areas[tirol].controller, aut);
}

/// Пара провинций: наша и вражеская через реку, без сухого пути между странами рядом.
fn river_pair(w: &World, a: CountryId, b: CountryId) -> (ProvinceId, ProvinceId) {
    (0..w.map.provinces.len())
        .filter(|&t| w.provinces[t].controller == b)
        .find_map(|t| {
            let near: Vec<ProvinceId> = w.map.provinces[t]
                .land_neighbors
                .iter()
                .copied()
                .filter(|&n| w.provinces[n].controller == a)
                .collect();
            let all_river = near.iter().all(|&n| w.map.river_between(n, t));
            (all_river && !near.is_empty()).then(|| (near[0], t))
        })
        .expect("граница по реке")
}

/// Один бой за `target`, остальные провинции никто не трогает.
fn single_battle(w: &mut World, a: CountryId, target: ProvinceId, divisions: f32) {
    w.countries[a].infantry = divisions;
    w.countries[a].armor = 0.0;
    for c in w.countries.iter_mut() {
        c.offensive = 0.0; // остальные стоят в обороне
    }
    w.set_offensive(a, 1.0);
    w.countries[a].attack_orders = vec![target];
    w.step_day();
}

#[test]
fn river_makes_attack_weaker_and_slower() {
    let (mut w, rom, bul) = quiet_war("ROM", "BUL");
    w.date = Date {
        year: 1936,
        month: 6,
        day: 10,
    };
    let (from, target) = river_pair(&w, rom, bul);
    assert!(war::river_crossing(&w, from, target));
    single_battle(&mut w, rom, target, 3.0);
    assert_eq!(w.battles.len(), 1);
    let first = w.battles[0].clone();
    assert!(first.by_river);
    let men = w.countries[rom].army();
    assert_eq!(men, 3.0, "пока наводят переправу, потерь нет");
    // два дня переправы: заливка стоит
    assert_eq!((first.progress, first.rate), (0.0, 0.0));
    w.step_day();
    assert_eq!(w.battles[0].progress, 0.0);
    w.step_day();
    let wet = w.battles[0].rate;
    assert!(wet > 0.0);
    assert!(w.countries[rom].army() < men);

    // тот же бой без реки идёт быстрее и сразу
    w.map.provinces[from].river_neighbors.clear();
    for n in w.map.provinces[target].land_neighbors.clone() {
        w.map.provinces[n].river_neighbors.clear();
    }
    w.map.provinces[target].river_neighbors.clear();
    w.battles.clear();
    single_battle(&mut w, rom, target, 3.0);
    let dry = w.battles[0].rate;
    assert!(!w.battles[0].by_river);
    assert!(dry > wet * 1.03, "{dry} и {wet}");
}

#[test]
fn frozen_river_does_not_stop_the_attack() {
    let (mut w, sov, est) = quiet_war("SOV", "EST");
    w.date = Date {
        year: 1936,
        month: 11,
        day: 27,
    };
    let (from, target) = river_pair(&w, sov, est);
    assert!(
        war::river_crossing(&w, from, target),
        "в ноябре река мешает"
    );
    single_battle(&mut w, sov, target, 1.0);
    assert!(w.battles[0].by_river);
    assert_eq!(w.battles[0].crossing, war::RIVER_DELAY - 1);
    while w.date.month != 12 {
        w.step_day();
    }
    assert!(!war::river_crossing(&w, from, target));
    let b = w.battles.iter().find(|b| b.target == target).unwrap();
    assert!(!b.by_river, "лёд встал, река больше не мешает");
    assert_eq!(b.crossing, 0);
    // новый бой через лёд начинается сразу, без переправы
    w.battles.clear();
    w.step_day();
    assert!(w.battles[0].progress > 0.0 && !w.battles[0].by_river);
}

#[test]
fn winter_and_mud_slow_the_front() {
    let w = world();
    let on = |month| Date {
        year: 1937,
        month,
        day: 15,
    };
    let minsk = seat(&w, "Минск");
    let plains = (0..w.map.provinces.len())
        .find(|&p| {
            let def = &w.map.provinces[p];
            def.terrain == Terrain::Plains && def.lon > 28.0 && def.lat > 50.0
        })
        .unwrap();
    let summer = Climate::at(&w.map, plains, on(7));
    let winter = Climate::at(&w.map, plains, on(1));
    let mud = Climate::at(&w.map, plains, on(4));
    assert_eq!((summer.speed, summer.losses, summer.name), (1.0, 1.0, None));
    assert!(winter.speed < 0.75 && winter.losses > 1.25 && winter.frozen);
    assert!(mud.speed <= 0.61 && !mud.frozen);
    assert!(Climate::at(&w.map, minsk, on(1)).frozen);
    // в Париже зима мягче, распутицы нет, на Сицилии зимы нет вовсе
    let paris = seat(&w, "Париж");
    let mild = Climate::at(&w.map, paris, on(1));
    assert!(mild.speed > winter.speed && !mild.frozen);
    assert_eq!(Climate::at(&w.map, paris, on(4)).speed, 1.0);
    let sicily = seat(&w, "Сицилия");
    assert_eq!(Climate::at(&w.map, sicily, on(1)).speed, 1.0);
}

#[test]
fn climate_changes_battle_speed() {
    let rate = |month| {
        let (mut w, sov, pol) = quiet_war("SOV", "POL");
        w.date = Date {
            year: 1937,
            month,
            day: 10,
        };
        let target = (0..w.map.provinces.len())
            .find(|&p| {
                w.provinces[p].controller == pol
                    && w.map.provinces[p].terrain == Terrain::Plains
                    && w.map.provinces[p]
                        .land_neighbors
                        .iter()
                        .any(|&n| w.provinces[n].controller == sov && !w.map.river_between(n, p))
            })
            .unwrap();
        single_battle(&mut w, sov, target, 3.0);
        w.battles[0].rate
    };
    let (january, april, july) = (rate(1), rate(4), rate(7));
    assert!(january < july * 0.8, "зима: {january} и {july}");
    assert!(april < july * 0.8, "распутица: {april} и {july}");
}

#[test]
fn mountains_and_forts_hold_longer() {
    // один и тот же удар по одной и той же провинции, меняется только земля
    let rate = |terrain, fort| {
        let (mut w, ger, pol) = quiet_war("GER", "POL");
        w.date.month = 6;
        let target = seat(&w, "Поморье");
        let border = w.map.provinces[target].land_neighbors.clone();
        seize(&mut w, &border, ger);
        w.map.provinces[target].terrain = terrain;
        w.provinces[target].fort = fort;
        assert_eq!(w.provinces[target].controller, pol);
        single_battle(&mut w, ger, target, 6.0);
        w.battles.iter().find(|b| b.target == target).unwrap().rate
    };
    let plain = rate(Terrain::Plains, 0);
    let mountains = rate(Terrain::Mountains, 0);
    let fort = rate(Terrain::Plains, 4);
    assert!(mountains < plain * 0.5, "горы: {mountains} и {plain}");
    assert!(fort < plain * 0.9, "укрепления: {fort} и {plain}");
    assert!(rate(Terrain::Mountains, 4) < mountains * 0.9);
}

#[test]
fn attack_orders_go_first() {
    let (mut w, ger, fra) = quiet_war("GER", "FRA");
    w.countries[ger].infantry = 10.0;
    w.set_offensive(ger, 0.5);
    w.step_day();
    // войска сами выбрали, где легче; приказываем бить там, где они не стали
    let maginot = (0..w.map.provinces.len())
        .filter(|&p| w.provinces[p].controller == fra)
        .filter(|&p| {
            w.map
                .neighbors(p)
                .any(|(n, _)| w.provinces[n].controller == ger)
        })
        .find(|&p| !w.battles.iter().any(|b| b.target == p))
        .expect("на границе есть место, куда немцы сами не пошли");
    let slots = w.battles.len();
    w.toggle_attack_order(ger, maginot).unwrap();
    w.step_day();
    assert!(w.battles.iter().any(|b| b.target == maginot));
    assert_eq!(
        w.battles.len(),
        slots,
        "сил больше не стало, сняли другой удар"
    );
    // приказ можно отменить, а в глубину и по нейтральным приказа не дать
    w.toggle_attack_order(ger, maginot).unwrap();
    assert!(w.countries[ger].attack_orders.is_empty());
    let paris = w.countries[fra].capital;
    assert!(w.toggle_attack_order(ger, paris).is_err());
    let warsaw = seat(&w, "Варшава");
    assert!(w.toggle_attack_order(ger, warsaw).is_err());
}

#[test]
fn several_attack_orders_start_the_same_day() {
    let (mut w, ger, pol) = quiet_war("GER", "POL");
    w.set_offensive(ger, 0.6);
    for _ in 0..5 {
        w.step_day();
    }
    let border: Vec<ProvinceId> = (0..w.map.provinces.len())
        .filter(|&p| w.provinces[p].controller == pol)
        .filter(|&p| {
            w.map
                .neighbors(p)
                .any(|(n, _)| w.provinces[n].controller == ger)
        })
        .filter(|&p| !w.battles.iter().any(|b| b.target == p))
        .take(3)
        .collect();
    assert_eq!(border.len(), 3);
    for &p in &border {
        w.toggle_attack_order(ger, p).unwrap();
    }
    w.step_day();
    for p in border {
        assert!(w.battles.iter().any(|b| b.target == p));
    }
}

#[test]
fn reinforce_order_pulls_divisions() {
    let mut w = world();
    let pol = id(&w, "POL");
    w.player = Some(pol);
    let rear = seat(&w, "Львов");
    let before = w.provinces[rear].garrison;
    let army: f32 = garrisons(&w, pol);
    w.toggle_reinforce_order(pol, rear).unwrap();
    assert!(w.provinces[rear].garrison > before * 2.0);
    assert!((garrisons(&w, pol) - army).abs() < 0.01, "армия не выросла");
    w.toggle_reinforce_order(pol, rear).unwrap();
    assert!((w.provinces[rear].garrison - before).abs() < 0.001);
    assert!(
        w.toggle_reinforce_order(pol, seat(&w, "Бранденбург"))
            .is_err()
    );
}

fn garrisons(w: &World, c: CountryId) -> f32 {
    let own = w.provinces.iter().filter(|p| p.controller == c);
    own.map(|p| p.garrison).sum()
}

#[test]
fn garrisons_and_attackers_add_up_to_the_army() {
    let (mut w, ger, pol) = quiet_war("GER", "POL");
    w.set_offensive(ger, 0.7);
    w.set_offensive(pol, 0.0);
    w.step_day();
    let army = w.countries[ger].army();
    assert!((garrisons(&w, ger) - army * 0.3).abs() < 0.05);
    assert!((garrisons(&w, pol) - w.countries[pol].army()).abs() < 0.05);
}

#[test]
fn attacking_divisions_do_not_guard_home_on_the_first_day() {
    let (mut w, ger, pol) = quiet_war("GER", "POL");
    // сухая граница: немцы бросили в наступление всех, поляки бьют им навстречу
    let target = (0..w.map.provinces.len())
        .filter(|&p| w.provinces[p].controller == ger)
        .find(|&p| {
            let near = &w.map.provinces[p].land_neighbors;
            near.iter()
                .any(|&n| w.provinces[n].controller == pol && !w.map.river_between(n, p))
        })
        .unwrap();
    w.set_offensive(ger, 1.0);
    w.set_offensive(pol, 0.5);
    w.toggle_attack_order(pol, target).unwrap();
    let mut rate = || {
        w.step_day();
        let b = w.battles.iter().find(|b| b.target == target).unwrap();
        assert_eq!(b.attacker, pol);
        b.rate
    };
    let (first, second) = (rate(), rate());
    assert!((first / second - 1.0).abs() < 0.02, "{first} и {second}");
}

#[test]
fn army_stays_home_when_there_is_nobody_to_attack() {
    let (mut w, ger, pol) = quiet_war("GER", "POL");
    w.set_offensive(ger, 0.7);
    // всю польскую землю у немецкой границы занял СССР: до поляков не дойти
    let sov = id(&w, "SOV");
    let border: Vec<ProvinceId> = (0..w.map.provinces.len())
        .filter(|&p| w.provinces[p].controller == pol)
        .filter(|&p| w.map.neighbors(p).any(|(n, _)| code_of(&w, n) == "GER"))
        .collect();
    w.declare_war(sov, pol).unwrap();
    seize(&mut w, &border, sov);
    w.step_day();
    assert!(!w.battles.iter().any(|b| b.attacker == ger));
    assert!((garrisons(&w, ger) - w.countries[ger].army()).abs() < 0.05);
}

#[test]
fn weak_ai_digs_in_and_strong_ai_attacks() {
    let mut w = world();
    let (ger, aut) = (id(&w, "GER"), id(&w, "AUT"));
    w.declare_war(ger, aut).unwrap();
    assert!(w.countries[ger].offensive > 0.5);
    assert!(w.countries[aut].offensive < 0.2);
}

#[test]
fn ai_rests_after_a_war() {
    let mut w = world();
    let (ger, aut) = (id(&w, "GER"), id(&w, "AUT"));
    w.declare_war(ger, aut).unwrap();
    w.make_peace(ger, aut);
    w.countries[ger].aggression = 4.0; // при случае напал бы в первый же месяц
    w.date.year = 1938;
    for _ in 0..360 {
        w.step_day();
        assert!(!w.wars.iter().any(|x| x.attacker == ger));
    }
    let attacked = (0..35).any(|_| {
        w.step_day();
        w.wars.iter().any(|x| x.attacker == ger)
    });
    assert!(attacked, "через год можно снова воевать");
}

// ---------- война и мир ----------

#[test]
fn war_with_a_distant_country_is_refused() {
    let mut w = world();
    let (ger, bul) = (id(&w, "GER"), id(&w, "BUL"));
    let refused = w.declare_war(ger, bul).unwrap_err();
    assert!(refused.contains("с соседями"));
    assert!(w.wars.is_empty());
    assert!(w.declare_war(ger, ger).is_err());
    let pol = id(&w, "POL");
    w.declare_war(ger, pol).unwrap();
    assert!(w.declare_war(pol, ger).is_err(), "война уже идёт");
}

#[test]
fn war_moves_the_border_and_ends_in_capitulation() {
    let (mut w, ger, aut) = quiet_war("GER", "AUT");
    w.countries[ger].infantry = 60.0;
    let before = w.province_count(ger);
    let austrian = w.province_count(aut);
    w.set_offensive(ger, 0.8);
    let mut days = 0;
    let mut moved_before_the_end = false;
    while w.countries[aut].alive && days < 400 {
        w.step_day();
        days += 1;
        check_world(&w);
        moved_before_the_end |= w.countries[aut].alive && w.province_count(ger) > before;
    }
    assert!(!w.countries[aut].alive, "Австрия должна сдаться");
    assert!((25..=70).contains(&days), "война шла {days} дней");
    assert!(moved_before_the_end, "граница ползёт до капитуляции");
    assert_eq!(w.province_count(ger), before + austrian);
    assert!(w.wars.is_empty() && w.battles.is_empty());
    let vienna = area(&w, "Вена");
    assert_eq!(
        (w.areas[vienna].owner, w.areas[vienna].controller),
        (ger, ger)
    );
}

#[test]
fn capitulation_divides_land_between_the_winners() {
    let mut w = world();
    let (ger, sov, pol, lit) = (id(&w, "GER"), id(&w, "SOV"), id(&w, "POL"), id(&w, "LIT"));
    w.player = Some(ger);
    w.declare_war(ger, pol).unwrap();
    w.declare_war(sov, pol).unwrap();
    w.declare_war(pol, lit).unwrap();
    // Польша успела занять литовскую землю, СССР взял Волынь, Германия Варшаву
    let lithuanian = (0..w.map.provinces.len())
        .find(|&p| code_of(&w, p) == "LIT" && w.countries[lit].capital != p)
        .unwrap();
    let volyn = area(&w, "Волынь");
    let volyn_list = w.map.areas[volyn].provinces.clone();
    let warsaw = w.countries[pol].capital;
    seize(&mut w, &[lithuanian], pol);
    seize(&mut w, &volyn_list[..1], sov);
    seize(&mut w, &[warsaw], ger);
    w.step_day();
    check_world(&w);
    assert!(!w.countries[pol].alive);
    assert_eq!(w.areas[volyn].owner, sov, "область у того, кто в ней стоял");
    assert_eq!(w.held_in_area(volyn, sov), volyn_list.len());
    assert_eq!(w.areas[area(&w, "Варшава")].owner, ger);
    assert_eq!(
        w.areas[area(&w, "Краков")].owner,
        ger,
        "тыл у взявшего столицу"
    );
    assert_eq!(w.provinces[lithuanian].controller, lit);
    assert!(w.wars.is_empty());
    let news = &w.news.last().unwrap().text;
    assert!(news.contains("Германия, СССР"), "{news}");
}

#[test]
fn capitulation_news_names_only_those_who_got_land() {
    let mut w = world();
    let (ger, fra, lux) = (id(&w, "GER"), id(&w, "FRA"), id(&w, "LUX"));
    // в Люксембурге одна область: столицу взяла одна страна, вторую провинцию другая
    let list = w.map.areas[w.map.provinces[w.countries[lux].capital].area]
        .provinces
        .clone();
    assert_eq!((w.area_count(lux), list.len()), (1, 2));
    let (first, second) = (ger.min(fra), ger.max(fra));
    w.declare_war(ger, lux).unwrap();
    w.declare_war(fra, lux).unwrap();
    // при равенстве область достаётся стране с меньшим номером
    seize(&mut w, &list, first);
    let capital = w.countries[lux].capital;
    seize(&mut w, &[capital], second);
    war::capitulate(&mut w, lux, second);
    check_world(&w);
    assert_eq!(w.province_count(lux), 0);
    assert_eq!(w.owner_of(capital), first);
    let news = &w.news.last().unwrap().text;
    assert!(news.contains(&w.countries[first].name), "{news}");
    assert!(!news.contains(&w.countries[second].name), "{news}");
}

#[test]
fn land_taken_back_from_a_common_enemy_is_liberated() {
    let mut w = world();
    let (ger, fra, bel) = (id(&w, "GER"), id(&w, "FRA"), id(&w, "BEL"));
    w.player = Some(fra);
    w.declare_war(ger, bel).unwrap();
    w.declare_war(fra, ger).unwrap();
    // немцы заняли бельгийскую провинцию рядом с Францией, французы её отбивают
    let target = (0..w.map.provinces.len())
        .filter(|&p| code_of(&w, p) == "BEL" && w.countries[bel].capital != p)
        .find(|&p| {
            let near = &w.map.provinces[p].land_neighbors;
            near.iter().any(|&n| code_of(&w, n) == "FRA")
        })
        .unwrap();
    seize(&mut w, &[target], ger);
    w.countries[ger].infantry = 1.0;
    w.countries[ger].armor = 0.0;
    w.countries[bel].infantry = 0.0;
    w.set_offensive(ger, 0.0);
    w.countries[fra].attack_orders = vec![target];
    w.set_offensive(fra, 0.5);
    for _ in 0..30 {
        w.step_day();
        assert_ne!(w.provinces[target].controller, fra, "чужое не берём");
        if w.provinces[target].controller == bel {
            check_world(&w);
            return;
        }
    }
    panic!("за 30 дней не освободили");
}

#[test]
fn battle_continues_from_another_side() {
    let (mut w, ger, pol) = quiet_war("GER", "POL");
    w.set_offensive(ger, 0.5);
    // цель, к которой у нас две дороги
    let (target, near) = (0..w.map.provinces.len())
        .filter(|&p| w.provinces[p].controller == pol)
        .map(|p| {
            let near: Vec<ProvinceId> = w.map.provinces[p]
                .land_neighbors
                .iter()
                .copied()
                .filter(|&n| w.provinces[n].controller == ger)
                .collect();
            (p, near)
        })
        .find(|(_, near)| near.len() >= 2)
        .unwrap();
    w.toggle_attack_order(ger, target).unwrap();
    for _ in 0..4 {
        w.step_day();
    }
    let b = w.battles.iter().find(|b| b.target == target).unwrap();
    let (from, progress) = (b.from, b.progress);
    assert!(near.contains(&from) && progress > 0.0);
    seize(&mut w, &[from], pol);
    w.step_day();
    let b = w.battles.iter().find(|b| b.target == target).unwrap();
    assert_ne!(b.from, from);
    assert!(b.progress >= progress, "залитое не пропадает");
}

#[test]
fn war_against_player_pauses_with_newspaper() {
    let mut w = world();
    let (ger, cze) = (id(&w, "GER"), id(&w, "CZE"));
    w.player = Some(cze);
    w.declare_war(ger, cze).unwrap();
    let paper = w.newspaper.as_ref().expect("газета");
    assert!(paper.headline.contains("ГЕРМАНИЯ"));
    // чужая война игру не останавливает
    w.newspaper = None;
    let (sov, pol) = (id(&w, "SOV"), id(&w, "POL"));
    w.declare_war(sov, pol).unwrap();
    assert!(w.newspaper.is_none());
}

#[test]
fn white_peace_returns_provinces_and_areas() {
    let (mut w, fra, bel) = quiet_war("FRA", "BEL");
    let liege = area(&w, "Льеж");
    let list = w.map.areas[liege].provinces.clone();
    w.set_offensive(fra, 0.0);
    w.set_offensive(bel, 0.0);
    seize(&mut w, &list, fra);
    assert_eq!(w.areas[liege].controller, fra);
    assert!(!w.offer_peace(fra, bel), "первый месяц о мире не говорят");
    // у Бельгии тоже есть французская земля
    let french = (0..w.map.provinces.len())
        .find(|&p| {
            let near = &w.map.provinces[p].land_neighbors;
            code_of(&w, p) == "FRA" && near.iter().any(|&n| code_of(&w, n) == "BEL")
        })
        .unwrap();
    w.day += 40;
    seize(&mut w, &[french], bel);
    w.battles.push(Battle {
        target: french,
        attacker: fra,
        from: list[0],
        by_sea: false,
        by_river: false,
        crossing: 0,
        progress: 0.5,
        rate: 0.1,
    });
    let news = w.news.len();
    assert!(w.offer_peace(fra, bel));
    assert!(!w.at_war(fra, bel));
    for p in list {
        assert_eq!(w.provinces[p].controller, bel);
    }
    assert_eq!(w.areas[liege].controller, bel);
    assert_eq!(w.provinces[french].controller, fra);
    assert!(w.battles.is_empty(), "бои кончились вместе с войной");
    assert_eq!(w.news.len(), news + 1, "только новость о мире");
    check_world(&w);
}

// ---------- долгая жизнь ----------

#[test]
fn same_seed_same_history() {
    let run = |seed| {
        let mut w = World::new_1936(seed);
        w.player = w.country_by_code("SWE");
        for _ in 0..(365 * 3) {
            w.step_day();
            w.newspaper = None;
        }
        let holders: Vec<usize> = w.provinces.iter().map(|p| p.controller).collect();
        let owners: Vec<usize> = w.areas.iter().map(|a| a.owner).collect();
        let armies: Vec<u32> = w.countries.iter().map(|c| c.army().to_bits()).collect();
        let news: Vec<String> = w.news.iter().map(|n| n.text.clone()).collect();
        (holders, owners, armies, news)
    };
    assert_eq!(run(7), run(7));
}

#[test]
fn ai_lives_ten_years_without_breaking() {
    let mut w = World::new_1936(1);
    w.player = w.country_by_code("SWI");
    let start: Vec<CountryId> = w.areas.iter().map(|a| a.owner).collect();
    let mut wars = 0;
    for _ in 0..(365 * 10) {
        let before = w.wars.len();
        w.step_day();
        wars += w.wars.len().saturating_sub(before);
        w.newspaper = None;
        check_world(&w);
    }
    assert!(wars > 0, "ИИ должен иногда воевать");
    let moved = (0..w.areas.len()).filter(|&a| w.areas[a].owner != start[a]);
    assert!(moved.count() > 0, "за 10 лет границы меняются");
}

#[test]
fn chaotic_player_does_not_break_the_world() {
    // игрок жмёт всё подряд: войны, приказы, стройки, мир
    for (seed, code) in [(1, "GER"), (2, "SOV"), (3, "FRA"), (4, "POL"), (5, "ITA")] {
        let mut w = World::new_1936(seed);
        let me = id(&w, code);
        w.player = Some(me);
        let mut dice = crate::rng::Rng::new(seed);
        for _ in 0..(365 * 3) {
            if !w.countries[me].alive {
                break;
            }
            let mut pick = |n: usize| (dice.next_u64() % n as u64) as usize;
            let p = pick(w.provinces.len());
            // отказы здесь нормальны: важно, что мир остаётся целым
            match pick(12) {
                0 => {
                    let near = w.neighbor_countries(me);
                    if w.wars.len() < 4 && !near.is_empty() {
                        let _ = w.declare_war(me, near[pick(near.len())]);
                    }
                }
                1 => {
                    let enemies = w.enemies(me);
                    if !enemies.is_empty() {
                        w.offer_peace(me, enemies[pick(enemies.len())]);
                    }
                }
                2 => w.set_offensive(me, pick(11) as f32 / 10.0),
                3..=5 => {
                    let _ = w.toggle_attack_order(me, p);
                }
                6 | 7 => {
                    let _ = w.toggle_reinforce_order(me, p);
                }
                8 => w.set_mode(me, EconomyMode::ALL[pick(5)]),
                _ => {
                    let kind = [
                        BuildKind::CivilianFactory,
                        BuildKind::MilitaryFactory,
                        BuildKind::Infrastructure,
                        BuildKind::Fort,
                    ][pick(4)];
                    let _ = w.queue_build(me, kind, p);
                }
            }
            w.step_day();
            w.newspaper = None;
            check_world(&w);
        }
    }
}

// ---------- отчёты: баланс и скорость ----------

/// Сколько дней игрок ведёт войну до капитуляции врага.
fn campaign(
    attacker: &str,
    defender: &str,
    divisions: f32,
    share: f32,
    start: Date,
) -> (Option<u32>, f32, f32, usize) {
    let mut w = world();
    let (a, b) = (id(&w, attacker), id(&w, defender));
    w.player = Some(a);
    w.date = start;
    let armor = w.countries[a].armor;
    w.countries[a].infantry = divisions - armor;
    w.declare_war(a, b).unwrap();
    w.set_offensive(a, share);
    let total = w.province_count(b);
    for day in 1..=900 {
        w.step_day();
        if !w.countries[b].alive {
            return (Some(day), w.countries[a].army(), 0.0, total);
        }
        if !w.countries[a].alive {
            break;
        }
    }
    let left = w.province_count(b);
    (None, w.countries[a].army(), w.countries[b].army(), left)
}

#[test]
#[ignore = "отчёт, а не проверка"]
fn report_campaigns() {
    let day = |month| Date {
        year: 1936,
        month,
        day: 1,
    };
    for (a, d, divisions, share, month) in [
        ("GER", "AUT", 60.0, 0.8, 1),
        ("GER", "AUT", 60.0, 0.8, 5),
        ("GER", "AUT", 32.0, 0.6, 5),
        ("GER", "POL", 40.0, 0.7, 5),
        ("GER", "POL", 60.0, 0.7, 5),
        ("GER", "POL", 80.0, 0.7, 5),
        ("GER", "POL", 100.0, 0.7, 9),
        ("GER", "CZE", 60.0, 0.7, 5),
        ("GER", "FRA", 60.0, 0.7, 5),
        ("GER", "FRA", 120.0, 0.7, 5),
        ("GER", "SWI", 60.0, 0.7, 5),
        ("GER", "NED", 60.0, 0.7, 5),
        ("GER", "DEN", 32.0, 0.6, 5),
        ("ITA", "FRA", 80.0, 0.7, 5),
        ("ITA", "YUG", 60.0, 0.7, 5),
        ("SOV", "FIN", 90.0, 0.6, 11),
        ("SOV", "POL", 94.0, 0.6, 5),
        ("SOV", "ROM", 94.0, 0.6, 5),
        ("FRA", "GER", 50.0, 0.6, 5),
        ("HUN", "YUG", 7.0, 0.5, 5),
    ] {
        let (days, mine, theirs, provinces) = campaign(a, d, divisions, share, day(month));
        println!(
            "{a} -> {d}: {divisions} дивизий, {share}, месяц {month}: {} (своих {mine:.0}, чужих {theirs:.0}, провинций врага {provinces})",
            match days {
                Some(d) => format!("победа за {d} дней"),
                None if mine == 0.0 => "нападавший проиграл сам".into(),
                None => "за 900 дней никто не победил".into(),
            },
        );
    }
}

#[test]
#[ignore = "отчёт, а не проверка"]
fn report_ten_years() {
    for seed in 1..=8 {
        let mut w = World::new_1936(seed);
        let mut wars = 0;
        let mut peaces = 0;
        for _ in 0..(365 * 10) {
            let before = w.news.last().map(|n| (n.date, n.text.clone()));
            w.step_day();
            check_world(&w);
            let fresh = w
                .news
                .iter()
                .rev()
                .take_while(|n| Some((n.date, n.text.clone())) != before && n.date == w.date);
            for n in fresh {
                wars += usize::from(n.text.contains("объявляет войну"));
                peaces += usize::from(n.text.contains("заключили мир"));
            }
        }
        let mut rows: Vec<(usize, usize, i32, &str)> = (0..w.countries.len())
            .filter(|&c| w.countries[c].alive)
            .map(|c| {
                let country = &w.countries[c];
                (
                    w.province_count(c),
                    w.area_count(c),
                    country.army() as i32,
                    country.code.as_str(),
                )
            })
            .collect();
        rows.sort_by(|a, b| b.cmp(a));
        println!(
            "зерно {seed}: живы {}, войн {wars}, белых миров {peaces}",
            rows.len()
        );
        let line: Vec<String> = rows
            .iter()
            .take(9)
            .map(|(p, a, army, code)| format!("{code} {p}п/{a}о/{army}д"))
            .collect();
        println!("   {}", line.join(", "));
    }
}

#[test]
#[ignore = "отчёт, а не проверка"]
fn report_speed() {
    use std::time::Instant;
    let mut w = world();
    let pairs = [
        ("GER", "FRA"),
        ("GER", "POL"),
        ("SOV", "POL"),
        ("SOV", "FIN"),
        ("SOV", "ROM"),
        ("ITA", "FRA"),
        ("ITA", "YUG"),
        ("TUR", "SOV"),
        ("GBR", "GER"),
        ("SWE", "NOR"),
    ];
    for (a, b) in pairs {
        let (a, b) = (id(&w, a), id(&w, b));
        if let Err(e) = w.declare_war(a, b) {
            println!("{} и {}: {e}", w.countries[a].name, w.countries[b].name);
        }
    }
    for c in w.countries.iter_mut() {
        c.infantry *= 3.0;
        c.offensive = 0.5;
    }
    let mut worst = 0.0f64;
    let mut most = 0;
    let start = Instant::now();
    for _ in 0..200 {
        let t = Instant::now();
        w.step_day();
        worst = worst.max(t.elapsed().as_secs_f64() * 1000.0);
        most = most.max(w.battles.len());
    }
    let mean = start.elapsed().as_secs_f64() * 1000.0 / 200.0;
    println!("большая война: до {most} боёв, день в среднем {mean:.3} мс, худший {worst:.3} мс");
}
