//! Стартовые данные областей на 1936 год: население, инфраструктура, ресурсы,
//! укрепления. Читаются из data/regions_1936.json.

use std::collections::HashMap;

use serde::Deserialize;

use crate::map::{AreaId, MapData, ProvinceId};
use crate::types::{MAX_FORT, MAX_INFRASTRUCTURE};

/// Природные ресурсы области (задача 3 в Linear). Добыча по шкале 0..10.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Resource {
    Coal,
    Iron,
    Oil,
    Rare,
    Grain,
}

impl Resource {
    pub const ALL: [Resource; 5] = [
        Resource::Coal,
        Resource::Iron,
        Resource::Oil,
        Resource::Rare,
        Resource::Grain,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Resource::Coal => "уголь",
            Resource::Iron => "железная руда",
            Resource::Oil => "нефть",
            Resource::Rare => "редкие металлы",
            Resource::Grain => "продовольствие",
        }
    }
}

#[derive(Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
struct RawResources {
    coal: u8,
    iron: u8,
    oil: u8,
    rare: u8,
    grain: u8,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawArea {
    unit: String,
    population: f32,
    industry: u32,
    infrastructure: u32,
    resources: RawResources,
}

#[derive(Deserialize)]
struct RawFort {
    name: String,
    area: Option<String>,
    facing: Option<String>,
    city: Option<String>,
    level: u32,
}

#[derive(Deserialize)]
struct RawRegions {
    areas: HashMap<String, serde_json::Value>,
    forts: Vec<RawFort>,
}

/// Готовые стартовые данные, разложенные по номерам областей и провинций.
pub struct Regions {
    /// Какая это административная единица 1936 года.
    pub units: Vec<String>,
    /// Промышленность 0..10: сколько заводов стоит в начале игры.
    pub industry: Vec<u32>,
    /// Население области, млн.
    pub population: Vec<f32>,
    pub infrastructure: Vec<u32>,
    /// Добыча по порядку Resource::ALL.
    pub resources: Vec<[u8; 5]>,
    /// Провинция, уровень, историческое название.
    pub forts: Vec<(ProvinceId, u32, String)>,
}

impl Regions {
    pub fn from_json(text: &str, map: &MapData) -> Result<Regions, String> {
        let raw: RawRegions =
            serde_json::from_str(text).map_err(|e| format!("regions_1936.json: {e}"))?;
        let by_name: HashMap<&str, AreaId> =
            map.areas.iter().map(|a| (a.name.as_str(), a.id)).collect();
        let find = |name: &str| {
            by_name
                .get(name)
                .copied()
                .ok_or_else(|| format!("regions_1936.json: нет области «{name}»"))
        };

        // строки вида "_POL" это пояснения для людей
        for name in raw.areas.keys().filter(|n| !n.starts_with('_')) {
            find(name)?;
        }
        let mut out = Regions {
            units: Vec::new(),
            industry: Vec::new(),
            population: Vec::new(),
            infrastructure: Vec::new(),
            resources: Vec::new(),
            forts: Vec::new(),
        };
        for a in &map.areas {
            let value = raw
                .areas
                .get(&a.name)
                .ok_or_else(|| format!("regions_1936.json: нет данных области «{}»", a.name))?;
            let r = RawArea::deserialize(value)
                .map_err(|e| format!("regions_1936.json, область «{}»: {e}", a.name))?;
            out.units.push(r.unit);
            out.industry.push(r.industry);
            out.population.push(r.population);
            out.infrastructure
                .push(r.infrastructure.min(MAX_INFRASTRUCTURE));
            let q = r.resources;
            out.resources.push([q.coal, q.iron, q.oil, q.rare, q.grain]);
        }

        for f in raw.forts {
            let level = f.level.min(MAX_FORT);
            let places: Vec<ProvinceId> = match (&f.city, &f.area, &f.facing) {
                (Some(city), _, _) => map
                    .provinces
                    .iter()
                    .filter(|p| p.city.as_deref() == Some(city))
                    .map(|p| p.id)
                    .collect(),
                (None, Some(area), Some(facing)) => map.areas[find(area)?]
                    .provinces
                    .iter()
                    .copied()
                    .filter(|&p| {
                        map.provinces[p]
                            .land_neighbors
                            .iter()
                            .any(|&n| &map.area_of(n).country == facing)
                    })
                    .collect(),
                _ => Vec::new(),
            };
            if places.is_empty() {
                return Err(format!(
                    "regions_1936.json: укреплению «{}» не нашлось места на карте",
                    f.name
                ));
            }
            out.forts
                .extend(places.into_iter().map(|p| (p, level, f.name.clone())));
        }

        Ok(out)
    }
}
