//! Карта на экране: одна пиксельная картинка, где каждая клетка карты = один пиксель.
//! Камера двигается мышью, колесо меняет масштаб.

use std::collections::{HashMap, VecDeque};

use bevy::asset::RenderAssetUsages;
use bevy::image::ImageSampler;
use bevy::input::mouse::{MouseScrollUnit, MouseWheel};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::window::PrimaryWindow;
use bevy_egui::input::EguiWantsInput;
use sim::{ProvinceId, Terrain, World};

use crate::{Game, MapMode, Screen};

/// Размер одной клетки карты в единицах мира.
pub const CELL: f32 = 4.0;

#[derive(Resource)]
pub struct MapImage {
    pub handle: Handle<Image>,
    /// Клетки каждой провинции.
    pub province_cells: Vec<Vec<u32>>,
    /// Порядок заливки провинции при наступлении из соседней: клетки от ближних к дальним.
    pub fill_order: HashMap<(ProvinceId, ProvinceId), Vec<u32>>,
}

#[derive(Resource, Default)]
pub struct Drag {
    pub start: Option<Vec2>,
    pub last: Option<Vec2>,
    pub dragging: bool,
}

#[derive(Component)]
pub struct MainCamera;

pub fn setup(mut commands: Commands, mut images: ResMut<Assets<Image>>, game: Res<Game>) {
    let map = &game.world.map;
    let size = Extent3d {
        width: map.cols,
        height: map.rows,
        depth_or_array_layers: 1,
    };
    let mut image = Image::new_fill(
        size,
        TextureDimension::D2,
        &[0, 0, 0, 255],
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    );
    image.sampler = ImageSampler::nearest();
    let handle = images.add(image);

    let mut province_cells = vec![Vec::new(); map.provinces.len()];
    for (i, &v) in map.cells.iter().enumerate() {
        if v >= 0 {
            province_cells[v as usize].push(i as u32);
        }
    }

    commands.spawn((
        Sprite {
            image: handle.clone(),
            custom_size: Some(Vec2::new(map.cols as f32 * CELL, map.rows as f32 * CELL)),
            ..default()
        },
        Transform::default(),
    ));
    // начинаем с вида на центр Европы
    commands.spawn((
        Camera2d,
        MainCamera,
        Projection::Orthographic(OrthographicProjection {
            scale: 0.75,
            ..OrthographicProjection::default_2d()
        }),
        Transform::from_xyz(-60.0, 60.0, 0.0),
    ));
    commands.insert_resource(MapImage {
        handle,
        province_cells,
        fill_order: HashMap::new(),
    });
    commands.insert_resource(Drag::default());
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
    mut drag: ResMut<Drag>,
    mut wheel: MessageReader<MouseWheel>,
    buttons: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
    egui_input: Res<EguiWantsInput>,
    window: Single<&Window, With<PrimaryWindow>>,
    camera: Single<(&Camera, &GlobalTransform, &mut Transform, &mut Projection), With<MainCamera>>,
) {
    let (cam, cam_global, mut cam_tf, mut projection) = camera.into_inner();
    let Projection::Orthographic(ortho) = projection.as_mut() else {
        return;
    };
    let cursor = window.cursor_position();
    let over_ui = egui_input.wants_any_pointer_input();

    // клавиатура
    if !egui_input.wants_any_keyboard_input() {
        if game.screen == Screen::Playing {
            if keys.just_pressed(KeyCode::Space) {
                game.paused = !game.paused;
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
            game.selected = None;
            game.country_window = None;
            game.dirty = true;
        }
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
        cam_tf.translation += (pan * 600.0 * ortho.scale * time.delta_secs()).extend(0.0);
    }

    // колесо: масштаб к курсору
    for ev in wheel.read() {
        if over_ui {
            continue;
        }
        let amount = match ev.unit {
            MouseScrollUnit::Line => ev.y * 0.12,
            MouseScrollUnit::Pixel => ev.y * 0.004,
        };
        let old = ortho.scale;
        let new = (old * (1.0 - amount)).clamp(0.12, 2.5);
        if let Some(c) = cursor
            && let Ok(before) = cam.viewport_to_world_2d(cam_global, c)
        {
            let center = cam_tf.translation.truncate();
            let after = center + (before - center) * (new / old);
            cam_tf.translation += (before - after).extend(0.0);
        }
        ortho.scale = new;
    }

    // левая кнопка: перетаскивание или выбор провинции
    if buttons.just_pressed(MouseButton::Left) && !over_ui {
        drag.start = cursor;
        drag.last = cursor;
        drag.dragging = false;
    }
    if buttons.pressed(MouseButton::Left)
        && let (Some(start), Some(last), Some(now)) = (drag.start, drag.last, cursor)
    {
        if now.distance(start) > 5.0 {
            drag.dragging = true;
        }
        if drag.dragging {
            let delta = now - last;
            cam_tf.translation.x -= delta.x * ortho.scale;
            cam_tf.translation.y += delta.y * ortho.scale;
        }
        drag.last = Some(now);
    }
    if buttons.just_released(MouseButton::Left) {
        let clicked = drag.start.is_some() && !drag.dragging;
        drag.start = None;
        drag.last = None;
        drag.dragging = false;
        if clicked && !over_ui && game.screen == Screen::Playing {
            let hit = cursor
                .and_then(|c| cam.viewport_to_world_2d(cam_global, c).ok())
                .and_then(|p| {
                    let (x, y) = world_to_cell(&game.world, p);
                    game.world.map.province_at(x, y)
                });
            game.selected = hit;
            game.dirty = true;
        }
    }
    // правая кнопка: страница страны
    if buttons.just_pressed(MouseButton::Right) && !over_ui && game.screen == Screen::Playing {
        let hit = cursor
            .and_then(|c| cam.viewport_to_world_2d(cam_global, c).ok())
            .and_then(|p| {
                let (x, y) = world_to_cell(&game.world, p);
                game.world.map.province_at(x, y)
            });
        if let Some(p) = hit {
            game.country_window = Some(game.world.provinces[p].controller);
        }
    }
}

fn shade(c: [u8; 3], k: f32) -> [u8; 3] {
    [
        (c[0] as f32 * k).min(255.0) as u8,
        (c[1] as f32 * k).min(255.0) as u8,
        (c[2] as f32 * k).min(255.0) as u8,
    ]
}

fn mix(a: [u8; 3], b: [u8; 3], t: f32) -> [u8; 3] {
    let f = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    [f(a[0], b[0]), f(a[1], b[1]), f(a[2], b[2])]
}

fn terrain_color(t: Terrain) -> [u8; 3] {
    match t {
        Terrain::Plains => [118, 150, 82],
        Terrain::Forest => [58, 104, 60],
        Terrain::Mountains => [132, 112, 90],
        Terrain::Desert => [206, 180, 120],
    }
}

/// Клетки провинции target по порядку заливки: от границы с провинцией from вглубь.
fn compute_fill_order(
    world: &World,
    cells: &[u32],
    target: ProvinceId,
    from: ProvinceId,
) -> Vec<u32> {
    let cols = world.map.cols as i32;
    let rows = world.map.rows as i32;
    let mut dist: HashMap<u32, u32> = HashMap::new();
    let mut queue = VecDeque::new();
    for &c in cells {
        let (x, y) = (c as i32 % cols, c as i32 / cols);
        let touches = [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|(dx, dy)| {
            let (nx, ny) = (x + dx, y + dy);
            nx >= 0
                && ny >= 0
                && nx < cols
                && ny < rows
                && world.map.cells[(ny * cols + nx) as usize] == from as i16
        });
        if touches {
            dist.insert(c, 0);
            queue.push_back(c);
        }
    }
    if queue.is_empty() {
        // десант через море: начинаем с клетки, ближайшей к провинции, откуда идёт удар
        let (fx, fy) = world.map.provinces[from].label;
        if let Some(&c) = cells.iter().min_by_key(|&&c| {
            let (x, y) = (c as i32 % cols, c as i32 / cols);
            (x - fx as i32).pow(2) + (y - fy as i32).pow(2)
        }) {
            dist.insert(c, 0);
            queue.push_back(c);
        }
    }
    while let Some(c) = queue.pop_front() {
        let d = dist[&c];
        let (x, y) = (c as i32 % cols, c as i32 / cols);
        for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let (nx, ny) = (x + dx, y + dy);
            if nx < 0 || ny < 0 || nx >= cols || ny >= rows {
                continue;
            }
            let n = (ny * cols + nx) as u32;
            if world.map.cells[n as usize] == target as i16 && !dist.contains_key(&n) {
                dist.insert(n, d + 1);
                queue.push_back(n);
            }
        }
    }
    let mut order: Vec<u32> = cells.to_vec();
    order.sort_by_key(|c| (dist.get(c).copied().unwrap_or(u32::MAX), *c));
    order
}

pub fn redraw_map(
    mut game: ResMut<Game>,
    mut map_image: ResMut<MapImage>,
    mut images: ResMut<Assets<Image>>,
) {
    if !game.dirty {
        return;
    }
    game.dirty = false;
    let frac = game.day_fraction();
    let world = &game.world;
    let cols = world.map.cols as i32;
    let rows = world.map.rows as i32;

    // заранее считаем порядок заливки для новых боёв
    for b in &world.battles {
        let key = (b.target, b.from);
        if !map_image.fill_order.contains_key(&key) {
            let order =
                compute_fill_order(world, &map_image.province_cells[b.target], b.target, b.from);
            map_image.fill_order.insert(key, order);
        }
    }

    let n = world.map.cells.len();
    // цвет «владельца клетки» с учётом заливки фронта
    let mut cell_country: Vec<i32> = vec![-1; n];
    for (i, &v) in world.map.cells.iter().enumerate() {
        if v >= 0 {
            cell_country[i] = world.provinces[v as usize].controller as i32;
        }
    }
    let mut contested = vec![false; n];
    for b in &world.battles {
        let order = &map_image.fill_order[&(b.target, b.from)];
        let p = (b.progress + b.rate * frac).clamp(0.0, 1.0);
        let k = ((order.len() as f32) * p).round() as usize;
        for &c in &order[..k.min(order.len())] {
            cell_country[c as usize] = b.attacker as i32;
            contested[c as usize] = true;
        }
    }

    let max_industry = world
        .provinces
        .iter()
        .map(|p| p.civilian + p.military)
        .max()
        .unwrap_or(1)
        .max(1) as f32;

    let Some(mut image) = images.get_mut(&map_image.handle) else {
        return;
    };
    let Some(data) = image.data.as_mut() else {
        return;
    };
    for y in 0..rows {
        for x in 0..cols {
            let i = (y * cols + x) as usize;
            let v = world.map.cells[i];
            let at = |dx: i32, dy: i32| -> Option<usize> {
                let (nx, ny) = (x + dx, y + dy);
                (nx >= 0 && ny >= 0 && nx < cols && ny < rows).then(|| (ny * cols + nx) as usize)
            };
            let neighbors = [at(1, 0), at(-1, 0), at(0, 1), at(0, -1)];
            let color: [u8; 3] = if v == sim::map::SEA {
                let coast = neighbors
                    .iter()
                    .flatten()
                    .any(|&j| world.map.cells[j] != sim::map::SEA);
                let base = if coast { [44, 74, 116] } else { [26, 48, 86] };
                if (x + y) % 2 == 0 {
                    base
                } else {
                    shade(base, 1.06)
                }
            } else if v == sim::map::NEUTRAL_LAND {
                if (x + y) % 2 == 0 {
                    [104, 98, 88]
                } else {
                    [98, 92, 82]
                }
            } else {
                let p = v as usize;
                let prov = &world.provinces[p];
                let def = &world.map.provinces[p];
                let owner_here = cell_country[i] as usize;
                let mut c = match game.map_mode {
                    MapMode::Political => {
                        let mut c = world.countries[owner_here].color;
                        // штриховка: занятая врагом земля
                        if prov.occupied() && !contested[i] && (x + y).rem_euclid(6) < 2 {
                            c = world.countries[prov.owner].color;
                        }
                        if contested[i] {
                            c = mix(c, [255, 255, 255], 0.18);
                        }
                        // пиксельная фактура рельефа
                        match def.terrain {
                            Terrain::Mountains if (x * 3 + y * 5) % 7 == 0 => shade(c, 0.82),
                            Terrain::Forest if (x + y * 2) % 5 == 0 => shade(c, 0.88),
                            _ => c,
                        }
                    }
                    MapMode::Terrain => {
                        let c = terrain_color(def.terrain);
                        if (x + y) % 2 == 0 { c } else { shade(c, 0.94) }
                    }
                    MapMode::Industry => {
                        let k = (prov.civilian + prov.military) as f32 / max_industry;
                        mix([60, 60, 70], [250, 190, 60], k.sqrt())
                    }
                };
                // границы
                let mut country_border = false;
                let mut province_border = false;
                for j in neighbors.iter().flatten() {
                    let w = world.map.cells[*j];
                    if w == v {
                        if cell_country[*j] != cell_country[i] {
                            country_border = true;
                        }
                        continue;
                    }
                    if w < 0 {
                        continue;
                    }
                    if cell_country[*j] != cell_country[i] {
                        country_border = true;
                    } else {
                        province_border = true;
                    }
                }
                if country_border {
                    c = shade(c, 0.42);
                } else if province_border {
                    c = shade(c, 0.8);
                }
                if game.selected == Some(p) {
                    c = if province_border || country_border {
                        [255, 255, 255]
                    } else {
                        mix(c, [255, 255, 255], 0.35)
                    };
                }
                c
            };
            let o = i * 4;
            data[o] = color[0];
            data[o + 1] = color[1];
            data[o + 2] = color[2];
            data[o + 3] = 255;
        }
    }
}
