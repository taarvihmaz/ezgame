//! Окно «Область | Провинция» в левом нижнем углу (задача 18 в Linear).
//! Слева экономика области, справа всё, что нужно для войны за саму провинцию.
//! На экране значки с числами, все пояснения в подсказках.

use bevy_egui::egui;
use egui::{
    Align, Align2, Color32, FontId, Label, Layout, Pos2, Rect, Response, RichText, Sense, Stroke,
    Ui, Vec2,
};
use sim::war::{RIVER_ATTACK, RIVER_DELAY, defense};
use sim::{
    AreaId, BuildKind, Climate, CountryId, MAX_FACTORIES_PER_PROJECT, MAX_FORT, MAX_INFRASTRUCTURE,
    ProvinceId, Resource, Terrain, World,
};

use crate::Game;
use crate::dock::Dock;
use crate::icons::{self, ICON, Icon};
use crate::kit::*;

/// Ширина колонок и промежуток между ними.
const AREA: f32 = 208.0;
const PROVINCE: f32 = 224.0;
const GAP: f32 = 18.0;
/// Ширина содержимого.
const INNER: f32 = AREA + PROVINCE + GAP;
/// Ширина всего окна вместе с рамкой.
#[allow(dead_code)]
pub const WIDTH: f32 = INNER + 2.0 * PADDING;
/// Высота колонок: меньше не бывает, чтобы окно не прыгало, больше уходит в прокрутку.
const MIN_COLUMNS: f32 = 146.0;
const MAX_COLUMNS: f32 = 178.0;
/// Два ряда плашек с провинциями.
const CHIP: f32 = 20.0;
const CHIP_ROWS: f32 = CHIP * 2.0 + 4.0;
/// Флаги внутри строк.
const SMALL_FLAG: Vec2 = Vec2::new(24.0, 16.0);

/// Что игрок нажал в окне. Выполняем после отрисовки, когда мир снова можно менять.
enum Action {
    Select(ProvinceId),
    OpenCountry(CountryId),
    Build(BuildKind),
    Reinforce,
    Attack,
}

/// Что окно хочет сообщить игре за этот кадр.
#[derive(Default)]
struct Output {
    action: Option<Action>,
    /// Провинция, на которую навели мышь в окне.
    highlight: Option<ProvinceId>,
}

pub fn draw(ctx: &egui::Context, game: &mut Game) {
    let mut out = Output::default();
    if let Some(p) = game.selected {
        area_window(ctx, game, p, &mut out);
    }
    if game.highlighted != out.highlight {
        game.highlighted = out.highlight;
        game.dirty = true;
    }
}

fn area_window(ctx: &egui::Context, game: &mut Game, p: ProvinceId, out: &mut Output) {
    let world = &game.world;
    let area = world.map.provinces[p].area;
    // открытое меню слева отодвигает окно вправо
    let left = if game.dock.is_some() {
        EDGE + LEFT_TOTAL + EDGE
    } else {
        EDGE
    };
    let mut closed = false;
    let offset = Vec2::new(left, -EDGE);
    panel(ctx, "province", Align2::LEFT_BOTTOM, offset, |ui| {
        ui.set_width(INNER);
        ui.spacing_mut().scroll.floating_allocated_width = 0.0;
        closed = title(ui, world, p, out);
        ui.add_space(2.0);
        egui::ScrollArea::vertical()
            .id_salt("columns")
            .max_height(MAX_COLUMNS)
            .min_scrolled_height(MAX_COLUMNS)
            .show(ui, |ui| two_columns(ui, game, area, p, out));
        ui.add_space(3.0);
        province_list(ui, world, area, p, out);
    });
    if closed {
        game.selected = None;
        game.dirty = true;
        return;
    }
    if let Some(action) = out.action.take() {
        apply(game, p, action);
    }
}

fn two_columns(ui: &mut Ui, game: &Game, area: AreaId, p: ProvinceId, out: &mut Output) {
    let columns = ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = GAP;
        column(ui, AREA, |ui| area_column(ui, game, area, p, out));
        column(ui, PROVINCE, |ui| province_column(ui, game, p, out));
    });
    let rect = columns.response.rect;
    let x = rect.left() + AREA + GAP / 2.0;
    ui.painter()
        .vline(x, rect.y_range(), Stroke::new(1.0, LINE));
}

fn column(ui: &mut Ui, width: f32, content: impl FnOnce(&mut Ui)) {
    let size = Vec2::new(width, MIN_COLUMNS);
    ui.allocate_ui_with_layout(size, Layout::top_down(Align::Min), |ui| {
        ui.spacing_mut().item_spacing = Vec2::new(5.0, 4.0);
        ui.set_width(width);
        ui.set_min_height(MIN_COLUMNS);
        content(ui);
    });
}

fn apply(game: &mut Game, p: ProvinceId, action: Action) {
    let Some(me) = game.world.player else { return };
    match action {
        Action::Select(q) => {
            game.selected = Some(q);
            game.dirty = true;
        }
        Action::OpenCountry(c) => game.dock = Some(Dock::Country(c)),
        Action::Build(kind) => match game.world.queue_build(me, kind, p) {
            // окно «Стройка» не открываем: оно сдвинуло бы это окно из-под мыши
            Ok(()) => game.toast(format!("{}: добавлено в очередь стройки", kind.name())),
            Err(e) => game.toast(e),
        },
        Action::Reinforce => {
            if let Err(e) = game.world.toggle_reinforce_order(me, p) {
                game.toast(e);
            }
            game.dirty = true;
        }
        Action::Attack => {
            if let Err(e) = game.world.toggle_attack_order(me, p) {
                game.toast(e);
            }
            game.dirty = true;
        }
    }
}

// ---------- шапка ----------

/// Флаг, имя области крупно, под ним провинция и её положение. True, если окно закрыли.
fn title(ui: &mut Ui, world: &World, p: ProvinceId, out: &mut Output) -> bool {
    let a = world.map.provinces[p].area;
    let area = &world.areas[a];
    header(ui, |ui| {
        let owner = &world.countries[area.owner].name;
        let flag = icons::flag(ui, world, area.owner, Vec2::new(60.0, 40.0));
        if flag
            .on_hover_text(format!("{owner}. Открыть страну"))
            .clicked()
        {
            out.action = Some(Action::OpenCountry(area.owner));
        }
        ui.add_space(4.0);
        let width = ui.available_width() - 44.0; // справа крестик
        ui.allocate_ui_with_layout(Vec2::new(width, 40.0), Layout::top_down(Align::Min), |ui| {
            ui.set_width(width);
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.spacing_mut().interact_size.y = 16.0;
            name_line(ui, world, a);
            place_line(ui, world, p, out);
        });
    })
}

/// Имя области, справа сколько её провинций в чужих руках.
fn name_line(ui: &mut Ui, world: &World, a: AreaId) {
    let def = &world.map.areas[a];
    let area = &world.areas[a];
    let total = def.provinces.len();
    let lost = total - world.held_in_area(a, area.owner);
    ends(
        ui,
        |ui| {
            if lost > 0 || area.occupied() {
                let text = RichText::new(format!("занято {lost} из {total}"));
                ui.label(text.color(RED)).on_hover_text(format!(
                    "Провинций области в чужих руках: {lost} из {total}. Заводами области \
                     управляет {}.",
                    world.countries[area.controller].name
                ));
            }
        },
        |ui| {
            let name = RichText::new(&def.name).size(BIG);
            ui.add(Label::new(name).truncate()).on_hover_text(format!(
                "{}\n{} (административная единица 1936 года)",
                def.name, def.unit
            ));
        },
    );
}

/// Кто держит, какая это провинция и что с ней происходит.
fn place_line(ui: &mut Ui, world: &World, p: ProvinceId, out: &mut Output) {
    let holder = world.provinces[p].controller;
    ends(
        ui,
        |ui| {
            for (text, color, tip) in status(world, p).into_iter().rev() {
                ui.label(RichText::new(text).color(color))
                    .on_hover_text(tip);
            }
        },
        |ui| {
            let mut name = RichText::new(&world.countries[holder].name);
            if holder != world.owner_of(p) {
                ui.label(RichText::new("держит").color(RED))
                    .on_hover_text("Провинция занята чужими войсками.");
                icons::flag(ui, world, holder, SMALL_FLAG);
                name = name.color(RED);
            }
            if ui.link(name).on_hover_text("Открыть страну").clicked() {
                out.action = Some(Action::OpenCountry(holder));
            }
            let capital = world.countries.iter().find(|c| c.alive && c.capital == p);
            if let (Some(country), Some(city)) = (capital, &world.map.provinces[p].city) {
                let tip = format!(
                    "Столица. Если враг возьмёт её, {} капитулирует.",
                    country.name
                );
                icons::show(ui, Icon::Capital).on_hover_text(&tip);
                ui.add(Label::new(city).truncate()).on_hover_text(tip);
            } else {
                let place = world.map.province_title(p);
                ui.add(Label::new(RichText::new(place).color(WEAK)).truncate());
            }
        },
    );
}

/// Строка с двумя краями: правый занимает сколько нужно, левый получает остальное.
fn ends(ui: &mut Ui, right: impl FnOnce(&mut Ui), left: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            right(ui);
            ui.with_layout(Layout::left_to_right(Align::Center), left);
        });
    });
}

/// Бой, фронт, граница или тыл: слово, цвет и пояснение.
fn status(world: &World, p: ProvinceId) -> Vec<(&'static str, Color32, &'static str)> {
    let me = world.provinces[p].controller;
    let mut land = false; // чужая страна по соседству
    let mut front = false; // враг по соседству на суше
    let mut sea_front = false; // враг через пролив
    for (n, by_sea) in world.map.neighbors(p) {
        let other = world.provinces[n].controller;
        if other == me {
            continue;
        }
        let hostile = world.at_war(me, other);
        land |= !by_sea;
        front |= hostile && !by_sea;
        sea_front |= hostile && by_sea;
    }
    let mut words = Vec::new();
    if world.battles.iter().any(|b| b.target == p) {
        words.push(("бой", RED, "За эту провинцию идёт бой."));
    }
    if front {
        words.push(("фронт", RED, "Рядом вражеские войска."));
    } else if sea_front {
        words.push(("враг за проливом", RED, "Враг может высадиться с моря."));
    } else if land {
        words.push(("граница", GOLD, "Рядом чужая страна, войны с ней нет."));
    }
    if words.is_empty() {
        words.push(("тыл", GREEN, "Чужих войск рядом нет."));
    }
    words
}

// ---------- колонка «Область» ----------

fn area_column(ui: &mut Ui, game: &Game, a: AreaId, p: ProvinceId, out: &mut Output) {
    let world = &game.world;
    let area = &world.areas[a];
    ui.horizontal(|ui| {
        let people = format!("{:.2} млн", area.population);
        icon_text(ui, Icon::Population, &people, INK).on_hover_text("Население области");
        ui.add_space(4.0);
        if area.occupied() {
            icon_text(ui, Icon::Manpower, "нет", RED)
                .on_hover_text("Живая сила: область занята и людей в армию не даёт.");
        } else {
            let men = world.area_manpower_per_year(a);
            icon_text(ui, Icon::Manpower, &format!("+{men:.0} тыс."), INK).on_hover_text(
                "Живая сила: сколько людей в год область даёт армии при нынешнем курсе \
                 экономики страны.",
            );
        }
        if world.map.area_coastal(a) {
            ui.add_space(4.0);
            icons::show(ui, Icon::Port).on_hover_text("Порт: область выходит к морю");
        }
    });
    factories(ui, world, a);

    let queued = queued_here(world, BuildKind::Infrastructure, p);
    let level = [(area.infrastructure, GOLD), (queued, QUEUED)];
    ui.horizontal(|ui| {
        icons::show(ui, Icon::Road)
            .union(pips(ui, &level, MAX_INFRASTRUCTURE))
            .on_hover_ui(|ui| infrastructure_details(ui, world, a, queued));
    });

    resources(ui, &area.resources);

    if Some(area.controller) == world.player {
        ui.add_space(1.0);
        ui.label(RichText::new("Построить, дней").color(WEAK).size(SMALL));
        ui.add_space(-4.0);
        ui.horizontal(|ui| {
            for kind in [
                BuildKind::CivilianFactory,
                BuildKind::MilitaryFactory,
                BuildKind::Infrastructure,
            ] {
                build_button(ui, world, kind, p, out);
            }
        });
    }
}

/// Значок и число за ним, одна подсказка на оба.
fn icon_text(ui: &mut Ui, icon: Icon, text: &str, color: Color32) -> Response {
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.x = 3.0;
        ui.horizontal(|ui| {
            let mark = icons::show(ui, icon);
            mark.union(ui.label(RichText::new(text).color(color)))
        })
        .inner
    })
    .inner
}

/// Места под заводы клетками: построенные, в стройке и свободные.
fn factories(ui: &mut Ui, world: &World, a: AreaId) {
    const STEP: f32 = 20.0; // десять клеток помещаются в один ряд
    let area = &world.areas[a];
    let (slots, used) = (world.slots(a), world.used_slots(a));
    let building = used - area.factories();
    let total = slots.max(used);
    let in_row = ((AREA + 1.0) / STEP) as u32;
    let size = Vec2::new(
        total.min(in_row) as f32 * STEP - 1.0,
        total.div_ceil(in_row) as f32 * STEP - 1.0,
    );
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    let cells = [
        (area.civilian, Some(Icon::Civilian), CARD),
        (area.military, Some(Icon::Military), CARD),
        (building, Some(Icon::Build), QUEUED),
        (slots.saturating_sub(used), None, EMPTY),
    ];
    let cells = cells
        .iter()
        .flat_map(|&(n, icon, fill)| std::iter::repeat_n((icon, fill), n as usize));
    for (i, (icon, fill)) in (0u32..).zip(cells) {
        let at = Vec2::new((i % in_row) as f32, (i / in_row) as f32) * STEP;
        let cell = Rect::from_min_size(rect.min + at, Vec2::splat(STEP - 1.0));
        let border = if icon.is_some() { INK } else { WEAK };
        ui.painter().rect_filled(cell, 0.0, border);
        ui.painter().rect_filled(cell.shrink(1.0), 0.0, fill);
        if let Some(icon) = icon {
            let at = (cell.center() - Vec2::splat(ICON / 2.0)).floor();
            icons::paint(ui.painter(), at, icon, true);
        }
    }
    response.on_hover_ui(|ui| {
        ui.label(format!(
            "Гражданские заводы: {}. Строят заводы, дороги и укрепления, делают товары для \
             населения.",
            area.civilian
        ));
        ui.label(format!(
            "Военные заводы: {}. Выпускают технику для новых дивизий.",
            area.military
        ));
        if building > 0 {
            ui.label(format!("В очереди стройки: {building}"));
        }
        ui.label(format!(
            "Свободно мест: {} из {slots}. Инфраструктура добавляет места.",
            slots.saturating_sub(used)
        ));
    });
}

/// На что влияет инфраструктура: те же числа, что в World::build_cost и в sim::war.
fn infrastructure_details(ui: &mut Ui, world: &World, a: AreaId, queued: u32) {
    let level = world.areas[a].infrastructure;
    let roads = level as f32;
    let port = if world.map.area_coastal(a) {
        "есть"
    } else {
        "нет, область без выхода к морю"
    };
    ui.label(format!(
        "Дороги и порты: уровень {level} из {MAX_INFRASTRUCTURE}"
    ));
    if queued > 0 {
        ui.label(format!("В очереди стройки: ещё {queued}"));
    }
    ui.label(format!(
        "Стройка здесь: {}",
        change(0.7 + 0.1 * roads, "быстрее", "медленнее")
    ));
    ui.label(format!(
        "Наступление здесь: {}",
        change(0.85 + 0.05 * roads, "быстрее", "медленнее")
    ));
    ui.label(format!(
        "Цена стройки из-за рельефа: {}",
        change(world.map.area_build_cost(a), "дороже", "дешевле")
    ));
    ui.label(format!("Порт: {port}"));
}

/// Ненулевые ресурсы: значок и число.
fn resources(ui: &mut Ui, amounts: &[u8; 5]) {
    if amounts.iter().all(|&n| n == 0) {
        ui.label(RichText::new("Ресурсов нет").color(WEAK))
            .on_hover_text("Значимой добычи в области нет.");
        return;
    }
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 7.0;
        for (r, &n) in Resource::ALL.iter().zip(amounts) {
            if n == 0 {
                continue;
            }
            let icon = match r {
                Resource::Coal => Icon::Coal,
                Resource::Iron => Icon::Iron,
                Resource::Oil => Icon::Oil,
                Resource::Rare => Icon::Rare,
                Resource::Grain => Icon::Grain,
            };
            icon_text(ui, icon, &n.to_string(), INK)
                .on_hover_text(format!("Добыча, {}: {n} из 10", r.name()));
        }
    });
}

// ---------- колонка «Провинция» ----------

fn province_column(ui: &mut Ui, game: &Game, p: ProvinceId, out: &mut Output) {
    let world = &game.world;
    let prov = &world.provinces[p];
    let climate = Climate::at(&world.map, p, world.date);
    battles(ui, game, p);
    ui.horizontal(|ui| {
        big_number(ui, Icon::Division, prov.garrison).on_hover_text(format!(
            "Дивизии страны {}. Войска сами расходятся по границам и фронту.",
            world.countries[prov.controller].name
        ));
        let sent = attacking_from(world, p);
        if sent > 0.0 {
            icon_text(ui, Icon::War, &format!("{sent:.1}"), RED)
                .on_hover_ui(|ui| attack_details(ui, world, p, sent));
        }
        ui.add_space(8.0);
        big_number(ui, Icon::Fort, defense(world, p)).on_hover_ui(|ui| {
            ui.label("Сила обороны");
            defense_details(ui, world, p);
        });
    });
    province_buttons(ui, world, p, out);
    let queued = queued_here(world, BuildKind::Fort, p);
    let level = [(prov.fort, FORT), (queued, QUEUED)];
    ui.horizontal(|ui| {
        let name = match &prov.fort_name {
            Some(name) => RichText::new(name).color(GOLD),
            None => RichText::new("Укрепления").color(WEAK),
        };
        let width = PROVINCE - MAX_FORT as f32 * 13.0 - 8.0;
        let label = ui
            .scope(|ui| {
                ui.set_max_width(width);
                ui.add(Label::new(name).truncate())
            })
            .inner;
        label
            .union(pips(ui, &level, MAX_FORT))
            .on_hover_text(format!(
                "Укрепления: уровень {} из {MAX_FORT}. Каждый усиливает оборону на 25%. Захват \
                 разрушает один уровень.",
                prov.fort
            ));
    });
    terrain_line(ui, world.map.provinces[p].terrain, climate.frozen);
    weather_line(ui, world, &climate);
    water(ui, world, p, climate.frozen, out);
}

/// Значок и крупное число.
fn big_number(ui: &mut Ui, icon: Icon, value: f32) -> Response {
    let mark = icons::show(ui, icon);
    mark.union(ui.label(RichText::new(format!("{value:.1}")).size(BIG)))
}

/// Отличие от обычного: значок и проценты. Зелёное помогает, красное мешает.
fn effect(ui: &mut Ui, icon: Icon, factor: f32, more_is_good: bool) {
    let percent = ((factor - 1.0) * 100.0).round();
    if percent == 0.0 {
        return;
    }
    let good = (percent > 0.0) == more_is_good;
    let sign = if percent > 0.0 { "+" } else { "−" };
    let text = format!("{sign}{:.0}%", percent.abs());
    icon_text(ui, icon, &text, if good { GREEN } else { RED });
}

fn terrain_line(ui: &mut Ui, t: Terrain, frozen: bool) {
    ui.horizontal(|ui| {
        icon_text(ui, Icon::Terrain, t.name(), INK);
        effect(ui, Icon::Fort, t.defense(), true);
        effect(ui, Icon::Play, t.speed(), true);
        effect(ui, Icon::Tank, t.tanks(), true);
    })
    .response
    .on_hover_ui(|ui| {
        ui.label(format!("Местность: {}", t.name()));
        ui.label(format!(
            "Оборона: {}",
            change(t.defense(), "сильнее", "слабее")
        ));
        ui.label(format!(
            "Движение: {}",
            change(t.speed(), "быстрее", "медленнее")
        ));
        ui.label(format!(
            "Танки: {}",
            change(t.tanks(), "полезнее", "слабее")
        ));
        ui.label(format!(
            "Стройка укреплений: {}",
            change(t.build_cost(), "дороже", "дешевле")
        ));
        if frozen && t == Terrain::Marsh {
            ui.label("Болото замёрзло, пройти по нему почти так же легко, как по лесу.");
        }
    });
}

fn weather_line(ui: &mut Ui, world: &World, climate: &Climate) {
    let full = climate.name.unwrap_or(world.date.season().name());
    // длинное «суровая зима, реки замёрзли» целиком стоит в подсказке
    let short = if climate.frozen { "мороз" } else { full };
    ui.horizontal(|ui| {
        match climate.name {
            None => sun(ui),
            Some(_) if climate.losses > 1.0 => icon_text(ui, Icon::Snow, short, INK),
            Some(_) => icon_text(ui, Icon::River, short, INK),
        };
        if climate.name.is_none() {
            ui.label(short);
        }
        effect(ui, Icon::Play, climate.speed, true);
        effect(ui, Icon::Manpower, climate.losses, false);
    })
    .response
    .on_hover_ui(|ui| {
        ui.label(format!("Погода: {full}"));
        ui.label(format!(
            "Движение: {}",
            change(climate.speed, "быстрее", "медленнее")
        ));
        ui.label(format!(
            "Потери в боях: {}",
            change(climate.losses, "выше", "ниже")
        ));
    });
}

/// Солнце: погода войскам не мешает.
fn sun(ui: &mut Ui) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(ICON), Sense::hover());
    let dot = |x: f32, y: f32, w: f32, h: f32| {
        let at = rect.min + Vec2::new(x, y) * PIXEL;
        let block = Rect::from_min_size(at, Vec2::new(w, h) * PIXEL);
        ui.painter().rect_filled(block, 0.0, QUEUED);
    };
    dot(3.0, 2.0, 3.0, 5.0);
    dot(2.0, 3.0, 5.0, 3.0);
    for (x, y) in [(4.0, 0.0), (4.0, 8.0), (0.0, 4.0), (8.0, 4.0)] {
        dot(x, y, 1.0, 1.0);
    }
    for (x, y) in [(1.0, 1.0), (7.0, 1.0), (1.0, 7.0), (7.0, 7.0)] {
        dot(x, y, 1.0, 1.0);
    }
    response
}

/// Бои за эту провинцию: чей удар, насколько продвинулся и что ему мешает.
fn battles(ui: &mut Ui, game: &Game, p: ProvinceId) {
    let world = &game.world;
    for b in world.battles.iter().filter(|b| b.target == p) {
        let attacker = &world.countries[b.attacker];
        let progress = (b.progress + b.rate * game.day_fraction()).clamp(0.0, 1.0);
        let text = if b.crossing > 0 {
            format!("переправа, ещё {} дн.", b.crossing)
        } else if b.rate > 0.0 {
            let days = ((1.0 - progress) / b.rate).ceil();
            format!("{:.0}%, ещё {days:.0} дн.", progress * 100.0)
        } else {
            format!("{:.0}%", progress * 100.0)
        };
        ui.horizontal(|ui| {
            icons::flag(ui, world, b.attacker, SMALL_FLAG);
            if b.by_river {
                icons::show(ui, Icon::River);
            }
            if b.by_sea {
                icons::show(ui, Icon::Port);
            }
            let size = Vec2::new(ui.available_width(), 18.0);
            let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
            ui.painter().add(pixel_rect(rect, EMPTY, BORDER));
            let mut done = rect.shrink(PIXEL);
            done.set_width(done.width() * progress);
            ui.painter().rect_filled(done, 0.0, QUEUED);
            ui.painter().text(
                rect.center(),
                Align2::CENTER_CENTER,
                text,
                FontId::proportional(SMALL),
                INK,
            );
        })
        .response
        .on_hover_ui(|ui| {
            ui.label(format!(
                "Наступает {}. Полоса заполнится, и провинция будет взята.",
                attacker.name
            ));
            if b.by_river {
                let weaker = (1.0 - RIVER_ATTACK) * 100.0;
                ui.label(format!("Через реку: удар слабее на {weaker:.0}%"));
            }
            if b.by_sea {
                ui.label("Десант с моря: вдвое медленнее");
            }
        });
    }
}

/// Куда наступают отсюда и насколько продвинулись.
fn attack_details(ui: &mut Ui, world: &World, p: ProvinceId, sent: f32) {
    ui.label(format!("Наступают отсюда на соседей, дивизий: {sent:.1}"));
    for b in world.battles.iter().filter(|b| b.from == p) {
        let target = short_name(world, b.target);
        ui.label(format!("{target}: {:.0}%", b.progress * 100.0));
    }
}

/// Сколько дивизий ушло из провинции в наступление на соседей.
fn attacking_from(world: &World, p: ProvinceId) -> f32 {
    let holder = world.provinces[p].controller;
    let here = world
        .battles
        .iter()
        .filter(|b| b.from == p && b.attacker == holder)
        .count();
    let all = world
        .battles
        .iter()
        .filter(|b| b.attacker == holder)
        .count();
    if here == 0 {
        return 0.0;
    }
    let country = &world.countries[holder];
    country.army() * country.offensive * here as f32 / all as f32
}

/// Из чего складывается сила обороны (формула sim::war::defense).
fn defense_details(ui: &mut Ui, world: &World, p: ProvinceId) {
    let prov = &world.provinces[p];
    let country = &world.countries[prov.controller];
    let terrain = world.map.provinces[p].terrain;
    ui.label(format!("Дивизии: {:.1}", prov.garrison));
    ui.label(format!(
        "Танки: ×{:.2}",
        country.quality_on(terrain.tanks())
    ));
    ui.label(format!("Местность: ×{:.2}", terrain.defense()));
    ui.label(format!("Укрепления: ×{:.2}", 1.0 + 0.25 * prov.fort as f32));
    if country.capital == p {
        ui.label("Столица: ×1.15");
    }
}

fn province_buttons(ui: &mut Ui, world: &World, p: ProvinceId, out: &mut Output) {
    let Some(me) = world.player else { return };
    let holder = world.provinces[p].controller;
    let country = &world.countries[me];
    if holder == me {
        let ordered = country.reinforce_orders.contains(&p);
        let tip = if ordered {
            "Войска стягиваются сюда. Нажмите ещё раз, чтобы отменить приказ."
        } else {
            "Сюда встанет втрое больше дивизий, их снимут с других участков."
        };
        ui.horizontal(|ui| {
            build_button(ui, world, BuildKind::Fort, p, out);
            let width = ui.available_width();
            let button = PixelButton::new("Стянуть войска")
                .on(ordered)
                .min_size([width, 24.0]);
            if ui.add(button).on_hover_text(tip).clicked() {
                out.action = Some(Action::Reinforce);
            }
        });
    } else if world.at_war(me, holder) {
        let ordered = country.attack_orders.contains(&p);
        let near = world
            .map
            .neighbors(p)
            .any(|(n, _)| world.provinces[n].controller == me);
        let (text, tip) = if ordered {
            (
                "Атакуем первой",
                "Приказ отдан. Нажмите ещё раз, чтобы отменить.",
            )
        } else {
            ("Атаковать", "Войска начнут наступление прежде всего сюда.")
        };
        let idle = country.offensive < 0.01 && (near || ordered);
        ui.horizontal(|ui| {
            let width = if idle { 124.0 } else { PROVINCE };
            let button = PixelButton::new(text)
                .icon(Icon::War)
                .danger()
                .on(ordered)
                .min_size([width, 24.0]);
            let response = ui
                .add_enabled(near || ordered, button)
                .on_hover_text(tip)
                .on_disabled_hover_text("Рядом нет ваших войск.");
            if response.clicked() {
                out.action = Some(Action::Attack);
            }
            if idle {
                icon_text(ui, Icon::Alert, "сил 0%", RED).on_hover_text(NO_OFFENSIVE);
            }
        });
    }
}

/// Соседи за рекой и за морем: кнопки со списками.
fn water(ui: &mut Ui, world: &World, p: ProvinceId, frozen: bool, out: &mut Output) {
    let def = &world.map.provinces[p];
    if def.river_neighbors.is_empty() && !def.coastal && def.sea_neighbors.is_empty() {
        return;
    }
    ui.horizontal(|ui| {
        if !def.river_neighbors.is_empty() {
            let tip = if frozen {
                "Река отделяет от этих провинций. Она замёрзла, её переходят без штрафа."
                    .to_string()
            } else {
                let weaker = (1.0 - RIVER_ATTACK) * 100.0;
                format!(
                    "Река отделяет от этих провинций. Удар через неё слабее на {weaker:.0}% и \
                     {RIVER_DELAY} дня ждёт переправу."
                )
            };
            let list = &def.river_neighbors;
            neighbors(ui, world, Icon::River, "За рекой", &tip, list, out);
        }
        if !def.sea_neighbors.is_empty() {
            let tip = "В эти провинции можно попасть морем. Десант идёт вдвое медленнее.";
            let list = &def.sea_neighbors;
            neighbors(ui, world, Icon::Port, "Морем", tip, list, out);
        } else if def.coastal {
            icon_text(ui, Icon::Port, "берег", INK)
                .on_hover_text("Есть выход к морю, но высадиться отсюда не на кого.");
        }
    });
}

/// Кнопка с числом соседей, по щелчку открывается их список.
fn neighbors(
    ui: &mut Ui,
    world: &World,
    icon: Icon,
    name: &str,
    tip: &str,
    list: &[ProvinceId],
    out: &mut Output,
) {
    let button = PixelButton::new(format!("{name}: {}", list.len())).icon(icon);
    let response = ui.add(button);
    egui::Popup::menu(&response)
        .align(egui::RectAlign::TOP_START)
        .show(|ui| {
            ui.set_max_width(260.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                for &q in list {
                    let name = short_name(world, q);
                    province_chip(ui, world, name, q, false, out);
                }
            });
        });
    let names: Vec<String> = list.iter().map(|&q| short_name(world, q)).collect();
    response.on_hover_text(format!("{tip}\n{}", names.join(", ")));
}

// ---------- провинции области ----------

/// Все провинции области плашками: города по имени, остальные по номеру.
/// Видно два ряда, остальное прокручивается.
fn province_list(ui: &mut Ui, world: &World, a: AreaId, p: ProvinceId, out: &mut Output) {
    let list = &world.map.areas[a].provinces;
    let (line, _) = ui.allocate_exact_size(Vec2::new(INNER, 1.0), Sense::hover());
    ui.painter().rect_filled(line, 0.0, LINE);
    ui.add_space(2.0);
    egui::ScrollArea::vertical()
        .id_salt(("provinces", a))
        .max_height(CHIP_ROWS)
        .min_scrolled_height(CHIP_ROWS)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            ui.set_max_width(INNER - 10.0); // справа полоса прокрутки
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                ui.spacing_mut().interact_size.y = CHIP;
                ui.label(RichText::new("Провинции").color(WEAK))
                    .on_hover_text("Провинции этой области. Щелчок выбирает, наведение покажет.");
                for (i, &q) in list.iter().enumerate() {
                    let city = world.map.provinces[q].city.clone();
                    let name = city.unwrap_or_else(|| (i + 1).to_string());
                    province_chip(ui, world, name, q, q == p, out);
                }
            });
        });
}

/// Плашка: слева цвет того, кто держит, снизу укрепления, красный угол означает бой.
fn province_chip(
    ui: &mut Ui,
    world: &World,
    name: String,
    q: ProvinceId,
    selected: bool,
    out: &mut Output,
) {
    let def = &world.map.provinces[q];
    let prov = &world.provinces[q];
    let holder = &world.countries[prov.controller];
    let font = FontId::proportional(SMALL);
    let text = ui
        .painter()
        .layout_no_wrap(name, font, Color32::PLACEHOLDER);
    let size = Vec2::new((text.size().x + 18.0).max(30.0), CHIP);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let painter = ui.painter();
    let (fill, ink) = if selected {
        (GOLD, CARD)
    } else if response.hovered() {
        (HOVER, INK)
    } else if world.is_occupied(q) {
        (CARD, RED)
    } else {
        (CARD, INK)
    };
    painter.rect_filled(rect, 0.0, INK);
    painter.rect_filled(rect.shrink(1.0), 0.0, fill);
    let mut stripe = rect.shrink(1.0);
    stripe.set_width(5.0);
    painter.rect_filled(stripe, 0.0, color32(holder.color));
    let middle = rect.center() + Vec2::new(3.0, 0.0) - text.size() / 2.0;
    painter.galley(middle.round(), text, ink);
    for i in 0..prov.fort {
        let at = Pos2::new(rect.left() + 8.0 + i as f32 * 4.0, rect.bottom() - 3.0);
        let mark = Rect::from_min_size(at, Vec2::new(3.0, 2.0));
        painter.rect_filled(mark, 0.0, if selected { CARD } else { FORT });
    }
    let fighting = world.battles.iter().any(|b| b.target == q);
    if fighting {
        let corner = Rect::from_min_size(rect.right_top() - Vec2::new(6.0, 0.0), Vec2::splat(6.0));
        painter.rect_filled(corner, 0.0, RED);
    }
    if response.hovered() {
        out.highlight = Some(q);
    }
    if response.clicked() {
        out.action = Some(Action::Select(q));
    }
    response.on_hover_ui(|ui| {
        ui.label(format!(
            "{}, {}, {}",
            world.map.area_of(q).name,
            world.map.province_title(q),
            def.terrain.name()
        ));
        ui.label(format!("Держит: {}", holder.name));
        ui.label(format!("Дивизии: {:.1}", prov.garrison));
        ui.label(format!("Укрепления: {} из {MAX_FORT}", prov.fort));
        if fighting {
            ui.label(RichText::new("Здесь идёт бой").color(RED));
        }
    });
}

// ---------- стройка ----------

/// Сколько таких строек уже стоит в очереди в этой области (укрепления: в провинции).
fn queued_here(world: &World, kind: BuildKind, p: ProvinceId) -> u32 {
    let area = world.map.provinces[p].area;
    world
        .countries
        .iter()
        .flat_map(|c| &c.queue)
        .filter(|b| b.kind == kind)
        .filter(|b| {
            if kind.for_province() {
                b.province == p
            } else {
                world.map.provinces[b.province].area == area
            }
        })
        .count() as u32
}

/// Почему здесь нельзя строить. None, если можно (те же правила, что в World::queue_build).
fn build_problem(world: &World, me: CountryId, kind: BuildKind, p: ProvinceId) -> Option<String> {
    let a = world.map.provinces[p].area;
    let area = &world.areas[a];
    let queued = queued_here(world, kind, p);
    match kind {
        BuildKind::Fort if world.provinces[p].fort + queued >= MAX_FORT => Some(format!(
            "Укрепления уже на максимуме ({MAX_FORT}), считая стройки в очереди."
        )),
        BuildKind::Infrastructure if area.infrastructure + queued >= MAX_INFRASTRUCTURE => {
            Some(format!(
                "Инфраструктура уже на максимуме ({MAX_INFRASTRUCTURE}), считая стройки в очереди."
            ))
        }
        BuildKind::CivilianFactory | BuildKind::MilitaryFactory if area.owner != me => {
            Some("Заводы можно строить только на своей земле, а эта область занята.".into())
        }
        BuildKind::CivilianFactory | BuildKind::MilitaryFactory
            if world.used_slots(a) >= world.slots(a) =>
        {
            Some("Нет свободных мест под заводы. Инфраструктура добавляет места.".into())
        }
        _ => None,
    }
}

/// Кнопка стройки: значок и срок, в подсказке название, цена или причина, почему нельзя.
fn build_button(ui: &mut Ui, world: &World, kind: BuildKind, p: ProvinceId, out: &mut Output) {
    let Some(me) = world.player else { return };
    let cost = world.build_cost(kind, p);
    let speed = world.countries[me].mode.construction_speed();
    let days = (cost / (MAX_FACTORIES_PER_PROJECT as f32 * speed)).ceil();
    let problem = build_problem(world, me, kind, p);
    let (icon, what) = match kind {
        BuildKind::CivilianFactory => (Icon::Civilian, "Построить гражданский завод"),
        BuildKind::MilitaryFactory => (Icon::Military, "Построить военный завод"),
        BuildKind::Infrastructure => (Icon::Road, "Улучшить дороги и порты области"),
        BuildKind::Fort => (Icon::Fort, "Построить укрепления в провинции"),
    };
    let button = match kind {
        BuildKind::Fort => PixelButton::new("Укрепить"),
        _ => PixelButton::new(format!("{days:.0}"))
            .icon(icon)
            .min_size([(AREA - 10.0) / 3.0, 24.0]),
    };
    let response = ui
        .add_enabled(problem.is_none(), button)
        .on_hover_text(format!(
            "{what}\nСрок: {days:.0} дн., если строят {MAX_FACTORIES_PER_PROJECT} заводов. Цена: \
             {cost:.0} заводо-дней.\nСейчас у вас строят {} гражд. заводов.",
            world.construction_factories(me)
        ))
        .on_disabled_hover_text(format!("{what}\n{}", problem.unwrap_or_default()));
    if response.clicked() {
        out.action = Some(Action::Build(kind));
    }
}
