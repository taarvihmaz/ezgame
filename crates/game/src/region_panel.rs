//! Панель «Область | Провинция» справа и подсказка при наведении (задача 18 в Linear).
//! Слева экономика области, справа всё, что нужно для войны за саму провинцию.

use bevy_egui::egui;
use egui::{Align, Align2, Button, Color32, Layout, Pos2, Rect, RichText, Sense, Stroke, Ui, Vec2};
use sim::war::{RIVER_ATTACK, RIVER_DELAY, defense};
use sim::{
    AreaId, BuildKind, Climate, CountryId, MAX_FACTORIES_PER_PROJECT, MAX_FORT, MAX_INFRASTRUCTURE,
    ProvinceId, Resource, Terrain, World,
};

use crate::ui::{GOLD, NO_OFFENSIVE, color32, country_chip};
use crate::{Game, MapMode};

/// Ширина одной колонки и промежуток между колонками.
const COLUMN: f32 = 270.0;
const GAP: f32 = 21.0;
/// Место у правого края, чтобы полоса прокрутки не ложилась на числа.
const SCROLL_BAR: f32 = 9.0;
/// Ширина всей панели вместе с рамкой.
const WIDTH: f32 = COLUMN * 2.0 + GAP + SCROLL_BAR + 14.0;
/// Где начинается панель: сразу под верхней строкой.
const TOP: f32 = 54.0;
/// Сколько провинций видно в списке, пока он не начнёт прокручиваться.
const LIST_ROWS: usize = 9;

const RED: Color32 = Color32::from_rgb(240, 110, 80);
const GREEN: Color32 = Color32::from_rgb(130, 200, 120);
const LINE: Color32 = Color32::from_rgb(70, 68, 62);
const EMPTY: Color32 = Color32::from_rgb(46, 48, 58);
const CIVILIAN: Color32 = Color32::from_rgb(110, 165, 215);
const MILITARY: Color32 = Color32::from_rgb(205, 105, 75);
const QUEUED: Color32 = Color32::from_rgb(150, 130, 80);
const FORT: Color32 = Color32::from_rgb(200, 190, 165);

/// Что игрок нажал в панели. Выполняем после отрисовки, когда мир снова можно менять.
enum Action {
    Select(ProvinceId),
    OpenCountry(CountryId),
    Build(BuildKind),
    Reinforce,
    Attack,
}

/// Что панель хочет сообщить игре за этот кадр.
#[derive(Default)]
struct Output {
    action: Option<Action>,
    /// Провинция, на строку которой навели мышь.
    highlight: Option<ProvinceId>,
}

pub fn draw(ctx: &egui::Context, game: &mut Game) {
    let mut out = Output::default();
    if let Some(p) = game.selected {
        panel(ctx, game, p, &mut out);
    }
    if game.highlighted != out.highlight {
        game.highlighted = out.highlight;
        game.dirty = true;
    }
    hover_tip(ctx, game);
}

fn panel(ctx: &egui::Context, game: &mut Game, p: ProvinceId, out: &mut Output) {
    let world = &game.world;
    let area = world.map.provinces[p].area;
    let bottom = bottom_limit(ctx, game);
    let mut open = true;
    let title = format!(
        "{} | {}",
        world.map.areas[area].name,
        world.map.province_title(p)
    );
    egui::Window::new(RichText::new(title).color(GOLD).strong())
        .id("province".into())
        .open(&mut open)
        .anchor(Align2::RIGHT_TOP, [-10.0, TOP])
        .resizable(false)
        .collapsible(false)
        .default_width(WIDTH)
        .default_height(f32::INFINITY) // сколько нужно, предел задаёт прокрутка ниже
        .show(ctx, |ui| {
            ui.spacing_mut().item_spacing = Vec2::new(6.0, 3.0);
            // место под полосу прокрутки уже есть в ширине панели (SCROLL_BAR)
            ui.spacing_mut().scroll.floating_allocated_width = 0.0;
            owner_line(ui, world, p, out);
            ui.add_space(3.0);
            let room = (bottom - ui.cursor().top() - 10.0).max(150.0);
            egui::ScrollArea::vertical()
                .max_height(room)
                .auto_shrink([false, true])
                .show(ui, |ui| two_columns(ui, game, area, p, out));
        });
    if !open {
        game.selected = None;
        game.dirty = true;
        return;
    }
    if let Some(action) = out.action.take() {
        apply(game, p, action);
    }
}

/// До какой высоты панель может расти: окно «Война» внизу справа остаётся открытым.
fn bottom_limit(ctx: &egui::Context, game: &Game) -> f32 {
    let bottom = ctx.content_rect().bottom() - 10.0;
    let Some(me) = game.world.player else {
        return bottom;
    };
    if game.world.enemies(me).is_empty() || !game.world.countries[me].alive {
        return bottom;
    }
    // egui узнаёт окно без своего id по его заголовку
    let war_window = ctx.memory(|m| m.area_rect(egui::Id::new(Some("Война"))));
    match war_window {
        Some(rect) if rect.height() > 20.0 => rect.top() - 8.0,
        _ => bottom - 320.0,
    }
}

fn two_columns(ui: &mut Ui, game: &Game, area: AreaId, p: ProvinceId, out: &mut Output) {
    let columns = ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = GAP;
        column(ui, |ui| area_column(ui, game, area, p, out));
        column(ui, |ui| province_column(ui, game, p, out));
    });
    let rect = columns.response.rect;
    let x = rect.left() + COLUMN + GAP / 2.0;
    ui.painter()
        .vline(x, rect.y_range(), Stroke::new(1.0, LINE));
}

fn column(ui: &mut Ui, content: impl FnOnce(&mut Ui)) {
    ui.allocate_ui_with_layout(Vec2::new(COLUMN, 0.0), Layout::top_down(Align::Min), |ui| {
        ui.spacing_mut().item_spacing = Vec2::new(6.0, 3.0);
        ui.set_width(COLUMN);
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
        Action::OpenCountry(c) => game.country_window = Some(c),
        Action::Build(kind) => match game.world.queue_build(me, kind, p) {
            Ok(()) => {
                game.toast(format!("{}: добавлено в очередь стройки", kind.name()));
                game.show_construction = true;
            }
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

// ---------- заголовок ----------

/// Чья это земля, кто её держит и кнопка «Открыть страну».
fn owner_line(ui: &mut Ui, world: &World, p: ProvinceId, out: &mut Output) {
    let a = world.map.provinces[p].area;
    let area = &world.areas[a];
    let holder = world.provinces[p].controller;
    ui.horizontal(|ui| {
        country_chip(ui, world, area.owner);
        ui.label(
            RichText::new(&world.countries[area.owner].name)
                .strong()
                .size(16.0),
        );
        if ui.button("Открыть страну").clicked() {
            out.action = Some(Action::OpenCountry(area.owner));
        }
        if holder != area.owner {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_space(SCROLL_BAR);
                let name = RichText::new(&world.countries[holder].name).color(RED);
                if ui.link(name).on_hover_text("Открыть страну").clicked() {
                    out.action = Some(Action::OpenCountry(holder));
                }
                country_chip(ui, world, holder);
                ui.label(RichText::new("Провинцию держит").color(RED));
            });
        }
    });
    if let Some(text) = area_status(world, a) {
        ui.label(RichText::new(text).color(RED));
    }
}

/// Занята ли область и насколько. None, если вся земля у законного владельца.
fn area_status(world: &World, a: AreaId) -> Option<String> {
    let area = &world.areas[a];
    let total = world.map.areas[a].provinces.len();
    let lost = total - world.held_in_area(a, area.owner);
    let ruler = &world.countries[area.controller].name;
    if area.occupied() && world.area_contested(a) {
        Some(format!(
            "Область: занято {lost} из {total} провинций, управляет {ruler}"
        ))
    } else if area.occupied() {
        Some(format!("Область занята целиком, управляет {ruler}"))
    } else if lost > 0 {
        Some(format!(
            "Область: занято {lost} из {total} провинций, заводами пока управляет {ruler}"
        ))
    } else {
        None
    }
}

// ---------- колонка «Область» ----------

fn area_column(ui: &mut Ui, game: &Game, a: AreaId, p: ProvinceId, out: &mut Output) {
    let world = &game.world;
    let area = &world.areas[a];
    heading(ui, "ОБЛАСТЬ");
    let unit = &world.map.areas[a].unit;
    ui.label(RichText::new(unit).size(12.0).weak())
        .on_hover_text("Какая это административная единица 1936 года");

    row(ui, "Население", format!("{:.2} млн", area.population));
    let men = world.area_manpower_per_year(a);
    let men = if area.occupied() {
        RichText::new("нет, область занята").color(RED)
    } else {
        RichText::new(format!("+{men:.0} тыс. в год"))
    };
    row(ui, "Живая сила", men)
        .on_hover_text("Сколько людей область даёт армии при нынешнем курсе экономики страны.");
    let port = if world.map.area_coastal(a) {
        "есть"
    } else {
        "нет выхода к морю"
    };
    row(ui, "Порт", port);

    section(ui, "Заводы");
    ui.horizontal(|ui| {
        ui.label(RichText::new("Гражданские").weak());
        ui.label(RichText::new(area.civilian.to_string()).color(CIVILIAN))
            .on_hover_text("Строят заводы, дороги и укрепления, делают товары для населения.");
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(RichText::new(area.military.to_string()).color(MILITARY))
                .on_hover_text("Выпускают технику для новых дивизий.");
            ui.label(RichText::new("Военные").weak());
        });
    });
    let (slots, used) = (world.slots(a), world.used_slots(a));
    row(
        ui,
        "Места под заводы",
        format!("свободно {} из {slots}", slots.saturating_sub(used)),
    )
    .on_hover_text("Мест больше там, где развиты промышленность и дороги.");
    let parts = [
        (area.civilian, CIVILIAN),
        (area.military, MILITARY),
        (used - area.factories(), QUEUED),
    ];
    pips(ui, &parts, slots)
        .on_hover_text("Синие: гражданские, красные: военные, жёлтые: в стройке, пустые: свободно");

    section(ui, "Инфраструктура");
    let queued = queued_here(world, BuildKind::Infrastructure, p);
    let level = [(area.infrastructure, GOLD), (queued, QUEUED)];
    level_row(ui, "Дороги и порты", &level, MAX_INFRASTRUCTURE);
    // те же числа, что в World::build_cost и в скорости боя (sim::war); уровень 3 это норма
    let roads = area.infrastructure as f32;
    row(
        ui,
        "Стройка",
        change(0.7 + 0.1 * roads, "быстрее", "медленнее"),
    );
    row(
        ui,
        "Наступление здесь",
        change(0.85 + 0.05 * roads, "быстрее", "медленнее"),
    );
    row(
        ui,
        "Цена из-за рельефа",
        change(world.map.area_build_cost(a), "дороже", "дешевле"),
    )
    .on_hover_text("Средняя цена стройки заводов и дорог по всем провинциям области.");

    section(ui, "Ресурсы");
    resources(ui, &area.resources);

    if Some(area.controller) == world.player {
        section(ui, "Построить в области");
        for kind in [
            BuildKind::CivilianFactory,
            BuildKind::MilitaryFactory,
            BuildKind::Infrastructure,
        ] {
            build_button(ui, world, kind, p, out);
        }
    }

    let list = &world.map.areas[a].provinces;
    section(ui, &format!("Провинции области: {}", list.len()));
    egui::ScrollArea::vertical()
        .id_salt("provinces")
        .max_height(LIST_ROWS as f32 * ROW)
        .min_scrolled_height(LIST_ROWS as f32 * ROW)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for (i, &q) in list.iter().enumerate() {
                province_row(ui, world, i + 1, q, q == p, out);
            }
        });
}

/// Ненулевые ресурсы маленькими полосками по шкале 0..10.
fn resources(ui: &mut Ui, amounts: &[u8; 5]) {
    if amounts.iter().all(|&n| n == 0) {
        ui.label(RichText::new("нет значимых").weak());
        return;
    }
    for (r, &n) in Resource::ALL.iter().zip(amounts) {
        if n == 0 {
            continue;
        }
        let color = match r {
            Resource::Coal => Color32::from_rgb(150, 150, 160),
            Resource::Iron => Color32::from_rgb(190, 105, 75),
            Resource::Oil => Color32::from_rgb(140, 115, 190),
            Resource::Rare => Color32::from_rgb(90, 180, 170),
            Resource::Grain => Color32::from_rgb(215, 185, 90),
        };
        let (rect, _) = ui.allocate_exact_size(Vec2::new(COLUMN, 17.0), Sense::hover());
        let painter = ui.painter();
        let font = egui::FontId::proportional(13.0);
        let weak = ui.visuals().weak_text_color();
        let y = rect.center().y;
        painter.text(
            Pos2::new(rect.left(), y),
            Align2::LEFT_CENTER,
            r.name(),
            font.clone(),
            weak,
        );
        painter.text(
            Pos2::new(rect.right(), y),
            Align2::RIGHT_CENTER,
            n,
            font,
            ui.visuals().text_color(),
        );
        let bar = Rect::from_min_max(
            Pos2::new(rect.left() + 118.0, y - 4.0),
            Pos2::new(rect.right() - 24.0, y + 4.0),
        );
        painter.rect_filled(bar, 0.0, EMPTY);
        let mut filled = bar;
        filled.set_width(bar.width() * (n as f32 / 10.0).min(1.0));
        painter.rect_filled(filled, 0.0, color);
    }
}

const ROW: f32 = 20.0;

/// Строка списка провинций: кто держит, город или номер, рельеф, бой, укрепления.
fn province_row(
    ui: &mut Ui,
    world: &World,
    number: usize,
    q: ProvinceId,
    selected: bool,
    out: &mut Output,
) {
    let def = &world.map.provinces[q];
    let prov = &world.provinces[q];
    let holder = &world.countries[prov.controller];
    let (rect, response) = ui.allocate_exact_size(Vec2::new(COLUMN, ROW), Sense::click());
    let painter = ui.painter();
    if selected {
        painter.rect_filled(rect, 0.0, Color32::from_rgb(92, 72, 38));
    } else if response.hovered() {
        painter.rect_filled(rect, 0.0, EMPTY);
    }
    let y = rect.center().y;
    let chip = Rect::from_center_size(Pos2::new(rect.left() + 9.0, y), Vec2::splat(12.0));
    painter.rect_filled(chip, 0.0, color32(holder.color));
    painter.rect_stroke(
        chip,
        0.0,
        Stroke::new(1.0, Color32::BLACK),
        egui::StrokeKind::Inside,
    );
    let font = egui::FontId::proportional(13.0);
    let name = match &def.city {
        Some(city) => city.clone(),
        None => format!("провинция {number}"),
    };
    let text_color = if world.is_occupied(q) {
        RED
    } else {
        ui.visuals().text_color()
    };
    painter.text(
        Pos2::new(rect.left() + 21.0, y),
        Align2::LEFT_CENTER,
        name,
        font.clone(),
        text_color,
    );
    painter.text(
        Pos2::new(rect.left() + 152.0, y),
        Align2::LEFT_CENTER,
        def.terrain.name(),
        font,
        ui.visuals().weak_text_color(),
    );
    for i in 0..prov.fort {
        let pos = Pos2::new(rect.right() - 15.0 - i as f32 * 9.0, y);
        let pip = Rect::from_center_size(pos, Vec2::splat(7.0));
        painter.rect_filled(pip, 0.0, FORT);
    }
    let fighting = world.battles.iter().any(|b| b.target == q);
    if fighting {
        let pos = Pos2::new(rect.left() + 144.0, y);
        let mark = Rect::from_center_size(pos, Vec2::splat(7.0));
        painter.rect_filled(mark, 0.0, Color32::from_rgb(220, 40, 30));
    }
    if response.hovered() {
        out.highlight = Some(q);
    }
    if response.clicked() {
        out.action = Some(Action::Select(q));
    }
    response.on_hover_ui(|ui| {
        ui.label(format!("Держит: {}", holder.name));
        ui.label(format!("Дивизии: {:.1}", prov.garrison));
        ui.label(format!("Укрепления: {} из {MAX_FORT}", prov.fort));
        if fighting {
            ui.label(RichText::new("Здесь идёт бой").color(RED));
        }
    });
}

// ---------- колонка «Провинция» ----------

fn province_column(ui: &mut Ui, game: &Game, p: ProvinceId, out: &mut Output) {
    let world = &game.world;
    let def = &world.map.provinces[p];
    let prov = &world.provinces[p];
    let climate = Climate::at(&world.map, p, world.date);
    heading(ui, "ПРОВИНЦИЯ");

    status(ui, world, p);
    capital_warning(ui, world, p);
    battles(ui, game, p);

    section(ui, "Войска и укрепления");
    row(ui, "Дивизии в обороне", format!("{:.1}", prov.garrison)).on_hover_text(format!(
        "Дивизии страны {}. Войска сами расходятся по границам и фронту.",
        world.countries[prov.controller].name
    ));
    let sent = attacking_from(world, p);
    if sent > 0.0 {
        row(ui, "Наступают отсюда", format!("{sent:.1}"));
    }
    row(ui, "Сила обороны", format!("{:.1}", defense(world, p)))
        .on_hover_ui(|ui| defense_details(ui, world, p));
    let queued = queued_here(world, BuildKind::Fort, p);
    let level = [(prov.fort, FORT), (queued, QUEUED)];
    level_row(ui, "Укрепления", &level, MAX_FORT)
        .on_hover_text("Каждый уровень усиливает оборону на 25%. Захват разрушает один уровень.");
    if let Some(name) = &prov.fort_name {
        ui.label(RichText::new(name).color(FORT).italics());
    }
    province_buttons(ui, world, p, out);

    section(ui, &format!("Местность: {}", def.terrain.name()));
    let t = def.terrain;
    row(ui, "Оборона", change(t.defense(), "сильнее", "слабее"));
    row(ui, "Движение", change(t.speed(), "быстрее", "медленнее"));
    row(ui, "Танки", change(t.tanks(), "полезнее", "слабее"));
    row(
        ui,
        "Стройка укреплений",
        change(t.build_cost(), "дороже", "дешевле"),
    );

    let season = world.date.season().name();
    section(ui, &format!("Погода: {}", climate.name.unwrap_or(season)));
    if climate.speed == 1.0 && climate.losses == 1.0 {
        ui.label(RichText::new("войскам не мешает").weak());
    } else {
        row(
            ui,
            "Движение",
            change(climate.speed, "быстрее", "медленнее"),
        );
        row(ui, "Потери в боях", change(climate.losses, "выше", "ниже"));
    }
    if climate.frozen && t == Terrain::Marsh {
        note(
            ui,
            "Болото замёрзло, пройти по нему почти так же легко, как по лесу.",
        );
    }

    section(ui, "Реки и море");
    water(ui, world, p, climate.frozen, out);
}

/// Тыл, граница, фронт, оккупация или бой.
fn status(ui: &mut Ui, world: &World, p: ProvinceId) {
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
    let mut words: Vec<(&str, Color32)> = Vec::new();
    if world.battles.iter().any(|b| b.target == p) {
        words.push(("идёт бой", RED));
    }
    if world.is_occupied(p) {
        words.push(("оккупация", RED));
    }
    if front {
        words.push(("линия фронта", RED));
    } else if sea_front {
        words.push(("враг за проливом", RED));
    } else if land {
        words.push(("граница", GOLD));
    }
    if words.is_empty() {
        words.push(("тыл", GREEN));
    }
    ui.horizontal(|ui| {
        // три слова сразу занимают всю строку, подпись уже не помещается
        if words.len() < 3 {
            ui.label(RichText::new("Положение").weak());
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            for (i, (text, color)) in words.iter().rev().enumerate() {
                if i > 0 {
                    ui.label(RichText::new("+").weak());
                }
                ui.label(RichText::new(*text).color(*color).strong());
            }
        });
    });
}

fn capital_warning(ui: &mut Ui, world: &World, p: ProvinceId) {
    let country = world.countries.iter().find(|c| c.alive && c.capital == p);
    if let Some(country) = country {
        ui.label(
            RichText::new(format!(
                "Столица. Если враг её возьмёт, {} капитулирует.",
                country.name
            ))
            .color(GOLD),
        );
    }
}

/// Бои за эту провинцию: кто наступает, насколько продвинулся и что ему мешает.
fn battles(ui: &mut Ui, game: &Game, p: ProvinceId) {
    let world = &game.world;
    for b in world.battles.iter().filter(|b| b.target == p) {
        let attacker = &world.countries[b.attacker];
        ui.horizontal(|ui| {
            country_chip(ui, world, b.attacker);
            ui.label(RichText::new(format!("Наступает {}", attacker.name)).color(RED));
        });
        let progress = (b.progress + b.rate * game.day_fraction()).clamp(0.0, 1.0);
        let text = if b.crossing > 0 {
            format!("наводят переправу, ещё {} дн.", b.crossing)
        } else if b.rate > 0.0 {
            let days = ((1.0 - progress) / b.rate).ceil();
            format!("{:.0}%, займёт через {days:.0} дн.", progress * 100.0)
        } else {
            format!("{:.0}%", progress * 100.0)
        };
        ui.add(
            egui::ProgressBar::new(progress)
                .text(text)
                .fill(Color32::from_rgb(150, 50, 36))
                .desired_width(COLUMN)
                .corner_radius(0.0),
        );
        if b.by_river {
            let weaker = (1.0 - RIVER_ATTACK) * 100.0;
            note(ui, &format!("Удар через реку, он слабее на {weaker:.0}%."));
        }
        if b.by_sea {
            note(ui, "Десант с моря, он идёт вдвое медленнее.");
        }
    }
    for b in world.battles.iter().filter(|b| b.from == p) {
        let target = format!("Удар отсюда: {}", short_name(world, b.target));
        row(ui, &target, format!("{:.0}%", b.progress * 100.0));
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
        ui.add_space(2.0);
        build_button(ui, world, BuildKind::Fort, p, out);
        let ordered = country.reinforce_orders.contains(&p);
        let (text, tip) = if ordered {
            (
                "Войска стягиваются сюда",
                "Нажмите ещё раз, чтобы отменить приказ.",
            )
        } else {
            (
                "Стянуть войска",
                "Сюда встанет втрое больше дивизий, их снимут с других участков.",
            )
        };
        if ui
            .add(wide(text).selected(ordered))
            .on_hover_text(tip)
            .clicked()
        {
            out.action = Some(Action::Reinforce);
        }
    } else if world.at_war(me, holder) {
        ui.add_space(2.0);
        let ordered = country.attack_orders.contains(&p);
        let near = world
            .map
            .neighbors(p)
            .any(|(n, _)| world.provinces[n].controller == me);
        let text = if ordered {
            "Приказ: атаковать первой"
        } else {
            "Атаковать в первую очередь"
        };
        let tip = if ordered {
            "Нажмите ещё раз, чтобы отменить приказ."
        } else {
            "Войска начнут наступление прежде всего сюда."
        };
        let response = ui
            .add_enabled(near || ordered, wide(text).selected(ordered))
            .on_hover_text(tip)
            .on_disabled_hover_text("Рядом нет ваших войск.");
        if response.clicked() {
            out.action = Some(Action::Attack);
        }
        if country.offensive < 0.01 && (near || ordered) {
            ui.label(RichText::new(NO_OFFENSIVE).color(RED).size(12.0));
        }
    }
}

/// Реки на границе, выход к морю и морские переходы.
fn water(ui: &mut Ui, world: &World, p: ProvinceId, frozen: bool, out: &mut Output) {
    let def = &world.map.provinces[p];
    if def.river_neighbors.is_empty() {
        row(ui, "Река на границе", "нет");
    } else {
        ui.label(RichText::new("Река отделяет от провинций:").weak());
        province_chips(ui, world, &def.river_neighbors, out);
        if frozen {
            note(ui, "Реки замёрзли, их переходят без штрафа.");
        } else {
            let weaker = (1.0 - RIVER_ATTACK) * 100.0;
            note(
                ui,
                &format!(
                    "Удар через реку слабее на {weaker:.0}% и {RIVER_DELAY} дня ждёт переправу."
                ),
            );
        }
    }
    row(ui, "Выход к морю", if def.coastal { "есть" } else { "нет" });
    if !def.sea_neighbors.is_empty() {
        ui.label(RichText::new("Морем можно попасть в:").weak());
        province_chips(ui, world, &def.sea_neighbors, out);
    }
}

/// Маленькие кнопки с соседями: наведение подсвечивает на карте, клик выбирает.
fn province_chips(ui: &mut Ui, world: &World, list: &[ProvinceId], out: &mut Output) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
        for &q in list {
            let holder = &world.countries[world.provinces[q].controller];
            let button = Button::new(RichText::new(short_name(world, q)).size(12.0))
                .small()
                .fill(EMPTY)
                .stroke(Stroke::new(1.0, color32(holder.color)));
            let response = ui.add(button).on_hover_text(format!(
                "{}, {}. Держит: {}",
                world.map.area_of(q).name,
                world.map.province_title(q),
                holder.name
            ));
            if response.hovered() {
                out.highlight = Some(q);
            }
            if response.clicked() {
                out.action = Some(Action::Select(q));
            }
        }
    });
}

/// Короткое имя провинции: город или область с номером («Баден 2»).
fn short_name(world: &World, p: ProvinceId) -> String {
    if let Some(city) = &world.map.provinces[p].city {
        return city.clone();
    }
    let area = world.map.area_of(p);
    let number = area.provinces.iter().position(|&q| q == p).unwrap_or(0) + 1;
    format!("{} {number}", area.name)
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

/// Кнопка стройки: справа срок, в подсказке цена или причина, почему нельзя.
fn build_button(ui: &mut Ui, world: &World, kind: BuildKind, p: ProvinceId, out: &mut Output) {
    let Some(me) = world.player else { return };
    let cost = world.build_cost(kind, p);
    let speed = world.countries[me].mode.construction_speed();
    let days = (cost / (MAX_FACTORIES_PER_PROJECT as f32 * speed)).ceil();
    let problem = build_problem(world, me, kind, p);
    let name = match kind {
        BuildKind::Fort => "Построить укрепление",
        _ => kind.name(),
    };
    let button = wide(name).right_text(RichText::new(format!("{days:.0} дн.")).weak());
    let response = ui
        .add_enabled(problem.is_none(), button)
        .on_hover_text(format!(
            "Цена: {cost:.0} заводо-дней. {MAX_FACTORIES_PER_PROJECT} заводов построят за \
             {days:.0} дн. Сейчас у вас строят {} гражд. заводов.",
            world.construction_factories(me)
        ))
        .on_disabled_hover_text(problem.unwrap_or_default());
    if response.clicked() {
        out.action = Some(Action::Build(kind));
    }
}

// ---------- мелкие детали ----------

fn wide(text: &str) -> Button<'_> {
    Button::new(text).min_size(Vec2::new(COLUMN, 22.0))
}

fn heading(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).color(GOLD).strong().size(14.0));
}

/// Подзаголовок с тонкой линией до края колонки.
fn section(ui: &mut Ui, text: &str) {
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.label(RichText::new(text).color(GOLD));
        let (rect, _) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
        ui.painter()
            .hline(rect.x_range(), rect.center().y, Stroke::new(1.0, LINE));
    });
}

/// Строка «название ... значение»: подпись слева, значение у правого края.
fn row(ui: &mut Ui, name: &str, value: impl Into<RichText>) -> egui::Response {
    ui.horizontal(|ui| {
        ui.label(RichText::new(name).weak());
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(value.into());
        });
    })
    .response
}

/// Строка с уровнем: подпись, квадратики и число. Первая часть это построенное.
fn level_row(ui: &mut Ui, name: &str, parts: &[(u32, Color32)], max: u32) -> egui::Response {
    ui.horizontal(|ui| {
        ui.label(RichText::new(name).weak());
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(format!("{} из {max}", parts[0].0));
            pips(ui, parts, max);
        });
    })
    .response
}

/// Мелкое пояснение, переносится на новую строку.
fn note(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).weak().size(12.0));
}

/// Ряд квадратиков: закрашенные по частям, остальные пустые.
fn pips(ui: &mut Ui, parts: &[(u32, Color32)], total: u32) -> egui::Response {
    let filled: u32 = parts.iter().map(|(n, _)| n).sum();
    let count = total.max(filled);
    let step = 13.0;
    let size = Vec2::new(count as f32 * step - 3.0, 12.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    let colors = parts
        .iter()
        .flat_map(|&(n, color)| std::iter::repeat_n(color, n as usize))
        .chain(std::iter::repeat(EMPTY));
    for (i, color) in colors.take(count as usize).enumerate() {
        let corner = rect.min + Vec2::new(i as f32 * step, 1.0);
        let pip = Rect::from_min_size(corner, Vec2::splat(10.0));
        ui.painter().rect_filled(pip, 0.0, color);
        ui.painter().rect_stroke(
            pip,
            0.0,
            Stroke::new(1.0, Color32::from_black_alpha(140)),
            egui::StrokeKind::Inside,
        );
    }
    response
}

/// Множитель словами: 1.4 это «сильнее на 40%», 0.5 это «медленнее на 50%».
fn change(factor: f32, more: &str, less: &str) -> String {
    let percent = ((factor - 1.0) * 100.0).round();
    if percent == 0.0 {
        "как обычно".into()
    } else if percent > 0.0 {
        format!("{more} на {percent:.0}%")
    } else {
        format!("{less} на {:.0}%", -percent)
    }
}

// ---------- подсказка при наведении на карту ----------

fn hover_tip(ctx: &egui::Context, game: &Game) {
    let world = &game.world;
    if world.newspaper.is_some() {
        return;
    }
    let (Some(p), Some(mouse)) = (game.hovered, ctx.pointer_hover_pos()) else {
        return;
    };
    // у панели, у правого и нижнего края рамка открывается в другую сторону
    let screen = ctx.content_rect();
    let panel_width = if game.selected.is_some() { WIDTH } else { 0.0 };
    let flip_x = mouse.x > screen.right() - panel_width - 260.0;
    let flip_y = mouse.y > screen.bottom() - 150.0;
    let pivot = match (flip_x, flip_y) {
        (false, false) => Align2::LEFT_TOP,
        (true, false) => Align2::RIGHT_TOP,
        (false, true) => Align2::LEFT_BOTTOM,
        (true, true) => Align2::RIGHT_BOTTOM,
    };
    let shift = Vec2::new(
        if flip_x { -12.0 } else { 16.0 },
        if flip_y { -8.0 } else { 16.0 },
    );
    egui::Area::new("map_tip".into())
        .order(egui::Order::Tooltip)
        .interactable(false)
        .pivot(pivot)
        .fixed_pos(mouse + shift)
        .show(ctx, |ui| {
            egui::Frame::new()
                .fill(Color32::from_rgb(22, 24, 30))
                .stroke(Stroke::new(1.0, Color32::from_rgb(90, 84, 70)))
                .inner_margin(egui::Margin::symmetric(8, 6))
                .show(ui, |ui| tip_text(ui, game, p));
        });
}

fn tip_text(ui: &mut Ui, game: &Game, p: ProvinceId) {
    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
    ui.spacing_mut().item_spacing = Vec2::new(6.0, 2.0);
    let world = &game.world;
    let def = &world.map.provinces[p];
    let prov = &world.provinces[p];
    let area = &world.areas[def.area];
    ui.horizontal(|ui| {
        let name = &world.map.areas[def.area].name;
        ui.label(RichText::new(name).color(GOLD).strong());
        let place = match &def.city {
            Some(city) => format!("город {city}"),
            None => def.terrain.name().to_string(),
        };
        ui.label(place);
    });
    ui.horizontal(|ui| {
        country_chip(ui, world, prov.controller);
        ui.label(&world.countries[prov.controller].name);
    });
    if world.is_occupied(p) {
        let owner = &world.countries[area.owner].name;
        ui.label(RichText::new(format!("Занято, законный владелец: {owner}")).color(RED));
    }
    let mut army = format!("Дивизии: {:.1}", prov.garrison);
    if prov.fort > 0 {
        army += &format!(", укрепления: {} из {MAX_FORT}", prov.fort);
    }
    ui.label(army);
    let extra = match game.map_mode {
        MapMode::Resources => {
            let i = Resource::ALL.iter().position(|&r| r == game.resource);
            let amount = area.resources[i.unwrap_or(0)];
            Some(format!("Добыча, {}: {amount} из 10", game.resource.name()))
        }
        MapMode::Infrastructure => Some(format!(
            "Инфраструктура: {} из {MAX_INFRASTRUCTURE}",
            area.infrastructure
        )),
        MapMode::Industry => Some(format!(
            "Заводы: {} гражд., {} воен.",
            area.civilian, area.military
        )),
        _ => None,
    };
    if let Some(text) = extra {
        ui.label(RichText::new(text).color(GOLD));
    }
}
