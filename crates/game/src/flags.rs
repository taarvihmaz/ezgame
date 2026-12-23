//! Флаги 1936 года. Каждый флаг описан данными: полосы и детали поверх них.

use bevy_egui::egui;
use egui::{Color32, Painter, Rect};

const fn rgb(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

const BLACK: Color32 = rgb(38, 34, 36);
const WHITE: Color32 = rgb(246, 242, 230);
const RED: Color32 = rgb(200, 46, 46);
const MAROON: Color32 = rgb(146, 40, 54);
const BLUE: Color32 = rgb(38, 72, 148);
const SKY: Color32 = rgb(62, 142, 204);
const GREEN: Color32 = rgb(44, 128, 74);
const YELLOW: Color32 = rgb(244, 200, 62);
const ORANGE: Color32 = rgb(236, 138, 48);
const PURPLE: Color32 = rgb(112, 62, 122);

/// Полосы одного флага: цвет и толщина в долях.
type Bands = &'static [(Color32, usize)];

struct Flag {
    /// Полосы стоят (как у Франции), а не лежат.
    upright: bool,
    bands: Bands,
    layers: &'static [Layer],
}

/// Деталь поверх полос. Размеры в долях высоты, места в долях сторон.
enum Layer {
    /// Крест: место стойки, цвет, толщина, цвет каймы.
    Cross(f32, Color32, f32, Option<Color32>),
    /// Косой крест с красной серединой.
    Saltire,
    /// Треугольник у древка.
    Triangle(Color32),
    /// Знак: место, рисунок, рисунок помельче для маленького флага.
    Sign(f32, f32, Art, Art),
}

type Art = &'static [&'static str];

const fn lying(bands: Bands, layers: &'static [Layer]) -> Flag {
    Flag {
        upright: false,
        bands,
        layers,
    }
}

const fn upright(bands: Bands, layers: &'static [Layer]) -> Flag {
    Flag {
        upright: true,
        bands,
        layers,
    }
}

fn flag(code: &str) -> Option<Flag> {
    use Layer::*;
    Some(match code {
        "GER" => lying(&[(BLACK, 1), (WHITE, 1), (RED, 1)], &[]),
        "SOV" => lying(&[(RED, 1)], &[Sign(0.24, 0.32, HAMMER, HAMMER_SMALL)]),
        "FRA" => upright(&[(BLUE, 1), (WHITE, 1), (RED, 1)], &[]),
        "GBR" => lying(&[(BLUE, 1)], &[Saltire, Cross(0.5, RED, 0.18, Some(WHITE))]),
        "ITA" => upright(
            &[(GREEN, 1), (WHITE, 1), (RED, 1)],
            &[Sign(0.5, 0.5, SAVOY, SAVOY_SMALL)],
        ),
        "POL" => lying(&[(WHITE, 1), (RED, 1)], &[]),
        "CZE" => lying(&[(WHITE, 1), (RED, 1)], &[Triangle(BLUE)]),
        "AUT" => lying(&[(RED, 1), (WHITE, 1), (RED, 1)], &[]),
        "SWI" => lying(&[(RED, 1)], &[Sign(0.5, 0.5, PLUS, PLUS_SMALL)]),
        "DEN" => lying(&[(RED, 1)], &[Cross(0.37, WHITE, 0.15, None)]),
        "NED" => lying(&[(RED, 1), (WHITE, 1), (BLUE, 1)], &[]),
        "BEL" => upright(&[(BLACK, 1), (YELLOW, 1), (RED, 1)], &[]),
        "LUX" => lying(&[(RED, 1), (WHITE, 1), (SKY, 1)], &[]),
        "IRL" => upright(&[(GREEN, 1), (WHITE, 1), (ORANGE, 1)], &[]),
        "ESP" => lying(&[(RED, 1), (YELLOW, 1), (PURPLE, 1)], &[]),
        "POR" => upright(
            &[(GREEN, 2), (RED, 3)],
            &[Sign(0.4, 0.5, SPHERE, SPHERE_SMALL)],
        ),
        "NOR" => lying(&[(RED, 1)], &[Cross(0.37, BLUE, 0.13, Some(WHITE))]),
        "SWE" => lying(&[(SKY, 1)], &[Cross(0.37, YELLOW, 0.2, None)]),
        "FIN" => lying(&[(WHITE, 1)], &[Cross(0.37, BLUE, 0.24, None)]),
        "EST" => lying(&[(SKY, 1), (BLACK, 1), (WHITE, 1)], &[]),
        "LAT" => lying(&[(MAROON, 2), (WHITE, 1), (MAROON, 2)], &[]),
        "LIT" => lying(&[(YELLOW, 1), (GREEN, 1), (RED, 1)], &[]),
        "ROM" => upright(&[(BLUE, 1), (YELLOW, 1), (RED, 1)], &[]),
        "HUN" => lying(&[(RED, 1), (WHITE, 1), (GREEN, 1)], &[]),
        "YUG" => lying(&[(BLUE, 1), (WHITE, 1), (RED, 1)], &[]),
        "ALB" => lying(&[(RED, 1)], &[Sign(0.5, 0.5, EAGLE, EAGLE_SMALL)]),
        // сухопутный флаг тех лет: простой крест, без полос
        "GRE" => lying(&[(SKY, 1)], &[Cross(0.5, WHITE, 0.2, None)]),
        "BUL" => lying(&[(WHITE, 1), (GREEN, 1), (RED, 1)], &[]),
        "TUR" => lying(&[(RED, 1)], &[Sign(0.44, 0.5, CRESCENT, CRESCENT_SMALL)]),
        "EGY" => lying(&[(GREEN, 1)], &[Sign(0.48, 0.5, EGYPT, CRESCENT_SMALL)]),
        _ => return None,
    })
}

// Знаки: k чёрный, w белый, r красный, b синий, y жёлтый.
const HAMMER: Art = &[
    "...yyy...",
    ".yy..yy..",
    "yyyy..yy.",
    ".yyyy..y.",
    "..y.yy.y.",
    ".....yyy.",
    ".y...yyy.",
    "..yyyy.yy",
    ".yy.....y",
];
const HAMMER_SMALL: Art = &[".yy.", "yy.y", ".y.y", "y.yy"];
const SAVOY: Art = &[
    "bbbbbbbbb",
    "brrwwwrrb",
    "brrwwwrrb",
    "bwwwwwwwb",
    "bwwwwwwwb",
    "brrwwwrrb",
    "bbrwwwrbb",
    ".bbwwwbb.",
    "..bbbbb..",
];
const SAVOY_SMALL: Art = &["bbbb", "brrb", "brrb", ".bb."];
const PLUS: Art = &[
    "...www...",
    "...www...",
    "...www...",
    "wwwwwwwww",
    "wwwwwwwww",
    "wwwwwwwww",
    "...www...",
    "...www...",
    "...www...",
];
const PLUS_SMALL: Art = &["..ww..", "..ww..", "wwwwww", "wwwwww", "..ww..", "..ww.."];
const SPHERE: Art = &[
    "...yyy...",
    ".yyyyyyy.",
    ".yrrrrry.",
    "yyrwwwryy",
    "yyrwbwryy",
    "yyrwwwryy",
    ".yyrrryy.",
    ".yyyyyyy.",
    "...yyy...",
];
const SPHERE_SMALL: Art = &[".yy.", "ywwy", "ywwy", ".yy."];
const EAGLE: Art = &[
    "..kkk...kkk..",
    ".kk.kk.kk.kk.",
    "......k......",
    "k.k..kkk..k.k",
    "kkkk.kkk.kkkk",
    "kkkkkkkkkkkkk",
    ".kkkkkkkkkkk.",
    "kkkkkkkkkkkkk",
    "..kkkkkkkkk..",
    ".kk..kkk..kk.",
    "k...kkkkk...k",
    "...kk.k.kk...",
    "......k......",
];
const EAGLE_SMALL: Art = &["k.kk.k", "kkkkkk", "kkkkkk", "k.kk.k", "..kk..", "..kk.."];
const CRESCENT: Art = &[
    "..wwww.....",
    ".wwww......",
    "www.....w..",
    "www....ww.w",
    "ww....wwww.",
    "www....ww.w",
    "www.....w..",
    ".wwww......",
    "..wwww.....",
];
const CRESCENT_SMALL: Art = &[".ww...", "ww....", "w...w.", "w...w.", "ww....", ".ww..."];
const EGYPT: Art = &[
    "..wwww.....",
    ".wwww...w..",
    "www....www.",
    "www.....w..",
    "ww...w.....",
    "ww..www.w..",
    "www..w.www.",
    ".wwww...w..",
    "..wwww.....",
];

fn letter(c: u8) -> Option<Color32> {
    Some(match c {
        b'k' => BLACK,
        b'w' => WHITE,
        b'r' => RED,
        b'b' => BLUE,
        b'y' => YELLOW,
        _ => return None,
    })
}

/// Цвет полосы в клетке `i` из `n`.
fn band(bands: Bands, i: usize, n: usize) -> Color32 {
    let total: usize = bands.iter().map(|b| b.1).sum();
    let mut edge = 0;
    for &(color, width) in bands {
        edge += width;
        if (2 * i + 1) * total < 2 * n * edge {
            return color;
        }
    }
    bands[bands.len() - 1].0
}

/// Толщина в клетках той же чётности, что сторона: крест стоит ровно посередине.
fn thick(share: f32, h: usize) -> i32 {
    let h = h as i32;
    let t = (share * h as f32).round().max(1.0) as i32;
    if (t - h) % 2 == 0 { t } else { t + 1 }
}

impl Layer {
    fn color(&self, x: usize, y: usize, (w, h): (usize, usize)) -> Option<Color32> {
        // середина клетки
        let (mx, my) = (x as f32 + 0.5, y as f32 + 0.5);
        let (fw, fh) = (w as f32, h as f32);
        match *self {
            Layer::Cross(place, color, share, edge) => {
                let t = thick(share, h);
                let left = (fw * place - t as f32 / 2.0).round() as i32;
                let top = (h as i32 - t) / 2;
                let (x, y) = (x as i32, y as i32);
                let inside = |e: i32| {
                    (left - e..left + t + e).contains(&x) || (top - e..top + t + e).contains(&y)
                };
                let e = (fh * 0.07).round().max(1.0) as i32;
                if inside(0) {
                    Some(color)
                } else {
                    edge.filter(|_| inside(e))
                }
            }
            Layer::Saltire => {
                let line = mx * fh / fw;
                let far = (line - my).abs().min((fh - line - my).abs());
                if h >= 14 && far < fh * 0.045 {
                    Some(RED)
                } else {
                    (far < fh * 0.13).then_some(WHITE)
                }
            }
            Layer::Triangle(color) => {
                let reach = (1.0 - (2.0 * my / fh - 1.0).abs()) * fw * 0.5;
                (mx < reach.max(1.0)).then_some(color)
            }
            Layer::Sign(px, py, big, small) => {
                let art = if h >= 14 { big } else { small };
                let left = (fw * px - art[0].len() as f32 / 2.0).round() as usize;
                let top = (fh * py - art.len() as f32 / 2.0).round() as usize;
                let row = art.get(y.checked_sub(top)?)?;
                letter(*row.as_bytes().get(x.checked_sub(left)?)?)
            }
        }
    }
}

/// Рисует флаг в рамке. Незнакомая страна получает полотнище своего цвета.
pub fn paint(painter: &Painter, rect: Rect, code: &str, own: Color32) {
    painter.rect_filled(rect, 0.0, crate::kit::INK);
    // у совсем маленького флага рамка тонкая, у большого крупная клетка
    let frame = if rect.height() < 16.0 { 1.0 } else { 2.0 };
    let cell = if rect.height() >= 36.0 { 2.0 } else { 1.0 };
    let inner = rect.shrink(frame);
    let Some(flag) = flag(code) else {
        painter.rect_filled(inner, 0.0, own);
        return;
    };
    let w = (inner.width() / cell) as usize;
    let h = (inner.height() / cell) as usize;
    crate::icons::cells(painter, inner.min, (w, h), cell, |x, y| {
        let top = flag.layers.iter().rev();
        top.filter_map(|layer| layer.color(x, y, (w, h)))
            .next()
            .or_else(|| {
                let (i, n) = if flag.upright { (x, w) } else { (y, h) };
                Some(band(flag.bands, i, n))
            })
    });
}
