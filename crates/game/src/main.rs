//! Пиксельная стратегия 1936: окно игры.
//! Логика мира живёт в крейте `sim`, здесь только экран, мышь и панели.

mod alerts;
mod construction;
mod country;
mod dock;
mod flags;
mod icons;
mod kit;
mod labels;
mod map_modes;
mod map_paint;
mod map_tip;
mod map_view;
mod news;
mod newspaper;
mod production;
mod region_panel;
mod start_screen;
mod top_bar;
mod ui;
mod war_panel;

use bevy::prelude::*;
use bevy::window::WindowResolution;
use bevy_egui::{EguiPlugin, EguiPrimaryContextPass};
use sim::{ProvinceId, World};

use crate::dock::Dock;

/// Сколько секунд реального времени длится игровой день на скоростях 1–5.
/// Скорость 3: год за 10 минут, скорость 5: год за 5 минут.
pub const SECONDS_PER_DAY: [f32; 5] = [
    20.0 * 60.0 / 365.0,
    13.5 * 60.0 / 365.0,
    10.0 * 60.0 / 365.0,
    7.0 * 60.0 / 365.0,
    5.0 * 60.0 / 365.0,
];

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    ChooseCountry,
    Playing,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum MapMode {
    /// Страны, фронт, рельеф лёгкой фактурой.
    Political,
    /// Каждая область своим оттенком.
    Areas,
    Terrain,
    Industry,
    Resources,
    Infrastructure,
}

impl MapMode {
    pub const ALL: [MapMode; 6] = [
        MapMode::Political,
        MapMode::Areas,
        MapMode::Terrain,
        MapMode::Industry,
        MapMode::Resources,
        MapMode::Infrastructure,
    ];

    pub fn name(self) -> &'static str {
        match self {
            MapMode::Political => "Политическая",
            MapMode::Areas => "Области",
            MapMode::Resources => "Ресурсы",
            MapMode::Infrastructure => "Инфраструктура",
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
    /// Какая доля текущего дня уже прошла: 0..1.
    pub accum: f32,
    /// Выбранная провинция: для неё открыта панель «Область | Провинция».
    pub selected: Option<ProvinceId>,
    /// Провинция под курсором (для подсказки), если курсор над картой, а не над панелью.
    pub hovered: Option<ProvinceId>,
    /// Провинция, на которую навели в списке панели: её подсвечивает карта.
    pub highlighted: Option<ProvinceId>,
    /// Какой ресурс показывает карта ресурсов.
    pub resource: sim::Resource,
    /// Какая вкладка открыта в окне слева.
    pub dock: Option<Dock>,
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
            hovered: None,
            highlighted: None,
            resource: sim::Resource::Coal,
            dock: None,
            map_mode: MapMode::Political,
            toast: None,
            dirty: true,
        }
    }

    /// Доля текущего дня, которая уже прошла (для плавной заливки фронта).
    /// На паузе не меняется: фронт стоит там, где его остановили.
    pub fn day_fraction(&self) -> f32 {
        self.accum.clamp(0.0, 1.0)
    }

    /// Открывает вкладку слева, а повторное нажатие её закрывает.
    pub fn toggle_dock(&mut self, tab: Dock) {
        self.dock = if self.dock == Some(tab) {
            None
        } else {
            Some(tab)
        };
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
        .insert_resource(ClearColor(Color::srgb_u8(17, 27, 46)))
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
    game.accum += dt / SECONDS_PER_DAY[game.speed - 1];
    let mut steps = 0;
    while game.accum >= 1.0 && steps < 5 {
        game.accum -= 1.0;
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
