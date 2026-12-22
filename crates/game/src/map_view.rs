//! Карта в окне: картинка карты, камера и мышь. Сами цвета клеток считает `map_paint`.

use bevy::asset::RenderAssetUsages;
use bevy::image::ImageSampler;
use bevy::input::mouse::{MouseScrollUnit, MouseWheel};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::window::PrimaryWindow;
use bevy_egui::input::EguiWantsInput;
use sim::{ProvinceId, World};

use crate::dock::Dock;
use crate::map_paint::{MapPainter, View, Zoom};
use crate::{Game, Screen};

/// Размер одной клетки карты в единицах мира.
pub const CELL: f32 = 4.0 / 3.0;

/// Ступени приближения: сколько точек монитора занимает одна клетка карты.
/// Числа целые, поэтому все пиксели карты одинаковые и рисунок не рябит.
const ZOOM_STEPS: [f32; 16] = [
    1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 8.0, 10.0, 13.0, 16.0, 20.0, 26.0, 33.0, 42.0, 54.0, 66.0,
];
/// Самое сильное приближение.
const MIN_SCALE: f32 = 0.04;
/// Куда смотрит камера в начале игры: клетка в Центральной Европе.
const START_CELL: (f32, f32) = (300.0, 415.0);
/// Как часто (в секундах) карта сверяется с миром: бои ползут, провинции меняют хозяев.
/// Выбор игрока виден сразу, в том же кадре.
const CHECK_WORLD: f32 = 0.05;

#[derive(Resource)]
pub struct MapImage {
    handle: Handle<Image>,
    painter: MapPainter,
    /// С какими настройками карта нарисована сейчас.
    shown: Option<View>,
    since_check: f32,
}

/// Что сейчас делают мышь и колесо.
#[derive(Resource)]
pub struct CameraControl {
    /// Где нажали левую кнопку.
    start: Option<Vec2>,
    last: Option<Vec2>,
    dragging: bool,
    /// Номер ступени приближения.
    zoom_step: usize,
    /// Накопленный поворот колеса (тачпад крутит маленькими долями).
    wheel: f32,
}

#[derive(Component)]
pub struct MainCamera;

pub fn setup(mut commands: Commands, mut images: ResMut<Assets<Image>>, game: Res<Game>) {
    let map = &game.world.map;
    let painter = MapPainter::new(&game.world);
    let mut pixels = vec![0; (map.cols * map.rows * 4) as usize];
    painter.paint_background(&game.world, &mut pixels);
    let mut image = Image::new(
        Extent3d {
            width: map.cols,
            height: map.rows,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        pixels,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    );
    image.sampler = ImageSampler::nearest();
    let handle = images.add(image);

    let size = Vec2::new(map.cols as f32 * CELL, map.rows as f32 * CELL);
    // рамка вокруг карты
    commands.spawn((
        Sprite::from_color(Color::srgb_u8(92, 80, 58), size + Vec2::splat(4.0 * CELL)),
        Transform::from_xyz(0.0, 0.0, -1.0),
    ));
    commands.spawn((
        Sprite {
            image: handle.clone(),
            custom_size: Some(size),
            ..default()
        },
        Transform::default(),
    ));

    let zoom_step = 1;
    let start = cell_to_world(&game.world, START_CELL.0, START_CELL.1);
    commands.spawn((
        Camera2d,
        MainCamera,
        Projection::Orthographic(OrthographicProjection {
            scale: CELL / ZOOM_STEPS[zoom_step],
            ..OrthographicProjection::default_2d()
        }),
        Transform::from_translation(start.extend(0.0)),
    ));
    commands.insert_resource(MapImage {
        handle,
        painter,
        shown: None,
        since_check: 0.0,
    });
    commands.insert_resource(CameraControl {
        start: None,
        last: None,
        dragging: false,
        zoom_step,
        wheel: 0.0,
    });
}

/// Клетка карты -> координаты мира (центр клетки).
pub fn cell_to_world(world: &World, x: f32, y: f32) -> Vec2 {
    let w = world.map.cols as f32 * CELL;
    let h = world.map.rows as f32 * CELL;
    Vec2::new((x + 0.5) * CELL - w / 2.0, h / 2.0 - (y + 0.5) * CELL)
}

/// Координаты мира -> клетка карты.
pub fn world_to_cell(world: &World, p: Vec2) -> (i32, i32) {
    let w = world.map.cols as f32 * CELL;
    let h = world.map.rows as f32 * CELL;
    (
        ((p.x + w / 2.0) / CELL).floor() as i32,
        ((h / 2.0 - p.y) / CELL).floor() as i32,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn camera_input(
    mut game: ResMut<Game>,
    mut control: ResMut<CameraControl>,
    mut wheel: MessageReader<MouseWheel>,
    buttons: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
    egui_input: Res<EguiWantsInput>,
    window: Single<&Window, With<PrimaryWindow>>,
    camera: Single<(&mut Transform, &mut Projection), With<MainCamera>>,
) {
    let (mut cam_tf, mut projection) = camera.into_inner();
    let Projection::Orthographic(ortho) = projection.as_mut() else {
        return;
    };
    let window_size = Vec2::new(window.width(), window.height()).max(Vec2::ONE);
    let cursor = window.cursor_position();
    let over_ui = egui_input.wants_any_pointer_input();
    let mut center = cam_tf.translation.truncate();

    if !egui_input.wants_any_keyboard_input() {
        keyboard(&mut game, &keys);
        center += arrows(&keys) * 600.0 * ortho.scale * time.delta_secs();
    }

    // колесо: один щелчок = одна ступень приближения
    let mut turned = 0.0;
    for ev in wheel.read() {
        turned += match ev.unit {
            MouseScrollUnit::Line => ev.y,
            MouseScrollUnit::Pixel => ev.y / 60.0,
        };
    }
    if !over_ui {
        // за кадр не больше одной ступени: некоторые системы присылают один щелчок дважды
        control.wheel += turned.clamp(-1.0, 1.0);
    }
    if control.wheel >= 1.0 {
        control.wheel -= 1.0;
        // приближаем, пока не дошли до самого крупного масштаба
        if zoom_scale(control.zoom_step, &window) > MIN_SCALE {
            control.zoom_step = (control.zoom_step + 1).min(ZOOM_STEPS.len() - 1);
        }
    } else if control.wheel <= -1.0 {
        control.wheel += 1.0;
        control.zoom_step = control.zoom_step.saturating_sub(1);
    }
    // плавно подъезжаем к нужной ступени, точка под курсором остаётся на месте
    let target = zoom_scale(control.zoom_step, &window);
    if ortho.scale != target {
        let old = ortho.scale;
        let mut new = old + (target - old) * (time.delta_secs() * 16.0).min(1.0);
        if (new / target - 1.0).abs() < 0.01 {
            new = target;
        }
        let offset = cursor.map_or(Vec2::ZERO, |c| from_center(c, window_size));
        center += offset * (old - new);
        ortho.scale = new;
    }

    // левая кнопка: перетаскивание или выбор провинции
    if buttons.just_pressed(MouseButton::Left) && !over_ui {
        control.start = cursor;
        control.last = cursor;
        control.dragging = false;
    }
    // мышь уже тянет ползунок или окно: карту вместе с ними не двигаем
    if egui_input.is_using_pointer() {
        control.start = None;
    }
    if buttons.pressed(MouseButton::Left)
        && let (Some(start), Some(last), Some(now)) = (control.start, control.last, cursor)
    {
        if now.distance(start) > 5.0 {
            control.dragging = true;
        }
        if control.dragging {
            let delta = now - last;
            center += Vec2::new(-delta.x, delta.y) * ortho.scale;
        }
        control.last = Some(now);
    }

    center = keep_on_map(&game.world, center, window_size * ortho.scale);
    cam_tf.translation.x = center.x;
    cam_tf.translation.y = center.y;

    // какая провинция под курсором
    let under_cursor: Option<ProvinceId> = cursor
        .filter(|_| !over_ui && game.screen == Screen::Playing)
        .and_then(|c| {
            let p = center + from_center(c, window_size) * ortho.scale;
            let (x, y) = world_to_cell(&game.world, p);
            game.world.map.province_at(x, y)
        });

    if buttons.just_released(MouseButton::Left) {
        let clicked = control.start.is_some() && !control.dragging;
        control.start = None;
        control.last = None;
        control.dragging = false;
        if clicked && !over_ui && game.screen == Screen::Playing {
            game.selected = under_cursor;
        }
    }
    // правая кнопка: страница страны
    if buttons.just_pressed(MouseButton::Right)
        && let Some(p) = under_cursor
    {
        game.dock = Some(Dock::Country(game.world.provinces[p].controller));
    }
    // пока карту тащат, подсказка не нужна
    game.hovered = under_cursor.filter(|_| !control.dragging);
}

/// Пробел, скорости 1-5, вкладки Z, X, C и Esc.
fn keyboard(game: &mut Game, keys: &ButtonInput<KeyCode>) {
    if game.screen == Screen::Playing {
        // пока открыта газета, время стоит
        if keys.just_pressed(KeyCode::Space) && game.world.newspaper.is_none() {
            game.paused = !game.paused;
        }
        if let Some(me) = game.world.player {
            for (key, tab) in [
                (KeyCode::KeyZ, Dock::Country(me)),
                (KeyCode::KeyX, Dock::Construction),
                (KeyCode::KeyC, Dock::Production),
            ] {
                if keys.just_pressed(key) {
                    game.toggle_dock(tab);
                }
            }
        }
        let speed_keys = [
            KeyCode::Digit1,
            KeyCode::Digit2,
            KeyCode::Digit3,
            KeyCode::Digit4,
            KeyCode::Digit5,
        ];
        for (i, k) in speed_keys.iter().enumerate() {
            if keys.just_pressed(*k) {
                game.speed = i + 1;
            }
        }
    }
    if keys.just_pressed(KeyCode::Escape) {
        // сначала газета: она поверх остальных окон
        if game.world.newspaper.is_some() {
            // после капитуляции в ней выбор «Начать заново», случайно его не закрываем
            if game
                .world
                .player
                .is_none_or(|p| game.world.countries[p].alive)
            {
                game.world.newspaper = None;
            }
            return;
        }
        game.selected = None;
        game.dock = None;
    }
}

/// Куда двигают камеру стрелки или WASD.
fn arrows(keys: &ButtonInput<KeyCode>) -> Vec2 {
    let mut pan = Vec2::ZERO;
    if keys.any_pressed([KeyCode::KeyW, KeyCode::ArrowUp]) {
        pan.y += 1.0;
    }
    if keys.any_pressed([KeyCode::KeyS, KeyCode::ArrowDown]) {
        pan.y -= 1.0;
    }
    if keys.any_pressed([KeyCode::KeyA, KeyCode::ArrowLeft]) {
        pan.x -= 1.0;
    }
    if keys.any_pressed([KeyCode::KeyD, KeyCode::ArrowRight]) {
        pan.x += 1.0;
    }
    pan
}

/// Точка экрана относительно центра окна (ось y вверх, как в мире).
fn from_center(cursor: Vec2, window_size: Vec2) -> Vec2 {
    let v = cursor - window_size / 2.0;
    Vec2::new(v.x, -v.y)
}

/// Масштаб камеры для ступени приближения (на мониторах с увеличением тоже ровно).
fn zoom_scale(step: usize, window: &Window) -> f32 {
    (CELL * window.scale_factor() / ZOOM_STEPS[step]).max(MIN_SCALE)
}

/// Не даёт карте уйти за край экрана. `visible`: размер видимой части мира.
fn keep_on_map(world: &World, center: Vec2, visible: Vec2) -> Vec2 {
    let half_map = Vec2::new(world.map.cols as f32, world.map.rows as f32) * CELL / 2.0;
    // сбоку можно заглянуть за край дальше: там стоят панели, и карта не должна прятаться под ними
    let limit = (half_map - visible * Vec2::new(0.1, 0.4)).max(Vec2::ZERO);
    center.clamp(-limit, limit)
}

/// Обновляет картинку карты, если на ней что-то изменилось.
pub fn redraw_map(
    mut game: ResMut<Game>,
    mut map: ResMut<MapImage>,
    mut images: ResMut<Assets<Image>>,
    time: Res<Time>,
    projection: Single<&Projection, With<MainCamera>>,
) {
    let Projection::Orthographic(ortho) = *projection else {
        return;
    };
    let view = View {
        mode: game.map_mode,
        resource: game.resource,
        zoom: Zoom::from_cell_size(CELL / ortho.scale),
        selected: game.selected,
        highlighted: game.highlighted,
    };
    map.since_check += time.delta_secs();
    if !game.dirty && map.shown == Some(view) && map.since_check < CHECK_WORLD {
        return;
    }
    game.dirty = false;
    map.shown = Some(view);
    map.since_check = 0.0;
    let fraction = game.day_fraction();
    if !map.painter.plan(&game.world, view, fraction) {
        return;
    }
    if let Some(mut image) = images.get_mut(&map.handle)
        && let Some(pixels) = image.data.as_mut()
    {
        map.painter.paint(&game.world, pixels);
    }
}
