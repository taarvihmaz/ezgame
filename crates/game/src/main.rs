//! Пиксельная стратегия 1936: окно игры.
//! Логика мира живёт в крейте `sim`, здесь только экран, мышь и панели.

mod map_view;
mod ui;

use bevy::prelude::*;
use bevy::window::WindowResolution;
use bevy_egui::{EguiPlugin, EguiPrimaryContextPass};
use sim::{CountryId, ProvinceId, World};

/// Сколько секунд реального времени длится игровой день на скоростях 1–5.
/// Скорость 3: год за 20 минут, скорость 5: год за 10 минут (задача 1 в Linear).
pub const SECONDS_PER_DAY: [f32; 5] = [
    40.0 * 60.0 / 365.0,
    27.0 * 60.0 / 365.0,
    20.0 * 60.0 / 365.0,
    14.0 * 60.0 / 365.0,
    10.0 * 60.0 / 365.0,
];

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    ChooseCountry,
    Playing,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum MapMode {
    Political,
    Terrain,
    Industry,
}

impl MapMode {
    pub fn name(self) -> &'static str {
        match self {
            MapMode::Political => "Политическая",
            MapMode::Terrain => "Рельеф",
            MapMode::Industry => "Промышленность",
        }
    }
}

#[derive(Resource)]
pub struct Game {
    pub world: World,
    pub screen: Screen,
    pub paused: bool,
    /// 1..=5
    pub speed: usize,
    /// Накопленное время до следующего дня.
    pub accum: f32,
    pub selected: Option<ProvinceId>,
    pub country_window: Option<CountryId>,
    pub show_construction: bool,
    pub show_production: bool,
    pub map_mode: MapMode,
    /// Короткое сообщение внизу экрана и сколько секунд его ещё показывать.
    pub toast: Option<(String, f32)>,
    /// Карту нужно перерисовать.
    pub dirty: bool,
}

impl Game {
    pub fn new() -> Game {
        Game {
            world: World::new_1936(1936),
            screen: Screen::ChooseCountry,
            paused: true,
            speed: 3,
            accum: 0.0,
            selected: None,
            country_window: None,
            show_construction: false,
            show_production: false,
            map_mode: MapMode::Political,
            toast: None,
            dirty: true,
        }
    }

    /// Доля текущего дня, которая уже прошла (для плавной заливки фронта).
    pub fn day_fraction(&self) -> f32 {
        if self.paused {
            0.0
        } else {
            (self.accum / SECONDS_PER_DAY[self.speed - 1]).clamp(0.0, 1.0)
        }
    }

    pub fn toast(&mut self, text: impl Into<String>) {
        self.toast = Some((text.into(), 3.0));
    }
}

impl Default for Game {
    fn default() -> Self {
        Self::new()
    }
}

fn main() {
    App::new()
        .insert_resource(ClearColor(Color::srgb_u8(14, 22, 38)))
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "Пиксельная стратегия 1936".into(),
                resolution: WindowResolution::new(1400, 860),
                ..default()
            }),
            ..default()
        }))
        .add_plugins(EguiPlugin::default())
        .insert_resource(Game::new())
        .add_systems(Startup, map_view::setup)
        .add_systems(
            Update,
            (tick_time, map_view::camera_input, map_view::redraw_map).chain(),
        )
        .add_systems(EguiPrimaryContextPass, ui::draw)
        .run();
}

/// Двигает время: копит секунды и проживает дни в мире.
fn tick_time(time: Res<Time>, mut game: ResMut<Game>) {
    let dt = time.delta_secs();
    if let Some((_, left)) = game.toast.as_mut() {
        *left -= dt;
        if *left <= 0.0 {
            game.toast = None;
        }
    }
    if game.screen != Screen::Playing || game.paused {
        return;
    }
    if !game.world.battles.is_empty() {
        game.dirty = true; // фронт ползёт плавно каждый кадр
    }
    game.accum += dt;
    let per_day = SECONDS_PER_DAY[game.speed - 1];
    let mut steps = 0;
    while game.accum >= per_day && steps < 5 {
        game.accum -= per_day;
        game.world.step_day();
        game.dirty = true;
        steps += 1;
        if game.world.newspaper.is_some() {
            // автопауза: газета об объявлении войны игроку
            game.paused = true;
            game.accum = 0.0;
            break;
        }
    }
}
