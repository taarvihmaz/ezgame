//! Мир игры: всё состояние партии и действия игрока.

use std::collections::HashMap;

use serde::Deserialize;

use crate::date::Date;
use crate::map::{MapData, ProvinceId};
use crate::rng::Rng;
use crate::types::*;

pub struct World {
    pub map: MapData,
    pub date: Date,
    /// Сколько дней прошло с начала партии.
    pub day: u32,
    pub countries: Vec<Country>,
    pub provinces: Vec<Province>,
    pub wars: Vec<War>,
    pub battles: Vec<Battle>,
    pub news: Vec<NewsItem>,
    /// Газета для игрока. Пока она есть, игра стоит на паузе.
    pub newspaper: Option<Newspaper>,
    pub player: Option<CountryId>,
    pub(crate) rng: Rng,
}

#[derive(Deserialize)]
struct RawCountry {
    code: String,
    name: String,
    color: [u8; 3],
    leader: String,
    divisions: f32,
    armor: f32,
    aggression: f32,
}

#[derive(Deserialize)]
struct RawStart {
    countries: Vec<RawCountry>,
    forts: HashMap<String, serde_json::Value>,
}

/// Данные, вшитые в игру.
pub const MAP_JSON: &str = include_str!("../../../data/map.json");
pub const START_JSON: &str = include_str!("../../../data/countries_1936.json");

impl World {
    /// Новая партия 1 января 1936 года.
    pub fn new_1936(seed: u64) -> World {
        World::from_data(MAP_JSON, START_JSON, seed).expect("встроенные данные карты")
    }

    pub fn from_data(map_json: &str, start_json: &str, seed: u64) -> Result<World, String> {
        let map = MapData::from_json(map_json)?;
        let start: RawStart =
            serde_json::from_str(start_json).map_err(|e| format!("countries_1936.json: {e}"))?;

        let mut codes: Vec<String> = Vec::new();
        for p in &map.provinces {
            if !codes.contains(&p.country) {
                codes.push(p.country.clone());
            }
        }
        let mut countries = Vec::new();
        for code in &codes {
            let raw = start.countries.iter().find(|c| &c.code == code);
            let capital = map
                .provinces
                .iter()
                .find(|p| &p.country == code && p.capital)
                .or_else(|| map.provinces.iter().find(|p| &p.country == code))
                .map(|p| p.id)
                .unwrap_or(0);
            let population: f32 = map
                .provinces
                .iter()
                .filter(|p| &p.country == code)
                .map(|p| p.population)
                .sum();
            let (name, color, leader, divisions, armor, aggression) = match raw {
                Some(r) => (
                    r.name.clone(),
                    r.color,
                    r.leader.clone(),
                    r.divisions,
                    r.armor,
                    r.aggression,
                ),
                None => (
                    code.clone(),
                    [128, 128, 128],
                    "неизвестен".to_string(),
                    3.0,
                    0.0,
                    0.0,
                ),
            };
            countries.push(Country {
                code: code.clone(),
                name,
                color,
                leader,
                alive: true,
                capital,
                infantry: (divisions - armor).max(0.0),
                armor,
                manpower: population * 1000.0 * 0.005,
                mode: EconomyMode::Peace,
                mode_target: None,
                queue: Vec::new(),
                lines: Vec::new(),
                offensive: 0.0,
                aggression,
            });
        }

        let mut provinces = Vec::new();
        for p in &map.provinces {
            let owner = codes.iter().position(|c| c == &p.country).unwrap();
            let civilian = ((p.industry as f32) * 0.55).round() as u32;
            let civilian = if p.capital { civilian.max(1) } else { civilian };
            let military = p.industry.saturating_sub(civilian);
            let fort = start
                .forts
                .get(&p.name)
                .and_then(|v| v.as_u64())
                .map(|v| (v as u32).min(MAX_FORT))
                .unwrap_or(0);
            provinces.push(Province {
                owner,
                controller: owner,
                civilian,
                military,
                fort,
                garrison: 0.0,
            });
        }

        let mut world = World {
            map,
            date: Date::START,
            day: 0,
            countries,
            provinces,
            wars: Vec::new(),
            battles: Vec::new(),
            news: Vec::new(),
            newspaper: None,
            player: None,
            rng: Rng::new(seed),
        };
        for c in 0..world.countries.len() {
            let mil = world.military_factories(c).floor() as u32;
            if mil > 0 {
                world.countries[c]
                    .lines
                    .push(ProductionLine::new(Equipment::Infantry, mil));
            }
        }
        world.update_garrisons();
        world.add_news("Начало 1936 года. Европа живёт в тревожном мире.".to_string());
        Ok(world)
    }

    pub fn country_by_code(&self, code: &str) -> Option<CountryId> {
        self.countries.iter().position(|c| c.code == code)
    }

    pub fn is_player(&self, c: CountryId) -> bool {
        self.player == Some(c)
    }

    pub(crate) fn add_news(&mut self, text: String) {
        self.news.push(NewsItem {
            date: self.date,
            text,
        });
        if self.news.len() > 200 {
            self.news.remove(0);
        }
    }

    // ---------- показатели ----------

    /// Гражданские заводы страны. Занятые провинции дают половину.
    pub fn civilian_factories(&self, c: CountryId) -> f32 {
        self.provinces
            .iter()
            .filter(|p| p.controller == c)
            .map(|p| {
                if p.owner == c {
                    p.civilian as f32
                } else {
                    p.civilian as f32 * 0.5
                }
            })
            .sum()
    }

    pub fn military_factories(&self, c: CountryId) -> f32 {
        self.provinces
            .iter()
            .filter(|p| p.controller == c)
            .map(|p| {
                if p.owner == c {
                    p.military as f32
                } else {
                    p.military as f32 * 0.5
                }
            })
            .sum()
    }

    /// Гражданские заводы, которые могут строить (остальные делают товары для населения).
    pub fn construction_factories(&self, c: CountryId) -> u32 {
        let mode = self.countries[c].mode;
        (self.civilian_factories(c) * (1.0 - mode.consumer_share())).floor() as u32
    }

    /// Военные заводы, ещё не поставленные ни на одну линию.
    pub fn free_military_factories(&self, c: CountryId) -> u32 {
        let total = self.military_factories(c).floor() as u32;
        let used: u32 = self.countries[c].lines.iter().map(|l| l.factories).sum();
        total.saturating_sub(used)
    }

    /// Мест под заводы в провинции.
    pub fn slots(&self, p: ProvinceId) -> u32 {
        (self.map.provinces[p].industry + 4).max(4)
    }

    /// Занятые места: построенные заводы и заводы в стройке.
    pub fn used_slots(&self, p: ProvinceId) -> u32 {
        let prov = &self.provinces[p];
        let building = self
            .countries
            .iter()
            .flat_map(|c| c.queue.iter())
            .filter(|b| b.province == p && b.kind != BuildKind::Fort)
            .count() as u32;
        prov.civilian + prov.military + building
    }

    pub fn population(&self, c: CountryId) -> f32 {
        self.provinces
            .iter()
            .enumerate()
            .filter(|(_, p)| p.owner == c && p.controller == c)
            .map(|(i, _)| self.map.provinces[i].population)
            .sum()
    }

    pub fn province_count(&self, c: CountryId) -> usize {
        self.provinces.iter().filter(|p| p.controller == c).count()
    }

    pub fn at_war(&self, a: CountryId, b: CountryId) -> bool {
        self.wars
            .iter()
            .any(|w| (w.attacker == a && w.defender == b) || (w.attacker == b && w.defender == a))
    }

    pub fn enemies(&self, c: CountryId) -> Vec<CountryId> {
        self.wars
            .iter()
            .filter(|w| w.involves(c))
            .map(|w| w.other(c))
            .collect()
    }

    /// Страны, с которыми есть общая граница (по суше или через пролив).
    pub fn neighbor_countries(&self, c: CountryId) -> Vec<CountryId> {
        let mut out = Vec::new();
        for (i, p) in self.provinces.iter().enumerate() {
            if p.controller != c {
                continue;
            }
            for (n, _) in self.map.neighbors(i) {
                let other = self.provinces[n].controller;
                if other != c && self.countries[other].alive && !out.contains(&other) {
                    out.push(other);
                }
            }
        }
        out
    }

    /// Военная сила страны с учётом танков.
    pub fn strength(&self, c: CountryId) -> f32 {
        let country = &self.countries[c];
        country.army() * country.quality()
    }

    // ---------- действия игрока (и ИИ) ----------

    pub fn queue_build(
        &mut self,
        c: CountryId,
        kind: BuildKind,
        p: ProvinceId,
    ) -> Result<(), String> {
        let prov = &self.provinces[p];
        if prov.controller != c {
            return Err("Провинция не под вашим контролем".into());
        }
        match kind {
            BuildKind::Fort => {
                let queued = self.countries[c]
                    .queue
                    .iter()
                    .filter(|b| b.province == p && b.kind == BuildKind::Fort)
                    .count();
                if prov.fort + queued as u32 >= MAX_FORT {
                    return Err("Укрепления уже на максимуме".into());
                }
            }
            _ => {
                if prov.owner != c {
                    return Err("Заводы можно строить только на своей земле".into());
                }
                if self.used_slots(p) >= self.slots(p) {
                    return Err("В провинции нет свободных мест".into());
                }
            }
        }
        self.countries[c].queue.push(Construction {
            kind,
            province: p,
            progress: 0.0,
            assigned: 0,
        });
        Ok(())
    }

    pub fn cancel_build(&mut self, c: CountryId, index: usize) {
        if index < self.countries[c].queue.len() {
            self.countries[c].queue.remove(index);
        }
    }

    pub fn move_build_up(&mut self, c: CountryId, index: usize) {
        if index > 0 && index < self.countries[c].queue.len() {
            self.countries[c].queue.swap(index, index - 1);
        }
    }

    /// Начать переход на другой режим экономики. Повышение идёт 45 дней, понижение 15.
    pub fn set_mode(&mut self, c: CountryId, mode: EconomyMode) {
        let country = &mut self.countries[c];
        if mode == country.mode {
            country.mode_target = None;
            return;
        }
        let days = if mode > country.mode { 45 } else { 15 };
        country.mode_target = Some((mode, days));
    }

    pub fn add_line(&mut self, c: CountryId, kind: Equipment) {
        let free = self.free_military_factories(c);
        self.countries[c]
            .lines
            .push(ProductionLine::new(kind, free));
    }

    pub fn remove_line(&mut self, c: CountryId, index: usize) {
        if index < self.countries[c].lines.len() {
            self.countries[c].lines.remove(index);
        }
    }

    pub fn set_line_factories(&mut self, c: CountryId, index: usize, factories: u32) {
        let Some(current) = self.countries[c].lines.get(index).map(|l| l.factories) else {
            return;
        };
        let max = current + self.free_military_factories(c);
        self.countries[c].lines[index].factories = factories.min(max);
    }

    /// Сменить технику на линии: часть накопленной эффективности теряется.
    pub fn set_line_kind(&mut self, c: CountryId, index: usize, kind: Equipment) {
        if let Some(line) = self.countries[c].lines.get_mut(index)
            && line.kind != kind
        {
            line.kind = kind;
            line.efficiency = (line.efficiency * 0.4).max(ProductionLine::START_EFFICIENCY * 0.5);
            line.progress = 0.0;
        }
    }

    pub fn set_offensive(&mut self, c: CountryId, share: f32) {
        self.countries[c].offensive = share.clamp(0.0, 1.0);
    }

    pub fn declare_war(&mut self, a: CountryId, b: CountryId) -> Result<(), String> {
        if a == b || !self.countries[a].alive || !self.countries[b].alive {
            return Err("Нельзя объявить войну".into());
        }
        if self.at_war(a, b) {
            return Err("Война уже идёт".into());
        }
        self.wars.push(War {
            attacker: a,
            defender: b,
            since: self.date,
            since_day: self.day,
        });
        let (an, bn) = (
            self.countries[a].name.clone(),
            self.countries[b].name.clone(),
        );
        self.add_news(format!("{an} объявляет войну: {bn}."));
        for side in [a, b] {
            if !self.is_player(side) && self.countries[side].offensive < 0.1 {
                self.countries[side].offensive = 0.4;
            }
        }
        if self.is_player(b) {
            let leader = self.countries[a].leader.clone();
            self.newspaper = Some(Newspaper {
                date: self.date,
                headline: format!(
                    "{} ОБЪЯВЛЯЕТ ВОЙНУ: {}!",
                    an.to_uppercase(),
                    bn.to_uppercase()
                ),
                text: format!(
                    "Сегодня {leader} объявил войну. Войска противника перешли границу. \
                     Страна должна защищаться: усилить армию, перевести экономику на военные \
                     рельсы и держать фронт."
                ),
            });
        } else if self.is_player(a) {
            self.countries[a].offensive = self.countries[a].offensive.max(0.5);
        }
        self.update_garrisons();
        Ok(())
    }

    /// Белый мир: каждый получает свои провинции обратно.
    pub fn make_peace(&mut self, a: CountryId, b: CountryId) {
        self.wars.retain(|w| {
            !((w.attacker == a && w.defender == b) || (w.attacker == b && w.defender == a))
        });
        for p in self.provinces.iter_mut() {
            if (p.owner == a && p.controller == b) || (p.owner == b && p.controller == a) {
                p.controller = p.owner;
            }
        }
        let provinces = &self.provinces;
        self.battles.retain(|bt| {
            let def = provinces[bt.target].controller;
            !((bt.attacker == a && def == b) || (bt.attacker == b && def == a))
        });
        let (an, bn) = (
            self.countries[a].name.clone(),
            self.countries[b].name.clone(),
        );
        self.add_news(format!(
            "{an} и {bn} заключили мир. Границы вернулись к довоенным."
        ));
        self.update_garrisons();
    }

    /// Игрок предлагает мир ИИ. ИИ соглашается, если не выигрывает войну.
    pub fn offer_peace(&mut self, from: CountryId, to: CountryId) -> bool {
        let Some(war) = self
            .wars
            .iter()
            .find(|w| w.involves(from) && w.involves(to))
        else {
            return false;
        };
        if self.day - war.since_day < 30 {
            return false;
        }
        let lost = self
            .provinces
            .iter()
            .filter(|p| p.owner == to && p.controller == from)
            .count();
        let gained = self
            .provinces
            .iter()
            .filter(|p| p.owner == from && p.controller == to)
            .count();
        let accept =
            lost > gained || (lost == gained && self.strength(to) <= self.strength(from) * 1.1);
        if accept {
            self.make_peace(from, to);
        }
        accept
    }

    // ---------- ход времени ----------

    /// Прожить один день.
    pub fn step_day(&mut self) {
        self.date = self.date.next();
        self.day += 1;
        self.step_modes();
        self.step_construction();
        self.step_production();
        if self.date.day == 1 {
            self.step_manpower();
            crate::ai::monthly(self);
        }
        crate::war::step(self);
    }

    fn step_modes(&mut self) {
        for c in self.countries.iter_mut() {
            if let Some((mode, days)) = c.mode_target {
                if days <= 1 {
                    c.mode = mode;
                    c.mode_target = None;
                } else {
                    c.mode_target = Some((mode, days - 1));
                }
            }
        }
    }

    fn step_construction(&mut self) {
        for c in 0..self.countries.len() {
            if !self.countries[c].alive {
                continue;
            }
            let mut free = self.construction_factories(c);
            let speed = self.countries[c].mode.construction_speed();
            let mut finished = Vec::new();
            for (i, b) in self.countries[c].queue.iter_mut().enumerate() {
                let n = free.min(MAX_FACTORIES_PER_PROJECT);
                free -= n;
                b.assigned = n;
                b.progress += n as f32 * speed;
                if b.progress >= b.kind.cost() {
                    finished.push(i);
                }
            }
            for &i in finished.iter().rev() {
                let b = self.countries[c].queue.remove(i);
                let prov = &mut self.provinces[b.province];
                if prov.controller != c {
                    continue; // провинцию потеряли, стройка пропала
                }
                match b.kind {
                    BuildKind::CivilianFactory => prov.civilian += 1,
                    BuildKind::MilitaryFactory => prov.military += 1,
                    BuildKind::Fort => prov.fort = (prov.fort + 1).min(MAX_FORT),
                }
            }
            // если завод на линии потерян, снимаем его с линий
            let total = self.military_factories(c).floor() as u32;
            let mut used: u32 = self.countries[c].lines.iter().map(|l| l.factories).sum();
            for line in self.countries[c].lines.iter_mut().rev() {
                if used <= total {
                    break;
                }
                let cut = (used - total).min(line.factories);
                line.factories -= cut;
                used -= cut;
            }
        }
    }

    fn step_production(&mut self) {
        for country in self.countries.iter_mut() {
            if !country.alive {
                continue;
            }
            let output = country.mode.military_output();
            for line in country.lines.iter_mut() {
                if line.factories == 0 {
                    continue;
                }
                line.progress += line.factories as f32 * line.efficiency * output;
                line.efficiency += (1.0 - line.efficiency) * 0.01;
                let cost = line.kind.cost();
                while line.progress >= cost {
                    if country.manpower < MEN_PER_DIVISION {
                        line.progress = cost; // ждём призывников
                        break;
                    }
                    line.progress -= cost;
                    country.manpower -= MEN_PER_DIVISION;
                    match line.kind {
                        Equipment::Infantry => country.infantry += 1.0,
                        Equipment::Armor => country.armor += 1.0,
                    }
                }
            }
        }
    }

    fn step_manpower(&mut self) {
        for c in 0..self.countries.len() {
            if !self.countries[c].alive {
                continue;
            }
            let pop = self.population(c);
            let rate = self.countries[c].mode.manpower_per_year();
            self.countries[c].manpower += pop * 1000.0 * rate / 12.0;
        }
    }

    /// Раскладывает армию по провинциям: больше всего на фронте.
    pub fn update_garrisons(&mut self) {
        let n = self.countries.len();
        let mut weights = vec![0.0f32; self.provinces.len()];
        let mut totals = vec![0.0f32; n];
        for (i, p) in self.provinces.iter().enumerate() {
            let c = p.controller;
            let mut w: f32 = 1.0;
            for (nb, by_sea) in self.map.neighbors(i) {
                let other = self.provinces[nb].controller;
                if other == c {
                    continue;
                }
                if self.at_war(c, other) {
                    w = w.max(if by_sea { 3.0 } else { 6.0 });
                } else {
                    w = w.max(1.5);
                }
            }
            weights[i] = w;
            totals[c] += w;
        }
        for (i, p) in self.provinces.iter_mut().enumerate() {
            let country = &self.countries[p.controller];
            let at_war = self.wars.iter().any(|w| w.involves(p.controller));
            let share = if at_war { 1.0 - country.offensive } else { 1.0 };
            let pool = country.army() * share;
            p.garrison = if totals[p.controller] > 0.0 {
                pool * weights[i] / totals[p.controller]
            } else {
                0.0
            };
        }
    }
}
