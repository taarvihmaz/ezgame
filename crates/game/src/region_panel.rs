//! Панель «Область | Провинция» справа (задача 18 в Linear).
//! Слева экономика области, справа всё, что нужно для войны за саму провинцию.
//! На экране числа и короткие подписи, все пояснения в подсказках.

use bevy_egui::egui;
use egui::{
    Align, Align2, Button, Color32, FontId, Label, Layout, Pos2, Rect, RichText, Sense, Stroke, Ui,
    Vec2,
};
use sim::war::{RIVER_ATTACK, RIVER_DELAY, defense};
use sim::{
    AreaId, BuildKind, Climate, CountryId, MAX_FACTORIES_PER_PROJECT, MAX_FORT, MAX_INFRASTRUCTURE,
    ProvinceId, Resource, Terrain, World,
};

use crate::Game;
use crate::dock::Dock;
use crate::kit::*;

/// Ширина одной колонки и промежуток между колонками.
const COLUMN: f32 = 190.0;
const GAP: f32 = 17.0;
/// Место у правого края, чтобы полоса прокрутки не ложилась на числа.
const SCROLL_BAR: f32 = 8.0;
/// Ширина содержимого.
const INNER: f32 = COLUMN * 2.0 + GAP;
/// Ширина всей панели вместе с рамкой.
pub const WIDTH: f32 = INNER + SCROLL_BAR + 18.0;
/// Сколько соседей показываем сразу кнопками, остальных прячем в список по щелчку.
const FEW: usize = 2;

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
    /// Провинция, на которую навели мышь в панели.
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
}

fn panel(ctx: &egui::Context, game: &mut Game, p: ProvinceId, out: &mut Output) {
    let world = &game.world;
    let area = world.map.provinces[p].area;
    let bottom = bottom_limit(ctx, game);
    let mut closed = false;
    window("province")
        .anchor(Align2::RIGHT_TOP, [-EDGE, TOP])
        .default_height(f32::INFINITY) // сколько нужно, предел задаёт прокрутка ниже
        .show(ctx, |ui| {
            ui.set_width(INNER + SCROLL_BAR);
            // место под полосу прокрутки уже есть в ширине панели (SCROLL_BAR)
            ui.spacing_mut().scroll.floating_allocated_width = 0.0;
            closed = header(ui, |ui| area_name(ui, world, area));
            place_line(ui, world, p, out);
            occupation_line(ui, world, p, out);
            let room = (bottom - ui.cursor().top() - 10.0).max(150.0);
            egui::ScrollArea::vertical()
                .max_height(room)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    two_columns(ui, game, area, p, out);
                    province_list(ui, world, area, p, out);
                });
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

/// До какой высоты панель может расти: окно «Война» внизу справа остаётся открытым.
fn bottom_limit(ctx: &egui::Context, game: &Game) -> f32 {
    let bottom = ctx.content_rect().bottom() - 10.0;
    let Some(me) = game.world.player else {
        return bottom;
    };
    if game.world.enemies(me).is_empty() || !game.world.countries[me].alive {
        return bottom;
    }
    let war_window = ctx.memory(|m| m.area_rect(egui::Id::new(crate::war_panel::WINDOW)));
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
        Action::OpenCountry(c) => game.dock = Some(Dock::Country(c)),
        Action::Build(kind) => match game.world.queue_build(me, kind, p) {
            Ok(()) => {
                game.toast(format!("{}: добавлено в очередь стройки", kind.name()));
                game.dock.get_or_insert(Dock::Construction);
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

// ---------- шапка ----------

/// Название области. Длинное обрезается, целиком оно в подсказке.
fn area_name(ui: &mut Ui, world: &World, a: AreaId) {
    let area = &world.map.areas[a];
    country_chip(ui, world, world.areas[a].owner);
    ui.scope(|ui| {
        ui.set_max_width(INNER - 40.0); // справа крестик
        let name = RichText::new(&area.name).color(GOLD).strong().size(15.0);
        ui.add(Label::new(name).truncate()).on_hover_text(format!(
            "{}\n{} (административная единица 1936 года)",
            area.name, area.unit
        ));
    });
}

/// Вторая строка: чья земля, какая провинция и что с ней происходит.
fn place_line(ui: &mut Ui, world: &World, p: ProvinceId, out: &mut Output) {
    let owner = world.owner_of(p);
    ui.horizontal(|ui| {
        let name = &world.countries[owner].name;
        if ui.link(name).on_hover_text("Открыть страну").clicked() {
            out.action = Some(Action::OpenCountry(owner));
        }
        let capital = world.countries.iter().find(|c| c.alive && c.capital == p);
        if let (Some(country), Some(city)) = (capital, &world.map.provinces[p].city) {
            ui.label(RichText::new(format!("столица {city}")).color(GOLD))
                .on_hover_text(format!(
                    "Если враг возьмёт столицу, {} капитулирует.",
                    country.name
                ));
        } else {
            ui.label(world.map.province_title(p));
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.add_space(SCROLL_BAR);
            for (text, color, tip) in status(world, p).into_iter().rev() {
                ui.label(RichText::new(text).color(color).strong())
                    .on_hover_text(tip);
            }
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

/// Кто держит занятую землю. Если всё у законного владельца, строки нет.
fn occupation_line(ui: &mut Ui, world: &World, p: ProvinceId, out: &mut Output) {
    let a = world.map.provinces[p].area;
    let area = &world.areas[a];
    let holder = world.provinces[p].controller;
    let total = world.map.areas[a].provinces.len();
    let lost = total - world.held_in_area(a, area.owner);
    if lost == 0 && !area.occupied() {
        return;
    }
    ui.horizontal(|ui| {
        if holder != area.owner {
            ui.label(RichText::new("Занята, держит").color(RED));
            country_chip(ui, world, holder);
            let name = RichText::new(&world.countries[holder].name).color(RED);
            if ui.link(name).on_hover_text("Открыть страну").clicked() {
                out.action = Some(Action::OpenCountry(holder));
            }
        }
        let text = format!("в области занято {lost} из {total}");
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.add_space(SCROLL_BAR);
            ui.label(RichText::new(text).color(RED).size(SMALL))
                .on_hover_text(format!(
                    "Провинций в чужих руках: {lost} из {total}. Заводами области управляет {}.",
                    world.countries[area.controller].name
                ));
        });
    });
}

// ---------- колонка «Область» ----------

fn area_column(ui: &mut Ui, game: &Game, a: AreaId, p: ProvinceId, out: &mut Output) {
    let world = &game.world;
    let area = &world.areas[a];
    section(ui, "Область");
    row(ui, "Население", format!("{:.2} млн", area.population));
    if area.occupied() {
        row(ui, "Живая сила", RichText::new("нет").color(RED))
            .on_hover_text("Область занята и людей в армию не даёт.");
    } else {
        let men = world.area_manpower_per_year(a);
        row(ui, "Живая сила", format!("+{men:.0} тыс. в год"))
            .on_hover_text("Сколько людей область даёт армии при нынешнем курсе экономики страны.");
    }
    factories(ui, world, a);

    let queued = queued_here(world, BuildKind::Infrastructure, p);
    let level = [(area.infrastructure, GOLD), (queued, QUEUED)];
    level_line(ui, "Инфраструктура", &level, MAX_INFRASTRUCTURE)
        .on_hover_ui(|ui| infrastructure_details(ui, world, a, queued));

    resources(ui, &area.resources);

    if Some(area.controller) == world.player {
        section(ui, "Построить");
        for kind in [
            BuildKind::CivilianFactory,
            BuildKind::MilitaryFactory,
            BuildKind::Infrastructure,
        ] {
            build_button(ui, world, kind, p, out);
        }
    }
}

/// Заводы: числа, полоса квадратиков и свободные места.
fn factories(ui: &mut Ui, world: &World, a: AreaId) {
    let area = &world.areas[a];
    let (slots, used) = (world.slots(a), world.used_slots(a));
    let building = used - area.factories();
    let free = slots.saturating_sub(used);
    ui.horizontal(|ui| {
        ui.label(RichText::new("Заводы").weak());
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(RichText::new(format!("{} воен.", area.military)).color(MILITARY))
                .on_hover_text("Военные заводы выпускают технику для новых дивизий.");
            ui.label(RichText::new(format!("{} гражд.", area.civilian)).color(CIVILIAN))
                .on_hover_text(
                    "Гражданские заводы строят заводы, дороги и укрепления, делают товары для \
                     населения.",
                );
        });
    });
    let mut tip = format!(
        "Места под заводы: свободно {free} из {slots}. Мест больше там, где развиты \
         промышленность и дороги.\nСиние: гражданские, красные: военные, жёлтые: в стройке, \
         пустые: свободно."
    );
    if building > 0 {
        tip += &format!("\nСейчас в очереди стройки: {building}.");
    }
    let parts = [
        (area.civilian, CIVILIAN),
        (area.military, MILITARY),
        (building, QUEUED),
    ];
    ui.horizontal(|ui| {
        squares(ui, &parts, slots.max(used)).on_hover_text(&tip);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let text = RichText::new(format!("свободно {free}")).weak().size(SMALL);
            ui.label(text).on_hover_text(&tip);
        });
    });
}

/// Квадратики заводов, лишние переходят на следующий ряд: справа ещё подпись.
fn squares(ui: &mut Ui, parts: &[(u32, Color32)], total: u32) -> egui::Response {
    let step = 11.0;
    let in_row = 10;
    let rows = total.div_ceil(in_row);
    let size = Vec2::new(in_row as f32 * step, rows as f32 * step);
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    let colors = parts
        .iter()
        .flat_map(|&(n, color)| std::iter::repeat_n(color, n as usize))
        .chain(std::iter::repeat(EMPTY));
    for (i, color) in (0..total).zip(colors) {
        let at = Vec2::new((i % in_row) as f32, (i / in_row) as f32) * step;
        let square = Rect::from_min_size(rect.min + at, Vec2::splat(step - 2.0));
        ui.painter().rect_filled(square, 0.0, color);
    }
    response
}

/// Уровень: подпись, квадратики и число. Короче, чем `level_row`, чтобы влезть в колонку.
fn level_line(ui: &mut Ui, name: &str, parts: &[(u32, Color32)], max: u32) -> egui::Response {
    ui.horizontal(|ui| {
        ui.label(RichText::new(name).weak());
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(parts[0].0.to_string());
            pips(ui, parts, max);
        });
    })
    .response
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

/// Ненулевые ресурсы: цветной квадратик, название и число.
fn resources(ui: &mut Ui, amounts: &[u8; 5]) {
    let tip = "Добыча по шкале от 0 до 10.";
    if amounts.iter().all(|&n| n == 0) {
        row(ui, "Ресурсы", RichText::new("нет значимых").weak()).on_hover_text(tip);
        return;
    }
    section(ui, "Ресурсы");
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(10.0, 1.0);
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
            let font = FontId::proportional(13.0);
            let text = ui.painter().layout_no_wrap(
                format!("{} {n}", r.name()),
                font,
                ui.visuals().text_color(),
            );
            let size = Vec2::new(text.size().x + 13.0, 17.0);
            let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
            let y = rect.center().y;
            let square = Rect::from_center_size(Pos2::new(rect.left() + 4.5, y), Vec2::splat(9.0));
            ui.painter().rect_filled(square, 0.0, color);
            let at = Pos2::new(rect.left() + 13.0, y - text.size().y / 2.0);
            ui.painter().galley(at, text, Color32::WHITE);
            response.on_hover_text(tip);
        }
    });
}

// ---------- колонка «Провинция» ----------

fn province_column(ui: &mut Ui, game: &Game, p: ProvinceId, out: &mut Output) {
    let world = &game.world;
    let prov = &world.provinces[p];
    let climate = Climate::at(&world.map, p, world.date);
    section(ui, "Провинция");
    battles(ui, game, p);
    ui.horizontal(|ui| {
        big_number(ui, prov.garrison, "дивизии").on_hover_text(format!(
            "Дивизии страны {}. Войска сами расходятся по границам и фронту.",
            world.countries[prov.controller].name
        ));
        big_number(ui, defense(world, p), "сила обороны")
            .on_hover_ui(|ui| defense_details(ui, world, p));
    });
    let sent = attacking_from(world, p);
    if sent > 0.0 {
        row(ui, "Наступают отсюда", format!("{sent:.1}"))
            .on_hover_text("Столько дивизий ушло отсюда в наступление на соседей.");
    }
    let queued = queued_here(world, BuildKind::Fort, p);
    let level = [(prov.fort, FORT), (queued, QUEUED)];
    level_line(ui, "Укрепления", &level, MAX_FORT).on_hover_text(format!(
        "Уровень {} из {MAX_FORT}. Каждый усиливает оборону на 25%. Захват разрушает один \
         уровень.",
        prov.fort
    ));
    if let Some(name) = &prov.fort_name {
        ui.label(RichText::new(name).color(FORT).italics().size(SMALL));
    }
    province_buttons(ui, world, p, out);

    section(ui, "Местность");
    terrain_line(ui, world.map.provinces[p].terrain, climate.frozen);
    weather_line(ui, world, &climate);
    water(ui, world, p, climate.frozen, out);
}

/// Крупное число с мелкой подписью под ним, на половину колонки.
fn big_number(ui: &mut Ui, value: f32, name: &str) -> egui::Response {
    let size = Vec2::new((COLUMN - 6.0) / 2.0, 34.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter().text(
        rect.left_top(),
        Align2::LEFT_TOP,
        format!("{value:.1}"),
        FontId::proportional(18.0),
        Color32::WHITE,
    );
    ui.painter().text(
        rect.left_bottom(),
        Align2::LEFT_BOTTOM,
        name,
        FontId::proportional(SMALL),
        ui.visuals().weak_text_color(),
    );
    response
}

/// Название и то, что отличается от обычного: «Горы: оборона +40%, движение −50%».
fn effects(ui: &mut Ui, name: &str, list: &[(&str, f32)], nothing: &str) -> egui::Response {
    let parts: Vec<String> = list
        .iter()
        .map(|&(what, factor)| (what, ((factor - 1.0) * 100.0).round()))
        .filter(|&(_, percent)| percent != 0.0)
        .map(|(what, percent)| {
            let sign = if percent > 0.0 { "+" } else { "−" };
            format!("{what}\u{a0}{sign}{:.0}%", percent.abs())
        })
        .collect();
    let mut first = name.chars();
    let name: String = first
        .next()
        .into_iter()
        .flat_map(char::to_uppercase)
        .chain(first)
        .collect();
    let details = if parts.is_empty() {
        nothing.to_string()
    } else {
        parts.join(", ")
    };
    let mut text = egui::text::LayoutJob::default();
    let format = |color| egui::TextFormat::simple(FontId::proportional(12.0), color);
    text.append(&name, 0.0, format(Color32::from_gray(220)));
    text.append(
        &format!(": {details}"),
        0.0,
        format(Color32::from_gray(165)),
    );
    ui.add(Label::new(text).wrap())
}

fn terrain_line(ui: &mut Ui, t: Terrain, frozen: bool) {
    let list = [
        ("оборона", t.defense()),
        ("движение", t.speed()),
        ("танки", t.tanks()),
    ];
    effects(ui, t.name(), &list, "без особенностей").on_hover_ui(|ui| {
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
    let name = climate.name.unwrap_or(world.date.season().name());
    let list = [("движение", climate.speed), ("потери", climate.losses)];
    effects(ui, name, &list, "войскам не мешает").on_hover_ui(|ui| {
        ui.label("Погода");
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

/// Бои за эту провинцию: кто наступает, насколько продвинулся и что ему мешает.
fn battles(ui: &mut Ui, game: &Game, p: ProvinceId) {
    let world = &game.world;
    for b in world.battles.iter().filter(|b| b.target == p) {
        let attacker = &world.countries[b.attacker];
        ui.horizontal(|ui| {
            country_chip(ui, world, b.attacker);
            let text = RichText::new(format!("Наступает {}", attacker.name)).color(RED);
            ui.add(Label::new(text).truncate());
        });
        let progress = (b.progress + b.rate * game.day_fraction()).clamp(0.0, 1.0);
        let text = if b.crossing > 0 {
            format!("переправа, ещё {} дн.", b.crossing)
        } else if b.rate > 0.0 {
            let days = ((1.0 - progress) / b.rate).ceil();
            format!("{:.0}%, займёт через {days:.0} дн.", progress * 100.0)
        } else {
            format!("{:.0}%", progress * 100.0)
        };
        ui.add(
            egui::ProgressBar::new(progress)
                .text(RichText::new(text).size(12.0))
                .fill(Color32::from_rgb(150, 50, 36))
                .desired_width(COLUMN)
                .desired_height(15.0)
                .corner_radius(0.0),
        );
        if b.by_river {
            let weaker = (1.0 - RIVER_ATTACK) * 100.0;
            note(ui, &format!("Через реку: удар слабее на {weaker:.0}%"));
        }
        if b.by_sea {
            note(ui, "Десант с моря: вдвое медленнее");
        }
    }
    for b in world.battles.iter().filter(|b| b.from == p) {
        ui.horizontal(|ui| {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(format!("{:.0}%", b.progress * 100.0));
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    let target = format!("Удар на {}", short_name(world, b.target));
                    ui.add(Label::new(RichText::new(target).weak()).truncate());
                });
            });
        });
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
        let ordered = country.attack_orders.contains(&p);
        let near = world
            .map
            .neighbors(p)
            .any(|(n, _)| world.provinces[n].controller == me);
        let (text, tip) = if ordered {
            (
                "Приказ: атаковать первой",
                "Нажмите ещё раз, чтобы отменить приказ.",
            )
        } else {
            ("Атаковать", "Войска начнут наступление прежде всего сюда.")
        };
        let response = ui
            .add_enabled(near || ordered, wide(text).selected(ordered))
            .on_hover_text(tip)
            .on_disabled_hover_text("Рядом нет ваших войск.");
        if response.clicked() {
            out.action = Some(Action::Attack);
        }
        if country.offensive < 0.01 && (near || ordered) {
            ui.label(RichText::new("В наступлении 0% сил").color(RED).size(SMALL))
                .on_hover_text(NO_OFFENSIVE);
        }
    }
}

/// Реки на границе, выход к морю и морские переходы.
fn water(ui: &mut Ui, world: &World, p: ProvinceId, frozen: bool, out: &mut Output) {
    let def = &world.map.provinces[p];
    if def.river_neighbors.is_empty() && !def.coastal && def.sea_neighbors.is_empty() {
        ui.label(RichText::new("Рек и моря рядом нет").weak().size(12.0));
        return;
    }
    if !def.river_neighbors.is_empty() {
        let tip = if frozen {
            "Река отделяет от этих провинций. Она замёрзла, её переходят без штрафа.".to_string()
        } else {
            let weaker = (1.0 - RIVER_ATTACK) * 100.0;
            format!(
                "Река отделяет от этих провинций. Удар через неё слабее на {weaker:.0}% и \
                 {RIVER_DELAY} дня ждёт переправу."
            )
        };
        neighbors(ui, world, "За рекой", &tip, &def.river_neighbors, out);
    }
    if !def.sea_neighbors.is_empty() {
        let tip = "В эти провинции можно попасть морем. Десант идёт вдвое медленнее.";
        neighbors(ui, world, "Морем", tip, &def.sea_neighbors, out);
    } else if def.coastal {
        ui.label(RichText::new("Есть выход к морю").weak().size(12.0));
    }
}

/// Строка с соседями: одного или двух видно сразу, остальные открываются щелчком.
fn neighbors(
    ui: &mut Ui,
    world: &World,
    name: &str,
    tip: &str,
    list: &[ProvinceId],
    out: &mut Output,
) {
    let label = RichText::new(format!("{name}:")).weak().size(12.0);
    if list.len() <= FEW {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(4.0, 3.0);
            ui.label(label).on_hover_text(tip);
            for &q in list {
                neighbor_chip(ui, world, q, out);
            }
        });
        return;
    }
    let names: Vec<String> = list.iter().map(|&q| short_name(world, q)).collect();
    ui.horizontal(|ui| {
        ui.label(label).on_hover_text(tip);
        let text = RichText::new(format!("провинций: {} ⏷", list.len())).size(12.0);
        ui.menu_button(text, |ui| {
            ui.set_max_width(240.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                for &q in list {
                    neighbor_chip(ui, world, q, out);
                }
            });
        })
        .response
        .on_hover_text(format!("{tip}\n{}", names.join(", ")));
    });
}

/// Кнопка с соседом: наведение подсвечивает на карте, щелчок выбирает.
fn neighbor_chip(ui: &mut Ui, world: &World, q: ProvinceId, out: &mut Output) {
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

// ---------- провинции области ----------

/// Все провинции области плашками на всю ширину: города по имени, остальные по номеру.
fn province_list(ui: &mut Ui, world: &World, a: AreaId, p: ProvinceId, out: &mut Output) {
    let list = &world.map.areas[a].provinces;
    ui.scope(|ui| {
        ui.set_max_width(INNER);
        section(ui, &format!("Провинции области: {}", list.len()));
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
            for (i, &q) in list.iter().enumerate() {
                province_chip(ui, world, i + 1, q, q == p, out);
            }
        });
    });
}

/// Плашка: слева цвет того, кто держит, снизу укрепления, красный угол означает бой.
fn province_chip(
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
    let name = def.city.clone().unwrap_or_else(|| number.to_string());
    let color = if selected {
        Color32::WHITE
    } else if world.is_occupied(q) {
        RED
    } else {
        ui.visuals().text_color()
    };
    let text = ui
        .painter()
        .layout_no_wrap(name, FontId::proportional(12.0), color);
    let size = Vec2::new((text.size().x + 14.0).max(28.0), 19.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let painter = ui.painter();
    let fill = if selected {
        Color32::from_rgb(110, 84, 40)
    } else if response.hovered() {
        Color32::from_rgb(72, 74, 86)
    } else {
        EMPTY
    };
    painter.rect_filled(rect, 0.0, fill);
    let mut stripe = rect;
    stripe.set_width(4.0);
    painter.rect_filled(stripe, 0.0, color32(holder.color));
    let middle = rect.center() + Vec2::new(2.0, -1.0);
    painter.galley(middle - text.size() / 2.0, text, color);
    for i in 0..prov.fort {
        let at = Pos2::new(rect.left() + 6.0 + i as f32 * 4.0, rect.bottom() - 3.0);
        painter.rect_filled(Rect::from_min_size(at, Vec2::new(3.0, 2.0)), 0.0, FORT);
    }
    let fighting = world.battles.iter().any(|b| b.target == q);
    if fighting {
        let corner = Rect::from_min_size(rect.right_top() - Vec2::new(5.0, 0.0), Vec2::splat(5.0));
        painter.rect_filled(corner, 0.0, Color32::from_rgb(235, 50, 35));
    }
    if response.hovered() {
        out.highlight = Some(q);
    }
    if response.clicked() {
        out.action = Some(Action::Select(q));
    }
    response.on_hover_ui(|ui| {
        ui.label(format!(
            "{}, {}",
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

/// Кнопка стройки: справа срок, в подсказке цена или причина, почему нельзя.
fn build_button(ui: &mut Ui, world: &World, kind: BuildKind, p: ProvinceId, out: &mut Output) {
    let Some(me) = world.player else { return };
    let cost = world.build_cost(kind, p);
    let speed = world.countries[me].mode.construction_speed();
    let days = (cost / (MAX_FACTORIES_PER_PROJECT as f32 * speed)).ceil();
    let problem = build_problem(world, me, kind, p);
    let name = match kind {
        BuildKind::Fort => "Укрепить",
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
    Button::new(text).min_size(Vec2::new(COLUMN, 20.0))
}
