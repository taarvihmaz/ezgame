//! Вкладка «Страна»: своя страна с курсом экономики или чужая с войной и миром.

use bevy_egui::egui;
use egui::{Align2, Color32, FontId, Label, Pos2, Rect, RichText, Sense, Ui, UiBuilder, Vec2};
use sim::{CountryId, EconomyMode, Resource, World};

use crate::Game;
use crate::dock::Dock;
use crate::icons::{self, ICON, Icon};
use crate::kit::{
    self, BIG, BORDER, CARD, EMPTY, GOLD, GREEN, HOVER, INK, LEFT_WIDTH, LINE, PIXEL, PixelButton,
    QUEUED, RED, SMALL, TEXT, WEAK,
};

/// Высота строки со значком.
const ROW: f32 = 20.0;
/// Высота кнопок войны, мира и возврата.
const ACTION: f32 = 32.0;
/// Правые края двух колонок: «у них» и «у вас», «сейчас» и «станет».
const FIRST: f32 = 224.0;
const SECOND: f32 = LEFT_WIDTH - 2.0;
/// Сколько дней идёт война, прежде чем противник станет говорить о мире (правило мира).
const TALKS_AFTER: u32 = 30;
/// Если врагов больше, на плашках остаются одни флаги.
const NAMED_ENEMIES: usize = 4;

/// Что игрок нажал на странице страны.
enum CountryAction {
    SetMode(EconomyMode),
    DeclareWar,
    OfferPeace,
    Open(CountryId),
}

pub fn content(ui: &mut Ui, game: &mut Game, c: CountryId) {
    let Some(me) = game.world.player else { return };
    let world = &game.world;
    let alive = world.countries[c].alive;
    ui.spacing_mut().item_spacing.y = 2.0;
    // кнопка сама рисует себя бледной, вторая бледность от egui её пачкает
    ui.visuals_mut().disabled_alpha = 1.0;
    let mut action = None;
    title(ui, world, c);
    ui.add_space(3.0);
    if !alive {
        ui.label(RichText::new("Страна капитулировала").color(RED));
        if c != me && back_button(ui, world, me, LEFT_WIDTH) {
            action = Some(CountryAction::Open(me));
        }
    } else {
        action = wars(ui, world, c, me);
        ui.add_space(2.0);
        if c == me {
            own_facts(ui, world, c);
            resources(ui, world, c);
            action = action.or(economy(ui, world, c).map(CountryAction::SetMode));
        } else {
            comparison(ui, world, c, me);
            resources(ui, world, c);
            action = action.or(war_and_peace(ui, world, c, me));
        }
    }
    match action {
        Some(CountryAction::SetMode(mode)) => game.world.set_mode(me, mode),
        Some(CountryAction::DeclareWar) => {
            match game.world.declare_war(me, c) {
                Ok(()) => game.toast(format!("Война: {}", game.world.countries[c].name)),
                Err(e) => game.toast(e),
            }
            game.dirty = true;
        }
        Some(CountryAction::OfferPeace) => {
            if game.world.offer_peace(me, c) {
                game.toast("Мир заключён");
                game.dirty = true;
            } else {
                game.toast("Противник отказался от мира");
            }
        }
        Some(CountryAction::Open(other)) => game.dock = Some(Dock::Country(other)),
        None => {}
    }
}

/// Большой флаг, имя, правитель и столица.
fn title(ui: &mut Ui, world: &World, c: CountryId) {
    let country = &world.countries[c];
    let capital = match &world.map.provinces[country.capital].city {
        Some(city) => city,
        None => &world.map.area_of(country.capital).name,
    };
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        icons::flag(ui, world, c, Vec2::new(90.0, 60.0)).on_hover_text(&country.name);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            ui.add(Label::new(RichText::new(&country.name).size(BIG)).truncate());
            let leader = RichText::new(&country.leader).size(SMALL);
            ui.add(Label::new(leader).truncate())
                .on_hover_text("Правитель");
            let width = ui.available_width();
            cell(ui, width, Icon::Capital, capital, INK).on_hover_text("Столица");
        });
    });
}

fn text(ui: &Ui, at: Pos2, align: Align2, what: &str, size: f32, color: Color32) -> Rect {
    ui.painter()
        .text(at, align, what, FontId::proportional(size), color)
}

/// Значок и число на месте постоянной ширины: соседи не двигаются, когда число растёт.
fn cell(ui: &mut Ui, width: f32, icon: Icon, value: &str, color: Color32) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, ROW), Sense::hover());
    icon_text(ui, rect.left_center(), icon, value, color);

    response
}

/// Рисует значок и текст справа от него, возвращает правый край.
fn icon_text(ui: &Ui, left: Pos2, icon: Icon, value: &str, color: Color32) -> f32 {
    let corner = Pos2::new(left.x, (left.y - ICON / 2.0).round());
    icons::paint(ui.painter(), corner, icon, true);
    let at = left + Vec2::new(ICON + 4.0, 0.0);
    text(ui, at, Align2::LEFT_CENTER, value, TEXT, color).right()
}

/// С кем воюет страна: плашки с флагами. Щелчок по плашке открывает страну врага.
fn wars(ui: &mut Ui, world: &World, c: CountryId, me: CountryId) -> Option<CountryAction> {
    let enemies = world.enemies(c);
    if enemies.is_empty() {
        cell(ui, LEFT_WIDTH, Icon::Peace, "Ни с кем не воюет", GREEN);
        ui.add_space(2.0); // высота как у плашек войны: окно не прыгает
        return None;
    }
    let mut action = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::splat(4.0);
        icons::show(ui, Icon::War).on_hover_text("Воюет с этими странами");
        let named = enemies.len() <= NAMED_ENEMIES;
        for e in enemies {
            let mut name = world.countries[e].name.clone();
            if e == me {
                name += " (вы)";
            }
            let hint = format!("Война: {name}. Открыть страну");
            let label = if named { name.as_str() } else { "" };
            if enemy(ui, world, e, label).on_hover_text(hint).clicked() {
                action = Some(CountryAction::Open(e));
            }
        }
    });
    action
}

/// Плашка врага: флаг и имя в красной рамке.
fn enemy(ui: &mut Ui, world: &World, e: CountryId, name: &str) -> egui::Response {
    const FLAG: Vec2 = Vec2::new(24.0, 16.0);
    let font = FontId::proportional(SMALL);
    let label = ui.painter().layout_no_wrap(name.to_owned(), font, INK);
    let tail = if name.is_empty() {
        0.0
    } else {
        label.size().x + 5.0
    };
    let size = Vec2::new(FLAG.x + tail + 10.0, 24.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let at = Rect::from_min_size(rect.min + Vec2::new(5.0, 4.0), FLAG);
    let place = ui.painter().add(egui::Shape::Noop);
    let mut inside = ui.new_child(UiBuilder::new().max_rect(at));
    let response = response | icons::flag(&mut inside, world, e, FLAG);
    let fill = if response.hovered() { HOVER } else { CARD };
    ui.painter().set(place, kit::pixel_rect(rect, fill, RED));
    let y = (rect.center().y - label.size().y / 2.0).round();
    ui.painter()
        .galley(Pos2::new(at.right() + 5.0, y), label, INK);
    response
}

const POPULATION: &str = "Население. Чем больше людей, тем быстрее копится живая сила.";
const MANPOWER: &str = "Живая сила: люди, готовые к службе. На одну новую дивизию нужно 10 тыс.";
const DIVISIONS: &str = "Все дивизии страны, вместе с танковыми.";
const TANKS: &str = "Танковые дивизии. Усиливают всю армию.";
const LAND: &str = "Области / провинции под контролем. Область состоит из нескольких провинций.";
const CIVILIANS: &str = "Гражданские заводы. Строят заводы, дороги и укрепления. Часть занята товарами для населения. Занятые чужие области дают половину.";
const MILITARIES: &str =
    "Военные заводы. Выпускают технику для новых дивизий. Занятые чужие области дают половину.";

fn land(world: &World, c: CountryId) -> String {
    format!("{} / {}", world.area_count(c), world.province_count(c))
}

/// Главные числа своей страны: три колонки, две строки.
fn own_facts(ui: &mut Ui, world: &World, c: CountryId) {
    let country = &world.countries[c];
    let whole = |v: f32| format!("{v:.0}");
    kit::pixel_box(ui, CARD, LINE, 6, |ui| {
        ui.spacing_mut().item_spacing = Vec2::new(0.0, 4.0);
        let width = LEFT_WIDTH - 12.0;
        let columns = [94.0, 100.0, width - 194.0];
        ui.horizontal(|ui| {
            let people = format!("{:.1} млн", world.population(c));
            let men = format!("{:.0} тыс.", country.manpower);
            cell(ui, columns[0], Icon::Population, &people, INK).on_hover_text(POPULATION);
            cell(ui, columns[1], Icon::Manpower, &men, INK).on_hover_text(MANPOWER);
            cell(ui, columns[2], Icon::Areas, &land(world, c), INK).on_hover_text(LAND);
        });
        ui.horizontal(|ui| {
            let civilian = whole(world.civilian_factories(c));
            let military = whole(world.military_factories(c));
            cell(ui, 48.0, Icon::Division, &whole(country.army()), INK).on_hover_text(DIVISIONS);
            cell(ui, 46.0, Icon::Tank, &whole(country.armor), INK).on_hover_text(TANKS);
            cell(ui, columns[1], Icon::Civilian, &civilian, INK).on_hover_text(CIVILIANS);
            cell(ui, columns[2], Icon::Military, &military, INK).on_hover_text(MILITARIES);
        });
    });
}

/// Чужая страна рядом с нашей: числа «у них» и «у вас».
fn comparison(ui: &mut Ui, world: &World, c: CountryId, me: CountryId) {
    let (they, we) = (&world.countries[c], &world.countries[me]);
    let whole = |v: f32| format!("{v:.0}");
    let thousands = |v: f32| format!("{v:.0} тыс.");
    let millions = |v: f32| format!("{v:.1} млн");
    columns_header(ui, "", "у них", "у вас")
        .on_hover_text("Красное: у них больше, чем у вас. Зелёное: меньше.");
    let mut row = |icon, name, a: f32, b: f32, show: &dyn Fn(f32) -> String, tip| {
        let (a_text, b_text) = (show(a), show(b));
        let color = if a_text == b_text {
            INK
        } else if a > b {
            RED
        } else {
            GREEN
        };
        table_row(ui, icon, name, (&a_text, color), (&b_text, INK)).on_hover_text(tip);
    };
    let civilian = |c| world.civilian_factories(c);
    let military = |c| world.military_factories(c);
    let people = |c| world.population(c);
    let (army, our_army) = (they.army(), we.army());
    row(Icon::Division, "Дивизии", army, our_army, &whole, DIVISIONS);
    row(Icon::Tank, "Танковые", they.armor, we.armor, &whole, TANKS);
    let (a, b) = (military(c), military(me));
    row(Icon::Military, "Военные заводы", a, b, &whole, MILITARIES);
    let (a, b) = (civilian(c), civilian(me));
    row(Icon::Civilian, "Гражд. заводы", a, b, &whole, CIVILIANS);
    let (a, b) = (they.manpower, we.manpower);
    row(Icon::Manpower, "Живая сила", a, b, &thousands, MANPOWER);
    let (a, b) = (people(c), people(me));
    row(Icon::Population, "Население", a, b, &millions, POPULATION);
    let (a, b) = (land(world, c), land(world, me));
    table_row(ui, Icon::Areas, "Области", (&a, INK), (&b, INK)).on_hover_text(LAND);
    let (a, b) = (step_name(they.mode), step_name(we.mode));
    table_row(ui, Icon::Produce, "Экономика", (a, INK), (b, INK)).on_hover_text(format!(
        "{}. {}",
        they.mode.name(),
        mode_effects(they.mode)
    ));
}

/// Бледные названия двух колонок, слева может стоять подпись.
fn columns_header(ui: &mut Ui, name: &str, first: &str, second: &str) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(LEFT_WIDTH, 16.0), Sense::hover());
    text(ui, rect.left_center(), Align2::LEFT_CENTER, name, TEXT, INK);
    for (x, what) in [(FIRST, first), (SECOND, second)] {
        let at = Pos2::new(rect.left() + x, rect.center().y);
        text(ui, at, Align2::RIGHT_CENTER, what, SMALL, WEAK);
    }
    response
}

/// Строка таблицы: значок, подпись и два числа.
fn table_row(
    ui: &mut Ui,
    icon: Icon,
    name: &str,
    first: (&str, Color32),
    second: (&str, Color32),
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(LEFT_WIDTH, ROW), Sense::hover());
    icon_text(ui, rect.left_center(), icon, name, WEAK);
    for (x, (what, color)) in [(FIRST, first), (SECOND, second)] {
        let at = Pos2::new(rect.left() + x, rect.center().y);
        text(ui, at, Align2::RIGHT_CENTER, what, TEXT, color);
    }
    response
}

fn back_button(ui: &mut Ui, world: &World, me: CountryId, width: f32) -> bool {
    let button = PixelButton::new("К своей стране").icon(Icon::Country);
    let tip = format!("Открыть свою страну: {}", world.countries[me].name);
    ui.add(button.min_size([width, ACTION]))
        .on_hover_text(tip)
        .clicked()
}

/// Кнопка войны или мира и рядом возврат к своей стране, под ними причина, если нажать нельзя.
fn war_and_peace(ui: &mut Ui, world: &World, c: CountryId, me: CountryId) -> Option<CountryAction> {
    if !world.countries[me].alive {
        return back_button(ui, world, me, LEFT_WIDTH).then_some(CountryAction::Open(me));
    }
    let war = world.wars.iter().find(|w| w.involves(me) && w.involves(c));
    let (button, action, tip, problem) = if let Some(war) = war {
        let days = world.day - war.since_day;
        let wait = TALKS_AFTER.saturating_sub(days);
        (
            PixelButton::new("Предложить белый мир").icon(Icon::Peace),
            CountryAction::OfferPeace,
            "Белый мир: война кончается, границы возвращаются к довоенным. Противник согласится, если вы заняли больше его провинций, чем он ваших. Если поровну, то когда его армия не сильнее вашей.",
            (wait > 0).then(|| format!("О мире можно говорить через {wait} дн.")),
        )
    } else {
        let neighbor = world.neighbor_countries(me).contains(&c);
        (
            PixelButton::new("Объявить войну").icon(Icon::War).danger(),
            CountryAction::DeclareWar,
            "Война начнётся сразу.",
            (!neighbor).then(|| "Нет общей границы: воюют только с соседями".to_string()),
        )
    };
    ui.add_space(6.0);
    let (response, back) = ui
        .horizontal(|ui| {
            let button = button.min_size([LEFT_WIDTH - 126.0, ACTION]);
            let response = ui
                .add_enabled(problem.is_none(), button)
                .on_hover_text(tip)
                .on_disabled_hover_text(tip);
            (response, back_button(ui, world, me, 120.0))
        })
        .inner;
    if let Some(problem) = &problem {
        ui.label(RichText::new(problem).size(SMALL).color(RED));
    }
    if back {
        return Some(CountryAction::Open(me));
    }
    // второй щелчок двойного попадает уже в сменившуюся кнопку: его не считаем
    (response.clicked() && !response.double_clicked()).then_some(action)
}

fn resource_icon(r: Resource) -> Icon {
    match r {
        Resource::Coal => Icon::Coal,
        Resource::Iron => Icon::Iron,
        Resource::Oil => Icon::Oil,
        Resource::Rare => Icon::Rare,
        Resource::Grain => Icon::Grain,
    }
}

/// Добыча: пять значков с числами в одну строку.
fn resources(ui: &mut Ui, world: &World, c: CountryId) {
    kit::section(ui, "Ресурсы");
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        for (i, r) in Resource::ALL.into_iter().enumerate() {
            let held = world.areas.iter().filter(|a| a.controller == c);
            let total: u32 = held.map(|a| a.resources[i] as u32).sum();
            let color = if total == 0 { WEAK } else { INK };
            let icon = resource_icon(r);
            cell(ui, LEFT_WIDTH / 5.0, icon, &total.to_string(), color).on_hover_text(format!(
                "Добыча, {}: {total}. Сумма по всем областям, которые держит страна.",
                r.name()
            ));
        }
    });
}

/// Короткие названия ступеней, полное пишем ниже.
const STEPS: [&str; 5] = ["Мирная", "Частичная", "Военная", "Полная", "Тотальная"];

fn step_name(m: EconomyMode) -> &'static str {
    let at = EconomyMode::ALL.iter().position(|&x| x == m);
    STEPS[at.unwrap_or(0)]
}

/// Сколько дней идёт переход между ступенями (как в мире игры).
fn transition_days(from: EconomyMode, to: EconomyMode) -> u32 {
    if to > from { 45 } else { 15 }
}

fn mode_effects(m: EconomyMode) -> String {
    format!(
        "Выпуск техники {:.0}%, скорость стройки {:.0}%, призыв {:.1}% населения в год, товарами для населения заняты {:.0}% гражданских заводов.",
        m.military_output() * 100.0,
        m.construction_speed() * 100.0,
        m.manpower_per_year() * 100.0,
        m.consumer_share() * 100.0
    )
}

/// Курс экономики: шкала из пяти ступеней и сравнение нынешней с выбранной или наведённой.
/// Возвращает курс, который выбрал игрок.
fn economy(ui: &mut Ui, world: &World, me: CountryId) -> Option<EconomyMode> {
    let country = &world.countries[me];
    let now = country.mode;
    let target = country.mode_target;
    kit::section(ui, "Курс экономики");
    let mut chosen = None;
    let mut hovered = None;
    ui.horizontal(|ui| {
        // рамки соседних ступеней ложатся друг на друга: получается одна шкала
        ui.spacing_mut().item_spacing.x = -PIXEL;
        for m in EconomyMode::ALL {
            // часть пройденного перехода, если он идёт к этой ступени
            let progress = target
                .filter(|&(t, _)| t == m)
                .map(|(t, left)| 1.0 - left as f32 / transition_days(now, t) as f32);
            let response = step(ui, m, now, progress);
            if response.hovered() {
                hovered = Some(m);
            }
            if response.clicked() {
                chosen = Some(m);
            }
        }
    });
    ui.add_space(2.0);
    let shown = hovered.or(target.map(|(t, _)| t)).unwrap_or(now);

    // строка состояния есть всегда: окно не меняет высоту, когда мышь ходит по ступеням
    let days = transition_days(now, shown);
    let (status, color) = match (hovered, target) {
        (Some(m), Some(_)) if m == now => ("Щёлкните, чтобы отменить переход".to_string(), GOLD),
        (Some(m), t) if m != now && t.is_none_or(|(t, _)| t != m) => {
            (format!("Щёлкните: переход займёт {days} дн."), GOLD)
        }
        (_, Some((t, left))) => (format!("Переход: {}, ещё {left} дн.", step_name(t)), GOLD),
        _ => ("Наведите на ступень, чтобы сравнить".to_string(), WEAK),
    };
    ui.label(RichText::new(status).size(SMALL).color(color))
        .on_hover_text("Переход на ступень выше идёт 45 дней, ниже 15. До его конца действует нынешний курс. Щелчок по нынешней ступени отменяет переход.");
    compare_modes(ui, now, shown, world.population(me) * 1000.0);
    chosen
}

/// Ступень шкалы. Пройденные закрашены бледно, нынешняя ярко; у той, к которой идёт переход,
/// заливка растёт слева направо.
fn step(ui: &mut Ui, m: EconomyMode, now: EconomyMode, progress: Option<f32>) -> egui::Response {
    let name = step_name(m);
    // ширина по длине слова, вместе ровно вся ширина окна
    let width = match m {
        EconomyMode::Peace | EconomyMode::Full => 53.0,
        EconomyMode::War => 58.0,
        EconomyMode::Partial | EconomyMode::Total => 72.0,
    };
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 26.0), Sense::click());
    let fill = if m == now {
        QUEUED
    } else if response.hovered() {
        HOVER
    } else if m < now {
        EMPTY
    } else {
        CARD
    };
    ui.painter().add(kit::pixel_rect(rect, fill, BORDER));
    if let Some(done) = progress {
        let mut bar = rect.shrink(PIXEL);
        bar.min.y = bar.max.y - 4.0;
        bar.set_width(bar.width() * done.clamp(0.0, 1.0));
        ui.painter().rect_filled(bar, 0.0, GOLD);
    }
    let color = if progress.is_some() { GOLD } else { INK };
    let middle = rect.center();
    text(ui, middle, Align2::CENTER_CENTER, name, SMALL, color);
    response // без подсказки: она закрыла бы сравнение под шкалой
}

/// Числа нынешней ступени и рядом показанной: зелёное лучше, красное хуже.
/// «Станет» пишем только у того, что изменится.
fn compare_modes(ui: &mut Ui, now: EconomyMode, shown: EconomyMode, population: f32) {
    let next = if now == shown { "" } else { "станет" };
    columns_header(ui, shown.name(), "сейчас", next);
    let mut row = |icon, name, value: fn(EconomyMode) -> f32, more_is_better, unit, tail, tip| {
        let show = |m| format!("{:.0}{tail}", value(m) * unit);
        let (a, b) = (show(now), show(shown));
        let better = (value(shown) > value(now)) == more_is_better;
        let color = if better { GREEN } else { RED };
        let next = if a == b { "" } else { b.as_str() };
        table_row(ui, icon, name, (&a, INK), (next, color)).on_hover_text(tip);
    };
    row(
        Icon::Military,
        "Выпуск техники",
        EconomyMode::military_output,
        true,
        100.0,
        "%",
        "Как быстро военные заводы делают технику.",
    );
    row(
        Icon::Build,
        "Скорость стройки",
        EconomyMode::construction_speed,
        true,
        100.0,
        "%",
        "Как быстро гражданские заводы ведут стройки.",
    );
    row(
        Icon::Manpower,
        "Призыв в год",
        EconomyMode::manpower_per_year,
        true,
        population,
        " тыс.",
        "Сколько людей за год добавится к живой силе. Доля населения: мирная 0.4%, частичная 0.8%, военная 1.5%, полная 2.5%, тотальная 4%.",
    );
    row(
        Icon::Civilian,
        "Товары населению",
        EconomyMode::consumer_share,
        false,
        100.0,
        "%",
        "Доля гражданских заводов, которые делают товары для населения и поэтому не строят.",
    );
}
