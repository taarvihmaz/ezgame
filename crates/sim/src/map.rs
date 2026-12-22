//! Карта: сетка клеток, области и провинции. Читается из data/map.json
//! (его делает tools/build-map.mjs).
//!
//! Провинция отвечает за войну (рельеф, реки, укрепления, бои), область
//! объединяет несколько провинций и отвечает за экономику (задача 1 в Linear).

use serde::Deserialize;

/// Клетка моря.
pub const SEA: i16 = -1;
/// Клетка суши вне игры (страны, которых нет в списке).
pub const NEUTRAL_LAND: i16 = -2;

pub type ProvinceId = usize;
pub type AreaId = usize;

/// Рельеф провинции. Все числа из таблицы задачи 19 в Linear.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Terrain {
    Plains,
    Forest,
    Mountains,
    Marsh,
    City,
    Desert,
}

impl Terrain {
    pub const ALL: [Terrain; 6] = [
        Terrain::Plains,
        Terrain::Forest,
        Terrain::Mountains,
        Terrain::Marsh,
        Terrain::City,
        Terrain::Desert,
    ];

    fn from_code(code: &str) -> Option<Terrain> {
        Some(match code {
            "p" => Terrain::Plains,
            "f" => Terrain::Forest,
            "m" => Terrain::Mountains,
            "s" => Terrain::Marsh,
            "c" => Terrain::City,
            "d" => Terrain::Desert,
            _ => return None,
        })
    }

    pub fn name(self) -> &'static str {
        match self {
            Terrain::Plains => "равнина",
            Terrain::Forest => "лес",
            Terrain::Mountains => "горы",
            Terrain::Marsh => "болота",
            Terrain::City => "город",
            Terrain::Desert => "пустыня",
        }
    }

    /// Во сколько раз сильнее обороняющийся.
    pub fn defense(self) -> f32 {
        match self {
            Terrain::Plains => 1.0,
            Terrain::Forest => 1.2,
            Terrain::Mountains => 1.4,
            Terrain::Marsh => 1.15,
            Terrain::City => 1.5,
            Terrain::Desert => 1.0,
        }
    }

    /// Насколько быстро войска идут по такой местности.
    pub fn speed(self) -> f32 {
        match self {
            Terrain::Plains => 1.0,
            Terrain::Forest => 0.7,
            Terrain::Mountains => 0.5,
            Terrain::Marsh => 0.45,
            Terrain::City => 0.8,
            Terrain::Desert => 0.8,
        }
    }

    /// Насколько полезны танки.
    pub fn tanks(self) -> f32 {
        match self {
            Terrain::Plains => 1.0,
            Terrain::Forest => 0.6,
            Terrain::Mountains => 0.3,
            Terrain::Marsh => 0.25,
            Terrain::City => 0.6,
            Terrain::Desert => 0.9,
        }
    }

    /// Во сколько раз дороже строить.
    pub fn build_cost(self) -> f32 {
        match self {
            Terrain::Plains => 1.0,
            Terrain::Forest => 1.3,
            Terrain::Mountains => 2.0,
            Terrain::Marsh => 2.5,
            Terrain::City => 0.7,
            Terrain::Desert => 1.5,
        }
    }
}

/// Область: экономика. Население, заводы, ресурсы, инфраструктура.
#[derive(Clone, Debug)]
pub struct AreaDef {
    pub id: AreaId,
    pub name: String,
    /// Код страны-владельца на 1936 год.
    pub country: String,
    /// Промышленность 0..10: сколько заводов стоит в 1936 году.
    pub industry: u32,
    /// Какая это административная единица 1936 года, например «Познанское воеводство».
    pub unit: String,
    /// Столичная область страны.
    pub capital: bool,
    /// Клетка для подписи.
    pub label: (u32, u32),
    pub cells: u32,
    /// Главная провинция области (город, если он есть).
    pub seat: ProvinceId,
    pub provinces: Vec<ProvinceId>,
}

/// Провинция: тактика. Рельеф, реки на границе, соседи.
#[derive(Clone, Debug)]
pub struct ProvinceDef {
    pub id: ProvinceId,
    pub area: AreaId,
    pub terrain: Terrain,
    /// Название города, если провинция это город.
    pub city: Option<String>,
    /// Клетка для подписи.
    pub label: (u32, u32),
    pub cells: u32,
    /// Есть выход к морю.
    pub coastal: bool,
    /// Долгота и широта: от них зависит, насколько сурова зима.
    pub lon: f32,
    pub lat: f32,
    /// Соседи по суше.
    pub land_neighbors: Vec<ProvinceId>,
    /// Те из соседей по суше, граница с которыми идёт по реке.
    pub river_neighbors: Vec<ProvinceId>,
    /// Соседи через пролив или море (десант).
    pub sea_neighbors: Vec<ProvinceId>,
}

#[derive(Clone, Debug)]
pub struct MapData {
    pub cols: u32,
    pub rows: u32,
    /// Номер провинции для каждой клетки, или SEA / NEUTRAL_LAND.
    pub cells: Vec<i16>,
    /// Клетки, по которым течёт река.
    pub river: Vec<bool>,
    pub areas: Vec<AreaDef>,
    pub provinces: Vec<ProvinceDef>,
}

#[derive(Deserialize)]
struct RawArea {
    id: usize,
    name: String,
    country: String,
    capital: bool,
    cx: u32,
    cy: u32,
    ncells: u32,
    seat: usize,
    provinces: Vec<usize>,
}

#[derive(Deserialize)]
struct RawProvince {
    id: usize,
    area: usize,
    terr: String,
    city: Option<String>,
    cx: u32,
    cy: u32,
    ncells: u32,
    coastal: bool,
    neighbors: Vec<usize>,
    rivers: Vec<usize>,
}

#[derive(Deserialize)]
struct RawMap {
    cols: u32,
    rows: u32,
    lon0: f32,
    lat1: f32,
    dlon: f32,
    dlat: f32,
    areas: Vec<RawArea>,
    provinces: Vec<RawProvince>,
    links: Vec<[usize; 3]>,
    rle: Vec<i32>,
    river: Vec<i32>,
}

fn unpack(rle: &[i32], expected: usize) -> Result<Vec<i16>, String> {
    let mut out = Vec::with_capacity(expected);
    for &[value, count] in rle.as_chunks::<2>().0 {
        out.extend(std::iter::repeat_n(value as i16, count as usize));
    }
    if out.len() != expected {
        return Err(format!("map.json: клеток {} вместо {expected}", out.len()));
    }
    Ok(out)
}

impl MapData {
    pub fn from_json(text: &str) -> Result<MapData, String> {
        let raw: RawMap = serde_json::from_str(text).map_err(|e| format!("map.json: {e}"))?;
        let total = (raw.cols * raw.rows) as usize;
        let cells = unpack(&raw.rle, total)?;
        let river = unpack(&raw.river, total)?.iter().map(|&v| v != 0).collect();

        let mut areas = Vec::with_capacity(raw.areas.len());
        for (i, a) in raw.areas.into_iter().enumerate() {
            if a.id != i || a.provinces.is_empty() {
                return Err(format!("map.json: область {} записана неверно", a.name));
            }
            areas.push(AreaDef {
                id: a.id,
                name: a.name,
                country: a.country,
                // единица и промышленность приходят из regions_1936.json
                industry: 0,
                unit: String::new(),
                capital: a.capital,
                label: (a.cx, a.cy),
                cells: a.ncells,
                seat: a.seat,
                provinces: a.provinces,
            });
        }
        let mut provinces = Vec::with_capacity(raw.provinces.len());
        for (i, p) in raw.provinces.into_iter().enumerate() {
            if p.id != i || p.area >= areas.len() {
                return Err(format!("map.json: провинция {} записана неверно", p.id));
            }
            let terrain = Terrain::from_code(&p.terr)
                .ok_or_else(|| format!("map.json: неизвестный рельеф {}", p.terr))?;
            provinces.push(ProvinceDef {
                id: p.id,
                area: p.area,
                terrain,
                city: p.city,
                label: (p.cx, p.cy),
                cells: p.ncells,
                coastal: p.coastal,
                lon: raw.lon0 + (p.cx as f32 + 0.5) * raw.dlon,
                lat: raw.lat1 - (p.cy as f32 + 0.5) * raw.dlat,
                land_neighbors: p.neighbors,
                river_neighbors: p.rivers,
                sea_neighbors: Vec::new(),
            });
        }
        for [a, b, _days] in raw.links {
            for (x, y) in [(a, b), (b, a)] {
                let known = provinces[x].land_neighbors.contains(&y)
                    || provinces[x].sea_neighbors.contains(&y);
                if !known {
                    provinces[x].sea_neighbors.push(y);
                }
            }
        }
        Ok(MapData {
            cols: raw.cols,
            rows: raw.rows,
            cells,
            river,
            areas,
            provinces,
        })
    }

    /// Провинция в клетке (x, y), если там суша в игре.
    pub fn province_at(&self, x: i32, y: i32) -> Option<ProvinceId> {
        if x < 0 || y < 0 || x >= self.cols as i32 || y >= self.rows as i32 {
            return None;
        }
        let v = self.cells[(y as u32 * self.cols + x as u32) as usize];
        (v >= 0).then_some(v as ProvinceId)
    }

    /// Область, в которую входит провинция.
    pub fn area_of(&self, p: ProvinceId) -> &AreaDef {
        &self.areas[self.provinces[p].area]
    }

    /// Все соседи: и по суше, и через море.
    pub fn neighbors(&self, p: ProvinceId) -> impl Iterator<Item = (ProvinceId, bool)> + '_ {
        let def = &self.provinces[p];
        def.land_neighbors
            .iter()
            .map(|&n| (n, false))
            .chain(def.sea_neighbors.iter().map(|&n| (n, true)))
    }

    /// Граница между двумя провинциями идёт по реке.
    pub fn river_between(&self, a: ProvinceId, b: ProvinceId) -> bool {
        self.provinces[a].river_neighbors.contains(&b)
    }

    /// Как назвать провинцию: город по имени, остальные по номеру внутри области
    /// (своих названий у провинций нет, задача 1 в Linear).
    pub fn province_title(&self, p: ProvinceId) -> String {
        let def = &self.provinces[p];
        if let Some(city) = &def.city {
            return format!("город {city}");
        }
        let area = &self.areas[def.area];
        let number = area.provinces.iter().position(|&q| q == p).unwrap_or(0) + 1;
        format!("провинция {number}")
    }

    /// Область выходит к морю: в ней может быть порт.
    pub fn area_coastal(&self, a: AreaId) -> bool {
        self.areas[a]
            .provinces
            .iter()
            .any(|&p| self.provinces[p].coastal)
    }

    /// Средняя цена стройки в области: в горах дороже, в городах дешевле.
    pub fn area_build_cost(&self, a: AreaId) -> f32 {
        let list = &self.areas[a].provinces;
        let sum: f32 = list
            .iter()
            .map(|&p| self.provinces[p].terrain.build_cost())
            .sum();
        sum / list.len() as f32
    }
}
