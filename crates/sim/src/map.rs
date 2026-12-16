//! Карта: сетка клеток и провинции. Читается из data/map.json (его делает tools/build-map.mjs).

use serde::Deserialize;

/// Клетка моря.
pub const SEA: i16 = -1;
/// Клетка суши вне игры (страны, которых нет в списке).
pub const NEUTRAL_LAND: i16 = -2;

pub type ProvinceId = usize;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Terrain {
    Plains,
    Forest,
    Mountains,
    Desert,
}

impl Terrain {
    fn from_code(code: &str) -> Terrain {
        match code {
            "f" => Terrain::Forest,
            "m" => Terrain::Mountains,
            "d" => Terrain::Desert,
            _ => Terrain::Plains,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Terrain::Plains => "равнина",
            Terrain::Forest => "леса и болота",
            Terrain::Mountains => "горы",
            Terrain::Desert => "пустыня",
        }
    }

    /// Во сколько раз сильнее обороняющийся.
    pub fn defense(self) -> f32 {
        match self {
            Terrain::Plains => 1.0,
            Terrain::Forest => 1.3,
            Terrain::Mountains => 1.7,
            Terrain::Desert => 1.1,
        }
    }

    /// Насколько быстро идёт наступление по такой местности.
    pub fn speed(self) -> f32 {
        match self {
            Terrain::Plains => 1.0,
            Terrain::Forest => 0.75,
            Terrain::Mountains => 0.5,
            Terrain::Desert => 0.8,
        }
    }
}

#[derive(Clone, Debug)]
pub struct ProvinceDef {
    pub id: ProvinceId,
    pub name: String,
    /// Код страны-владельца на 1936 год.
    pub country: String,
    /// Промышленность 0..10 (из генератора карты).
    pub industry: u32,
    /// Население, млн человек.
    pub population: f32,
    pub terrain: Terrain,
    pub capital: bool,
    /// Клетка для подписи.
    pub label: (u32, u32),
    pub cells: u32,
    /// Соседи по суше.
    pub land_neighbors: Vec<ProvinceId>,
    /// Соседи через пролив или море (десант).
    pub sea_neighbors: Vec<ProvinceId>,
}

#[derive(Clone, Debug)]
pub struct MapData {
    pub cols: u32,
    pub rows: u32,
    /// Номер провинции для каждой клетки, или SEA / NEUTRAL_LAND.
    pub cells: Vec<i16>,
    pub provinces: Vec<ProvinceDef>,
}

#[derive(Deserialize)]
struct RawProvince {
    id: usize,
    name: String,
    country: String,
    ind: u32,
    pop: f32,
    terr: String,
    capital: bool,
    cx: u32,
    cy: u32,
    ncells: u32,
    neighbors: Vec<usize>,
}

#[derive(Deserialize)]
struct RawMap {
    cols: u32,
    rows: u32,
    provinces: Vec<RawProvince>,
    links: Vec<[usize; 3]>,
    rle: Vec<i32>,
}

impl MapData {
    pub fn from_json(text: &str) -> Result<MapData, String> {
        let raw: RawMap = serde_json::from_str(text).map_err(|e| format!("map.json: {e}"))?;
        let mut cells = Vec::with_capacity((raw.cols * raw.rows) as usize);
        for pair in raw.rle.chunks(2) {
            let (value, count) = (pair[0] as i16, pair[1] as usize);
            cells.extend(std::iter::repeat_n(value, count));
        }
        if cells.len() != (raw.cols * raw.rows) as usize {
            return Err(format!(
                "map.json: клеток {} вместо {}",
                cells.len(),
                raw.cols * raw.rows
            ));
        }
        let mut provinces: Vec<ProvinceDef> = raw
            .provinces
            .into_iter()
            .map(|p| ProvinceDef {
                id: p.id,
                name: p.name,
                country: p.country,
                industry: p.ind,
                population: p.pop,
                terrain: Terrain::from_code(&p.terr),
                capital: p.capital,
                label: (p.cx, p.cy),
                cells: p.ncells,
                land_neighbors: p.neighbors,
                sea_neighbors: Vec::new(),
            })
            .collect();
        for (i, p) in provinces.iter().enumerate() {
            if p.id != i {
                return Err(format!("map.json: провинция {} стоит на месте {i}", p.id));
            }
        }
        for [a, b, _days] in raw.links {
            if !provinces[a].sea_neighbors.contains(&b) {
                provinces[a].sea_neighbors.push(b);
            }
            if !provinces[b].sea_neighbors.contains(&a) {
                provinces[b].sea_neighbors.push(a);
            }
        }
        Ok(MapData {
            cols: raw.cols,
            rows: raw.rows,
            cells,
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

    /// Все соседи: и по суше, и через море.
    pub fn neighbors(&self, p: ProvinceId) -> impl Iterator<Item = (ProvinceId, bool)> + '_ {
        let def = &self.provinces[p];
        def.land_neighbors
            .iter()
            .map(|&n| (n, false))
            .chain(def.sea_neighbors.iter().map(|&n| (n, true)))
    }
}
