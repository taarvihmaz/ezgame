//! Пиксельные значки и флаги. Рисунки заданы буквами прямо в коде, картинок нет.

use bevy_egui::egui;
use egui::{Color32, Painter, Pos2, Rect, Response, Sense, Ui, Vec2};
use sim::{CountryId, World};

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

/// Рисует значок, `at` это левый верхний угол. Отключённый значок бледный.
pub fn paint(painter: &Painter, at: Pos2, _icon: Icon, enabled: bool) {
    let color = crate::kit::INK.gamma_multiply(if enabled { 1.0 } else { 0.4 });
    let rect = Rect::from_min_size(at, Vec2::splat(ICON)).shrink(4.0);
    painter.rect_filled(rect, 0.0, color);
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
    ui.painter().rect_filled(rect, 0.0, Color32::BLACK);
    let color = crate::kit::color32(world.countries[c].color);
    ui.painter().rect_filled(rect.shrink(2.0), 0.0, color);
    response
}
