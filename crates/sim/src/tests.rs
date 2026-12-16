use crate::*;

fn world() -> World {
    World::new_1936(42)
}

fn id(w: &World, code: &str) -> CountryId {
    w.country_by_code(code).unwrap()
}

fn province(w: &World, name: &str) -> ProvinceId {
    w.map.provinces.iter().position(|p| p.name == name).unwrap()
}

#[test]
fn map_and_countries_load() {
    let w = world();
    assert_eq!(w.map.provinces.len(), 218);
    assert_eq!(w.countries.len(), 30);
    let ger = id(&w, "GER");
    assert_eq!(w.countries[ger].name, "Германия");
    assert_eq!(w.map.provinces[w.countries[ger].capital].name, "Берлин");
    assert!(w.civilian_factories(ger) > 20.0);
    assert!(w.military_factories(ger) > 20.0);
    assert_eq!(w.provinces[province(&w, "Лотарингия")].fort, 4);
    // у каждой провинции есть сосед
    for p in &w.map.provinces {
        assert!(
            !p.land_neighbors.is_empty() || !p.sea_neighbors.is_empty(),
            "{}",
            p.name
        );
    }
}

#[test]
fn construction_uses_at_most_ten_factories() {
    let mut w = world();
    let ger = id(&w, "GER");
    w.player = Some(ger);
    let ruhr = province(&w, "Рур");
    w.countries[ger].queue.clear();
    w.queue_build(ger, BuildKind::CivilianFactory, ruhr)
        .unwrap();
    w.queue_build(ger, BuildKind::MilitaryFactory, ruhr)
        .unwrap();
    let before = w.provinces[ruhr].civilian;
    w.step_day();
    let q = &w.countries[ger].queue;
    assert_eq!(q[0].assigned, 10);
    let free = w.construction_factories(ger);
    assert_eq!(q[1].assigned, (free - 10).min(10));
    for _ in 0..80 {
        w.step_day();
    }
    assert_eq!(
        w.provinces[ruhr].civilian,
        before + 1,
        "за 80 дней 10 заводов строят завод"
    );
}

#[test]
fn production_lines_make_divisions_and_learn() {
    let mut w = world();
    let ger = id(&w, "GER");
    w.player = Some(ger);
    let army = w.countries[ger].army();
    let eff = w.countries[ger].lines[0].efficiency;
    for _ in 0..60 {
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
fn economy_mode_switch_takes_time() {
    let mut w = world();
    let fra = id(&w, "FRA");
    w.player = Some(fra);
    w.set_mode(fra, EconomyMode::War);
    for _ in 0..44 {
        w.step_day();
    }
    assert_eq!(w.countries[fra].mode, EconomyMode::Peace);
    w.step_day();
    assert_eq!(w.countries[fra].mode, EconomyMode::War);
}

#[test]
fn war_moves_the_border_and_ends_in_capitulation() {
    let mut w = world();
    let ger = id(&w, "GER");
    let aut = id(&w, "AUT");
    w.player = Some(ger);
    w.countries[ger].infantry = 60.0;
    let before = w.province_count(ger);
    w.declare_war(ger, aut).unwrap();
    w.set_offensive(ger, 0.8);
    let mut days = 0;
    while w.countries[aut].alive && days < 400 {
        w.step_day();
        days += 1;
    }
    assert!(!w.countries[aut].alive, "Австрия должна сдаться");
    assert!(w.province_count(ger) >= before + 3);
    assert!(w.wars.is_empty());
    let vienna = province(&w, "Вена");
    assert_eq!(w.provinces[vienna].owner, ger);
}

#[test]
fn war_against_player_pauses_with_newspaper() {
    let mut w = world();
    let ger = id(&w, "GER");
    let cze = id(&w, "CZE");
    w.player = Some(cze);
    w.declare_war(ger, cze).unwrap();
    let paper = w.newspaper.as_ref().expect("газета");
    assert!(paper.headline.contains("ГЕРМАНИЯ"));
}

#[test]
fn white_peace_returns_provinces() {
    let mut w = world();
    let fra = id(&w, "FRA");
    let bel = id(&w, "BEL");
    w.player = Some(fra);
    w.declare_war(fra, bel).unwrap();
    let liege = province(&w, "Льеж");
    w.provinces[liege].controller = fra;
    for _ in 0..40 {
        w.step_day();
        if !w.countries[bel].alive {
            return;
        }
    }
    let accepted = w.offer_peace(fra, bel);
    assert!(accepted);
    assert_eq!(w.provinces[liege].controller, bel);
    assert!(!w.at_war(fra, bel));
}

#[test]
fn same_seed_same_history() {
    let run = |seed| {
        let mut w = World::new_1936(seed);
        w.player = w.country_by_code("SWE");
        for _ in 0..(365 * 3) {
            w.step_day();
            w.newspaper = None;
        }
        let owners: Vec<usize> = w.provinces.iter().map(|p| p.controller).collect();
        let armies: Vec<i64> = w
            .countries
            .iter()
            .map(|c| (c.army() * 100.0) as i64)
            .collect();
        (owners, armies, w.news.len())
    };
    assert_eq!(run(7), run(7));
}

#[test]
fn ai_lives_ten_years_without_breaking() {
    let mut w = World::new_1936(1);
    w.player = w.country_by_code("SWI");
    for _ in 0..(365 * 10) {
        w.step_day();
        w.newspaper = None;
        for c in &w.countries {
            assert!(c.army().is_finite() && c.army() >= 0.0);
            assert!(c.manpower.is_finite());
        }
    }
    let wars_happened = w.news.iter().any(|n| n.text.contains("объявляет войну"));
    assert!(wars_happened, "ИИ должен иногда воевать");
    let alive = w.countries.iter().filter(|c| c.alive).count();
    println!("через 10 лет живы {alive} стран из 30");
    for n in &w.news {
        println!("{} — {}", n.date.text(), n.text);
    }
}
