//! Пиксельные значки и флаги. Рисунки заданы буквами прямо в коде, картинок нет.

use bevy_egui::egui;
use egui::{Color32, Painter, Pos2, Rect, Response, Sense, Ui, Vec2};
use sim::{CountryId, World};

use crate::kit::{self, CARD, CIVILIAN, FORT, GREEN, INK, MILITARY, QUEUED, RED};

/// Сторона значка на экране: 9 клеток по 2 точки.
pub const ICON: f32 = 18.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[allow(dead_code)]
pub enum Icon {
    // главное меню и окна
    Country,
    Build,
    Produce,
    War,
    Peace,
    News,
    Alert,
    Close,
    Up,
    Down,
    Play,
    Pause,
    // числа страны
    Civilian,
    Military,
    Division,
    Tank,
    Manpower,
    Population,
    Fort,
    Road,
    Port,
    River,
    Snow,
    Capital,
    // режимы карты
    Political,
    Areas,
    Terrain,
    // ресурсы
    Coal,
    Iron,
    Oil,
    Rare,
    Grain,
}

/// Цвет буквы рисунка, точка прозрачная.
fn letter(c: u8) -> Option<Color32> {
    Some(match c {
        b'k' => INK,
        b'w' => CARD,
        b'r' => RED,
        b'e' => GREEN,
        b'b' => CIVILIAN,
        b'm' => MILITARY,
        b'y' => QUEUED,
        b'f' => FORT,
        // сталь, уголь, кожа, кристалл
        b'i' => Color32::from_rgb(158, 160, 162),
        b'd' => Color32::from_rgb(92, 78, 72),
        b'p' => Color32::from_rgb(232, 184, 136),
        b'v' => Color32::from_rgb(146, 92, 160),
        _ => return None,
    })
}

/// Рисунок значка: 9 строк по 9 клеток.
fn art(icon: Icon) -> &'static [&'static str; 9] {
    match icon {
        Icon::Country => &[
            "k........",
            "kkkkkkkk.",
            "krrrrrrk.",
            "krrrrrrk.",
            "kwwwwwwk.",
            "kwwwwwwk.",
            "kkkkkkkk.",
            "k........",
            "k........",
        ],
        Icon::Build => &[
            ".kkkkkkk.",
            "kiiiiiiik",
            "kfffffffk",
            ".kkkykkk.",
            "...kyk...",
            "...kyk...",
            "...kyk...",
            "...kyk...",
            "...kkk...",
        ],
        Icon::Produce => &[
            "...kkk...",
            ".kkkikkk.",
            ".kiiiiik.",
            "kkiikiikk",
            "kiik.kiik",
            "kkiikiikk",
            ".kiiiiik.",
            ".kkkikkk.",
            "...kkk...",
        ],
        Icon::War => &[
            "kk.....kk",
            "kwk...kwk",
            ".kwk.kwk.",
            "..kwkwk..",
            "...kwk...",
            ".kkwkwkk.",
            ".kyk.kyk.",
            "kykk.kkyk",
            "kk.....kk",
        ],
        Icon::Peace => &[
            "..kk.....",
            "..kwk.kk.",
            "..kwwkwkk",
            "kkkwwwwyy",
            "kwwwwwwk.",
            ".kwwwwk..",
            "..kwwk...",
            "...kk....",
            ".........",
        ],
        Icon::News => &[
            "kkkkkkkk.",
            "kwwwwwwk.",
            "kwkkkkwk.",
            "kwwwwwwkk",
            "kwbbwkwkk",
            "kwbbwwwkk",
            "kwwwwkwkk",
            "kwwwwwwkk",
            "kkkkkkkkk",
        ],
        Icon::Alert => &[
            "...kkk...",
            "..krrrk..",
            "..krrrk..",
            "..krrrk..",
            "..krrrk..",
            "...kkk...",
            "..krrrk..",
            "..krrrk..",
            "...kkk...",
        ],
        Icon::Close => &[
            ".........",
            ".kk...kk.",
            ".kkk.kkk.",
            "..kkkkk..",
            "...kkk...",
            "..kkkkk..",
            ".kkk.kkk.",
            ".kk...kk.",
            ".........",
        ],
        Icon::Up => &[
            ".........",
            "....k....",
            "...kkk...",
            "..kkkkk..",
            ".kkkkkkk.",
            "...kkk...",
            "...kkk...",
            "...kkk...",
            ".........",
        ],
        Icon::Down => &[
            ".........",
            "...kkk...",
            "...kkk...",
            "...kkk...",
            ".kkkkkkk.",
            "..kkkkk..",
            "...kkk...",
            "....k....",
            ".........",
        ],
        Icon::Play => &[
            "..k......",
            "..kkk....",
            "..kkkk...",
            "..kkkkkk.",
            "..kkkkkkk",
            "..kkkkkk.",
            "..kkkk...",
            "..kkk....",
            "..k......",
        ],
        Icon::Pause => &[
            ".........",
            ".kkk.kkk.",
            ".kkk.kkk.",
            ".kkk.kkk.",
            ".kkk.kkk.",
            ".kkk.kkk.",
            ".kkk.kkk.",
            ".kkk.kkk.",
            ".........",
        ],
        Icon::Civilian => &[
            "kkk......",
            "kbk......",
            "kbk..k..k",
            "kbk.kk.kk",
            "kbkkbkkbk",
            "kbbbbbbbk",
            "kbwwbwwbk",
            "kbbbbbbbk",
            "kkkkkkkkk",
        ],
        Icon::Military => &[
            "kkk......",
            "kmk......",
            "kmk..k..k",
            "kmk.kk.kk",
            "kmkkmkkmk",
            "kmmmmmmmk",
            "kmwwmwwmk",
            "kmmmmmmmk",
            "kkkkkkkkk",
        ],
        Icon::Division => &[
            "..kkkkk..",
            ".keeeeek.",
            "keeeeeeek",
            "keeeeeeek",
            "kkkkkkkkk",
            ".kpkpkpk.",
            ".kpppppk.",
            "..kpppk..",
            "...kkk...",
        ],
        Icon::Tank => &[
            ".........",
            "..kkkk...",
            ".keeeekkk",
            ".keeeek..",
            "kkkkkkkkk",
            "keeeeeeek",
            "kkkkkkkkk",
            "kikikikik",
            ".kkkkkkk.",
        ],
        Icon::Manpower => &[
            "...kkk...",
            "..kpppk..",
            "..kpppk..",
            "...kkk...",
            ".kkeeekk.",
            "keeeeeeek",
            "kekeeekek",
            "kekeeekek",
            "kkkkkkkkk",
        ],
        Icon::Population => &[
            ".kkk.kkk.",
            "kpppkpppk",
            "kpppkpppk",
            ".kkk.kkk.",
            "kyyykbbbk",
            "kyyykbbbk",
            "kyyykbbbk",
            "kkkkkkkkk",
            ".........",
        ],
        Icon::Fort => &[
            "kk.kkk.kk",
            "kfkkfkkfk",
            "kfffffffk",
            "kkkkkkkkk",
            ".kfffffk.",
            ".kfkkkfk.",
            ".kfkkkfk.",
            ".kfkkkfk.",
            "kkkkkkkkk",
        ],
        Icon::Road => &[
            "...kkk...",
            "..kfwfk..",
            "..kfffk..",
            ".kffwffk.",
            ".kffwffk.",
            ".kfffffk.",
            "kfffwfffk",
            "kfffwfffk",
            "kkkkkkkkk",
        ],
        Icon::Port => &[
            "...kkk...",
            "...k.k...",
            "...kkk...",
            ".kkkkkkk.",
            "....k....",
            "k...k...k",
            "kk..k..kk",
            ".kkkkkkk.",
            "...kkk...",
        ],
        Icon::River => &[
            "kkkkkkkkk",
            "kbbbbbbbk",
            "kbwbbbwbk",
            "kwbwbwbwk",
            "kbbbwbbbk",
            "kbwbbbwbk",
            "kwbwbwbwk",
            "kbbbwbbbk",
            "kkkkkkkkk",
        ],
        Icon::Snow => &[
            "..kkkkk..",
            ".kbbwbbk.",
            "kbwbwbwbk",
            "kbbwwwbbk",
            "kwwwbwwwk",
            "kbbwwwbbk",
            "kbwbwbwbk",
            ".kbbwbbk.",
            "..kkkkk..",
        ],
        Icon::Capital => &[
            "....k....",
            "...kyk...",
            "...kyk...",
            "kkkyyykkk",
            "kyyyyyyyk",
            ".kyyyyyk.",
            ".kyyyyyk.",
            "kyykkkyyk",
            "kkk...kkk",
        ],
        Icon::Political => &[
            "kkkkkkkkk",
            "krrkbbbbk",
            "krrkbbbbk",
            "krrrkkbbk",
            "krrkyykkk",
            "kkkyyyyyk",
            "keekyyyyk",
            "keeekyyyk",
            "kkkkkkkkk",
        ],
        Icon::Areas => &[
            "kkkkkkkkk",
            "kwwwkwwwk",
            "kwwwkwwwk",
            "kwkkkkwwk",
            "kkwwwkkkk",
            "kwwwwkwwk",
            "kwwwwkwwk",
            "kwwwwkwwk",
            "kkkkkkkkk",
        ],
        Icon::Terrain => &[
            "...k.....",
            "..kwk....",
            ".kwwwk.k.",
            ".kwfwkkwk",
            "kfffffkfk",
            "kfffffffk",
            "kfffffffk",
            "keeeeeeek",
            "kkkkkkkkk",
        ],
        Icon::Coal => &[
            ".........",
            "..kkkk...",
            ".kdddikk.",
            "kdidddddk",
            "kdddddidk",
            "kiddddddk",
            ".kddiddk.",
            "..kkkkk..",
            ".........",
        ],
        Icon::Iron => &[
            ".........",
            "..kkkkk..",
            ".kwwwwwk.",
            "kwwwwwwwk",
            "kkkkkkkkk",
            "kiiiiiiik",
            "kiiiiiiik",
            "kkkkkkkkk",
            ".........",
        ],
        Icon::Oil => &[
            "....k....",
            "...kdk...",
            "...kdk...",
            "..kdddk..",
            ".kdddddk.",
            ".kwddddk.",
            ".kwddddk.",
            "..kwddk..",
            "...kkk...",
        ],
        Icon::Rare => &[
            ".........",
            ".kkkkkkk.",
            "kvwwvvvvk",
            "kkkkkkkkk",
            ".kvwvvvk.",
            "..kvwvk..",
            "...kvk...",
            "....k....",
            ".........",
        ],
        Icon::Grain => &[
            "...kkk...",
            "..kkykk..",
            "kyykykyyk",
            "kkyyyyykk",
            "kyykykyyk",
            "kkyyyyykk",
            ".kkkykkk.",
            "...kyk...",
            "...kkk...",
        ],
    }
}

/// Рисует сетку клеток: одинаковые соседи в строке и одинаковые строки
/// подряд сливаются в один прямоугольник.
pub(crate) fn cells(
    painter: &Painter,
    at: Pos2,
    (w, h): (usize, usize),
    cell: f32,
    color: impl Fn(usize, usize) -> Option<Color32>,
) {
    let mut y = 0;
    while y < h {
        let mut end = y + 1;
        while end < h && (0..w).all(|x| color(x, end) == color(x, y)) {
            end += 1;
        }
        let mut x = 0;
        while x < w {
            let start = x;
            let now = color(x, y);
            while x < w && color(x, y) == now {
                x += 1;
            }
            if let Some(now) = now {
                let min = at + Vec2::new(start as f32, y as f32) * cell;
                let max = at + Vec2::new(x as f32, end as f32) * cell;
                painter.rect_filled(Rect::from_min_max(min, max), 0.0, now);
            }
        }
        y = end;
    }
}

/// Рисует значок, `at` это левый верхний угол. Отключённый значок бледный.
pub fn paint(painter: &Painter, at: Pos2, icon: Icon, enabled: bool) {
    let rows = art(icon);
    cells(painter, at.round(), (9, 9), ICON / 9.0, |x, y| {
        let color = letter(rows[y].as_bytes()[x])?;
        Some(if enabled {
            color
        } else {
            color.gamma_multiply(0.5)
        })
    });
}

/// Значок как отдельная деталь строки.
pub fn show(ui: &mut Ui, icon: Icon) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(ICON), Sense::hover());
    paint(ui.painter(), rect.min, icon, true);
    response
}

/// Флаг страны 1936 года в тёмной рамке, `size` вместе с рамкой.
pub fn flag(ui: &mut Ui, world: &World, c: CountryId, size: Vec2) -> Response {
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let country = &world.countries[c];
    let rect = Rect::from_min_size(rect.min.round(), size.round());
    crate::flags::paint(
        ui.painter(),
        rect,
        &country.code,
        kit::color32(country.color),
    );
    response
}
