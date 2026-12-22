//! Мир игры: всё состояние партии и действия игрока.

use serde::Deserialize;

use crate::date::Date;
use crate::map::{AreaId, MapData, ProvinceId};
use crate::regions::Regions;
use crate::rng::Rng;
use crate::types::*;

pub struct World {
    pub map: MapData,
    pub date: Date,
    /// Сколько дней прошло с начала партии.
    pub day: u32,
    pub countries: Vec<Country>,
    /// Области: экономика.
    pub areas: Vec<Area>,
    /// Провинции: война.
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
}

/// Сколько дней страна приходит в себя после войны.
const REST_DAYS: u32 = 365;

/// Данные, вшитые в игру.
pub const MAP_JSON: &str = include_str!("../../../data/map.json");
pub const START_JSON: &str = include_str!("../../../data/countries_1936.json");
pub const REGIONS_JSON: &str = include_str!("../../../data/regions_1936.json");

impl World {
    /// Новая партия 1 января 1936 года.
    pub fn new_1936(seed: u64) -> World {
        World::from_data(MAP_JSON, START_JSON, REGIONS_JSON, seed).expect("встроенные данные карты")
    }

    pub fn from_data(
        map_json: &str,
        start_json: &str,
        regions_json: &str,
        seed: u64,
    ) -> Result<World, String> {
        let mut map = MapData::from_json(map_json)?;
        let regions = Regions::from_json(regions_json, &map)?;
        for a in &mut map.areas {
            a.industry = regions.industry[a.id];
            a.unit = regions.units[a.id].clone();
        }
        let start: RawStart =
            serde_json::from_str(start_json).map_err(|e| format!("countries_1936.json: {e}"))?;

        let mut codes: Vec<String> = Vec::new();
        for a in &map.areas {
            if !codes.contains(&a.country) {
                codes.push(a.country.clone());
            }
        }
        let mut countries = Vec::new();
        for code in &codes {
            let raw = start.countries.iter().find(|c| &c.code == code);
            let own = || map.areas.iter().filter(|a| &a.country == code);
            let capital = own()
                .find(|a| a.capital)
                .or_else(|| own().next())
                .map(|a| a.seat)
                .unwrap_or(0);
            let population: f32 = own().map(|a| regions.population[a.id]).sum();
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
                attack_orders: Vec::new(),
                reinforce_orders: Vec::new(),
                rest_until: 0,
            });
        }

        let mut areas = Vec::new();
        for a in &map.areas {
            let owner = codes.iter().position(|c| c == &a.country).unwrap();
            let civilian = ((a.industry as f32) * 0.55).round() as u32;
            let civilian = if a.capital { civilian.max(1) } else { civilian };
            areas.push(Area {
                owner,
                controller: owner,
                population: regions.population[a.id],
                civilian,
                military: a.industry.saturating_sub(civilian),
                infrastructure: regions.infrastructure[a.id],
                resources: regions.resources[a.id],
            });
        }
        let mut provinces: Vec<Province> = map
            .provinces
            .iter()
            .map(|p| Province {
                controller: areas[p.area].owner,
                fort: 0,
                fort_name: None,
                garrison: 0.0,
            })
            .collect();
        for (p, level, name) in regions.forts {
            if level > provinces[p].fort {
                provinces[p].fort = level;
                provinces[p].fort_name = Some(name);
            }
        }

        let mut world = World {
            map,
            date: Date::START,
            day: 0,
            countries,
            areas,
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

    /// Законный владелец провинции: тот, кому принадлежит её область.
    pub fn owner_of(&self, p: ProvinceId) -> CountryId {
        self.areas[self.map.provinces[p].area].owner
    }

    /// Провинцию держит не её законный владелец.
    pub fn is_occupied(&self, p: ProvinceId) -> bool {
        self.owner_of(p) != self.provinces[p].controller
    }

    /// Сколько провинций области держит страна.
    pub fn held_in_area(&self, a: AreaId, c: CountryId) -> usize {
        self.map.areas[a]
            .provinces
            .iter()
            .filter(|&&p| self.provinces[p].controller == c)
            .count()
    }

    /// За область идёт борьба: часть провинций у одних, часть у других.
    pub fn area_contested(&self, a: AreaId) -> bool {
        self.held_in_area(a, self.areas[a].controller) < self.map.areas[a].provinces.len()
    }

    fn factories(&self, c: CountryId, count: impl Fn(&Area) -> u32) -> f32 {
        self.areas
            .iter()
            .filter(|a| a.controller == c)
            .map(|a| count(a) as f32 * if a.owner == c { 1.0 } else { 0.5 })
            .sum::<f32>()
            + 0.0 // пустая сумма это -0.0, на экране был бы минус
    }

    /// Гражданские заводы страны. Занятые области дают половину.
    pub fn civilian_factories(&self, c: CountryId) -> f32 {
        self.factories(c, |a| a.civilian)
    }

    pub fn military_factories(&self, c: CountryId) -> f32 {
        self.factories(c, |a| a.military)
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

    /// Мест под заводы в области: больше там, где развиты промышленность и дороги.
    pub fn slots(&self, a: AreaId) -> u32 {
        self.map.areas[a].industry + 2 + self.areas[a].infrastructure
    }

    /// Занятые места: построенные заводы и заводы в стройке.
    pub fn used_slots(&self, a: AreaId) -> u32 {
        let building = self
            .countries
            .iter()
            .flat_map(|c| c.queue.iter())
            .filter(|b| {
                self.map.provinces[b.province].area == a
                    && matches!(
                        b.kind,
                        BuildKind::CivilianFactory | BuildKind::MilitaryFactory
                    )
            })
            .count() as u32;
        self.areas[a].factories() + building
    }

    /// Во сколько обойдётся стройка здесь, в «заводо-днях»: рельеф дороже или дешевле,
    /// хорошие дороги ускоряют (уровень 3 это обычная цена).
    pub fn build_cost(&self, kind: BuildKind, p: ProvinceId) -> f32 {
        let def = &self.map.provinces[p];
        let terrain = if kind.for_province() {
            def.terrain.build_cost()
        } else {
            self.map.area_build_cost(def.area)
        };
        let roads = 0.7 + 0.1 * self.areas[def.area].infrastructure as f32;
        kind.cost() * terrain / roads
    }

    pub fn population(&self, c: CountryId) -> f32 {
        self.areas
            .iter()
            .filter(|a| a.owner == c && a.controller == c)
            .map(|a| a.population)
            .sum::<f32>()
            + 0.0
    }

    /// Сколько тысяч человек в год даёт армии область при нынешнем курсе страны.
    pub fn area_manpower_per_year(&self, a: AreaId) -> f32 {
        let area = &self.areas[a];
        if area.occupied() {
            return 0.0;
        }
        let rate = self.countries[area.owner].mode.manpower_per_year();
        area.population * 1000.0 * rate
    }

    pub fn province_count(&self, c: CountryId) -> usize {
        self.provinces.iter().filter(|p| p.controller == c).count()
    }

    pub fn area_count(&self, c: CountryId) -> usize {
        self.areas.iter().filter(|a| a.controller == c).count()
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
        let mut out: Vec<CountryId> = Vec::new();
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
        let a = self.map.provinces[p].area;
        let queued = |what: BuildKind| {
            self.countries[c]
                .queue
                .iter()
                .filter(|b| b.kind == what)
                .filter(|b| {
                    if what.for_province() {
                        b.province == p
                    } else {
                        self.map.provinces[b.province].area == a
                    }
                })
                .count() as u32
        };
        match kind {
            BuildKind::Fort => {
                if self.provinces[p].controller != c {
                    return Err("Провинция не под вашим контролем".into());
                }
                if self.provinces[p].fort + queued(kind) >= MAX_FORT {
                    return Err("Укрепления уже на максимуме".into());
                }
            }
            BuildKind::Infrastructure => {
                if self.areas[a].controller != c {
                    return Err("Область не под вашим контролем".into());
                }
                if self.areas[a].infrastructure + queued(kind) >= MAX_INFRASTRUCTURE {
                    return Err("Инфраструктура уже на максимуме".into());
                }
            }
            BuildKind::CivilianFactory | BuildKind::MilitaryFactory => {
                if self.areas[a].controller != c {
                    return Err("Область не под вашим контролем".into());
                }
                if self.areas[a].owner != c {
                    return Err("Заводы можно строить только на своей земле".into());
                }
                if self.used_slots(a) >= self.slots(a) {
                    return Err("В области нет свободных мест под заводы".into());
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
        if country
            .mode_target
            .is_some_and(|(target, _)| target == mode)
        {
            return; // переход уже идёт, второй раз срок не начинаем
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

    /// Приказ атаковать провинцию в первую очередь (или отмена приказа).
    pub fn toggle_attack_order(&mut self, c: CountryId, p: ProvinceId) -> Result<(), String> {
        if let Some(i) = self.countries[c].attack_orders.iter().position(|&x| x == p) {
            self.countries[c].attack_orders.remove(i);
            return Ok(());
        }
        if !self.at_war(c, self.provinces[p].controller) {
            return Err("С этой страной нет войны".into());
        }
        if !self
            .map
            .neighbors(p)
            .any(|(n, _)| self.provinces[n].controller == c)
        {
            return Err("Рядом нет ваших войск".into());
        }
        self.countries[c].attack_orders.push(p);
        Ok(())
    }

    /// Приказ стянуть в провинцию больше дивизий (или отмена приказа).
    pub fn toggle_reinforce_order(&mut self, c: CountryId, p: ProvinceId) -> Result<(), String> {
        if let Some(i) = self.countries[c]
            .reinforce_orders
            .iter()
            .position(|&x| x == p)
        {
            self.countries[c].reinforce_orders.remove(i);
        } else if self.provinces[p].controller != c {
            return Err("Провинция не под вашим контролем".into());
        } else {
            self.countries[c].reinforce_orders.push(p);
        }
        self.update_garrisons();
        Ok(())
    }

    pub fn declare_war(&mut self, a: CountryId, b: CountryId) -> Result<(), String> {
        if a == b || !self.countries[a].alive || !self.countries[b].alive {
            return Err("Нельзя объявить войну".into());
        }
        if self.at_war(a, b) {
            return Err("Война уже идёт".into());
        }
        if !self.neighbor_countries(a).contains(&b) {
            return Err("Общей границы нет: воевать можно только с соседями".into());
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
            if !self.is_player(side) {
                self.countries[side].offensive = crate::ai::offensive_share(self, side);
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

    /// Кончает войны, которые подходят под условие; их участникам нужна передышка.
    pub(crate) fn end_wars(&mut self, over: impl Fn(&War) -> bool) {
        for w in self.wars.iter().filter(|w| over(w)) {
            for side in [w.attacker, w.defender] {
                self.countries[side].rest_until = self.day + REST_DAYS;
            }
        }
        self.wars.retain(|w| !over(w));
    }

    /// Белый мир: каждый получает свои провинции обратно.
    pub fn make_peace(&mut self, a: CountryId, b: CountryId) {
        self.end_wars(|w| w.involves(a) && w.involves(b));
        for p in 0..self.provinces.len() {
            let owner = self.owner_of(p);
            let holder = self.provinces[p].controller;
            if (owner == a && holder == b) || (owner == b && holder == a) {
                self.provinces[p].controller = owner;
            }
        }
        self.update_area_control();
        crate::war::drop_stale_battles(self);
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
        let held = |owner: CountryId, holder: CountryId| {
            (0..self.provinces.len())
                .filter(|&p| self.owner_of(p) == owner && self.provinces[p].controller == holder)
                .count()
        };
        let lost = held(to, from);
        let gained = held(from, to);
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

    /// Область переходит к новому хозяину целиком, когда прежний потерял в ней
    /// последнюю провинцию. Если её заняли несколько стран, хозяин тот, у кого больше.
    /// Возвращает перемены: (область, кто управлял, кто управляет теперь).
    pub(crate) fn update_area_control(&mut self) -> Vec<(AreaId, CountryId, CountryId)> {
        let mut changes = Vec::new();
        for a in 0..self.areas.len() {
            let current = self.areas[a].controller;
            if self.held_in_area(a, current) > 0 {
                continue;
            }
            let winner = self.map.areas[a]
                .provinces
                .iter()
                .map(|&p| self.provinces[p].controller)
                .max_by_key(|&c| (self.held_in_area(a, c), std::cmp::Reverse(c)));
            if let Some(winner) = winner {
                self.areas[a].controller = winner;
                changes.push((a, current, winner));
            }
        }
        changes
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

    /// Стройки на потерянной земле пропадают сразу и не занимают заводы.
    fn drop_lost_sites(&mut self, c: CountryId) {
        let (map, areas, provinces) = (&self.map, &self.areas, &self.provinces);
        self.countries[c].queue.retain(|b| {
            let holder = if b.kind.for_province() {
                provinces[b.province].controller
            } else {
                areas[map.provinces[b.province].area].controller
            };
            holder == c
        });
    }

    fn step_construction(&mut self) {
        for c in 0..self.countries.len() {
            if !self.countries[c].alive {
                continue;
            }
            self.drop_lost_sites(c);
            let mut free = self.construction_factories(c);
            let speed = self.countries[c].mode.construction_speed();
            let mut finished = Vec::new();
            let costs: Vec<f32> = self.countries[c]
                .queue
                .iter()
                .map(|b| self.build_cost(b.kind, b.province))
                .collect();
            for (i, b) in self.countries[c].queue.iter_mut().enumerate() {
                let n = free.min(MAX_FACTORIES_PER_PROJECT);
                free -= n;
                b.assigned = n;
                b.progress += n as f32 * speed;
                if b.progress >= costs[i] {
                    finished.push(i);
                }
            }
            for &i in finished.iter().rev() {
                let b = self.countries[c].queue.remove(i);
                let area = &mut self.areas[self.map.provinces[b.province].area];
                let prov = &mut self.provinces[b.province];
                match b.kind {
                    BuildKind::CivilianFactory => area.civilian += 1,
                    BuildKind::MilitaryFactory => area.military += 1,
                    BuildKind::Infrastructure => {
                        area.infrastructure = (area.infrastructure + 1).min(MAX_INFRASTRUCTURE)
                    }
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

    /// Раскладывает армию по провинциям: больше всего на фронте, в тылу почти никого.
    pub fn update_garrisons(&mut self) {
        let n = self.countries.len();
        // кто с кем воюет, чтобы не перебирать войны для каждой границы
        let mut hostile = vec![false; n * n];
        for w in &self.wars {
            hostile[w.attacker * n + w.defender] = true;
            hostile[w.defender * n + w.attacker] = true;
        }
        // доля сил в наступлении уходит из гарнизонов, только если есть кого штурмовать
        let mut attacking = vec![false; n];
        for b in &self.battles {
            attacking[b.attacker] = true;
        }
        let mut weights = vec![0.0f32; self.provinces.len()];
        let mut totals = vec![0.0f32; n];
        for (i, p) in self.provinces.iter().enumerate() {
            let c = p.controller;
            let mut w: f32 = 0.3;
            for (nb, by_sea) in self.map.neighbors(i) {
                let other = self.provinces[nb].controller;
                if other == c {
                    continue;
                }
                w = w.max(match (hostile[c * n + other], by_sea) {
                    (true, false) => 6.0,
                    (true, true) => 2.5,
                    (false, _) => 0.9,
                });
            }
            let country = &self.countries[c];
            if country.capital == i {
                w = w.max(1.0) * 1.5;
            }
            if country.reinforce_orders.contains(&i) {
                w = w.max(1.0) * 3.0;
            }
            weights[i] = w;
            totals[c] += w;
        }
        for (i, p) in self.provinces.iter_mut().enumerate() {
            let country = &self.countries[p.controller];
            let share = if attacking[p.controller] {
                1.0 - country.offensive
            } else {
                1.0
            };
            p.garrison = if totals[p.controller] > 0.0 {
                country.army() * share * weights[i] / totals[p.controller]
            } else {
                0.0
            };
        }
    }
}
