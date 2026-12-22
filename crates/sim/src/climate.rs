//! Времена года по местности (задача 19 в Linear): зима суровее на севере и востоке,
//! весенняя распутица бьёт по равнинам и лесам Восточной Европы.

use crate::date::Date;
use crate::map::{MapData, ProvinceId, Terrain};

/// Что время года делает с войсками в провинции.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Climate {
    /// Множитель скорости движения.
    pub speed: f32,
    /// Множитель потерь.
    pub losses: f32,
    /// Реки и болота замёрзли: переправа без штрафа.
    pub frozen: bool,
    /// Как назвать это игроку, если есть что назвать.
    pub name: Option<&'static str>,
}

impl Climate {
    const CALM: Climate = Climate {
        speed: 1.0,
        losses: 1.0,
        frozen: false,
        name: None,
    };

    pub fn at(map: &MapData, p: ProvinceId, date: Date) -> Climate {
        let def = &map.provinces[p];
        match date.month {
            12 | 1 | 2 => {
                // 0 на юге Средиземноморья, 1 в Германии и восточнее
                let cold = ((def.lat - 40.0) / 15.0 + (def.lon - 10.0) / 40.0).clamp(0.0, 1.0);
                if cold < 0.1 {
                    return Climate::CALM;
                }
                Climate {
                    speed: 1.0 - 0.3 * cold,
                    losses: 1.0 + 0.3 * cold,
                    frozen: cold >= 0.95,
                    name: Some(if cold >= 0.95 {
                        "суровая зима, реки замёрзли"
                    } else {
                        "зима"
                    }),
                }
            }
            3 | 4 => {
                let soft = matches!(
                    def.terrain,
                    Terrain::Plains | Terrain::Forest | Terrain::Marsh
                );
                let east = ((def.lon - 12.0) / 13.0).clamp(0.0, 1.0);
                if !soft || def.lat < 44.0 || east == 0.0 {
                    return Climate::CALM;
                }
                Climate {
                    speed: 1.0 - 0.4 * east,
                    name: Some("распутица"),
                    ..Climate::CALM
                }
            }
            10 | 11 if def.lat > 44.0 => Climate {
                speed: 0.9,
                name: Some("осенние дожди"),
                ..Climate::CALM
            },
            _ => Climate::CALM,
        }
    }
}
