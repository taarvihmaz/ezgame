//! Вкладка «Страна»: главные числа, курс экономики, война и мир.

use bevy_egui::egui;
use egui::{Align, Align2, Button, Color32, FontId, Layout, RichText, Sense, Stroke, Ui, Vec2};
use sim::{CountryId, EconomyMode, Resource, World};

use crate::Game;
use crate::dock::{Dock, WIDTH};
use crate::kit::{self, CIVILIAN, EMPTY, GOLD, GREEN, MILITARY, RED, SMALL, country_chip};

/// Высота строки с числом.
const ROW: f32 = 17.0;
/// Правые края двух колонок в сравнениях: «у них» и «у вас», «сейчас» и «станет».
const FIRST: f32 = 225.0;
const SECOND: f32 = WIDTH;
/// Сколько дней идёт война, прежде чем противник станет говорить о мире (правило мира).
const TALKS_AFTER: u32 = 30;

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
    let country = &world.countries[c];
    ui.spacing_mut().interact_size.y = ROW; // строки с числами плотнее обычных
    let mut action = title(ui, world, c, me);
    if !country.alive {
        ui.label(RichText::new("Страна капитулировала.").color(RED));
    } else if c == me {
        action = action.or(wars(ui, world, c, me));
        own_facts(ui, world, c);
        resources(ui, world, c);
        action = action.or(economy(ui, world, c).map(CountryAction::SetMode));
    } else {
        action = action.or(wars(ui, world, c, me));
        comparison(ui, world, c, me);
        action = action.or(war_and_peace(ui, world, c, me));
        resources(ui, world, c);
        ui.add_space(4.0);
        kit::row(ui, "Экономика", country.mode.name()).on_hover_text(mode_effects(country.mode));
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

/// Название, правитель и столица. У чужой страны справа кнопка возврата к своей.
fn title(ui: &mut Ui, world: &World, c: CountryId, me: CountryId) -> Option<CountryAction> {
    let country = &world.countries[c];
    let capital = match &world.map.provinces[country.capital].city {
        Some(city) => city,
        None => &world.map.area_of(country.capital).name,
    };
    let mut action = None;
    ui.horizontal(|ui| {
        country_chip(ui, world, c);
        ui.label(
            RichText::new(&country.name)
                .strong()
                .size(17.0)
                .color(Color32::WHITE),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if c == me {
                if world.enemies(c).is_empty() {
                    peace(ui);
                }
            } else {
                let back = Button::new(RichText::new("◀ К своей стране").size(SMALL));
                let tip = format!(
                    "Открыть страницу своей страны: {}",
                    world.countries[me].name
                );
                if ui.add(back).on_hover_text(tip).clicked() {
                    action = Some(CountryAction::Open(me));
                }
            }
        });
    });
    let about = format!("Правитель: {}. Столица: {capital}.", country.leader);
    ui.label(RichText::new(about).weak().size(SMALL));
    ui.add_space(2.0);
    action
}

fn peace(ui: &mut Ui) {
    let text = RichText::new("Ни с кем не воюет");
    ui.label(text.color(GREEN).size(SMALL));
}

/// Плашка войны: с кем воюет страна. Щелчок по врагу открывает его страницу.
fn wars(ui: &mut Ui, world: &World, c: CountryId, me: CountryId) -> Option<CountryAction> {
    let enemies = world.enemies(c);
    if enemies.is_empty() {
        if c != me {
            peace(ui); // у своей страны это написано в строке названия
        }
        return None;
    }
    let mut action = None;
    egui::Frame::new()
        .fill(Color32::from_rgb(58, 28, 26))
        .stroke(Stroke::new(1.0, RED))
        .inner_margin(egui::Margin::symmetric(6, 3))
        .show(ui, |ui| {
            ui.set_width(WIDTH - 14.0);
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Война с:").color(RED).strong());
                for e in enemies {
                    let name = if e == me {
                        format!("{} (вы)", world.countries[e].name)
                    } else {
                        world.countries[e].name.clone()
                    };
                    let font = FontId::proportional(13.0);
                    let text = ui
                        .painter()
                        .layout_no_wrap(name.clone(), font, Color32::WHITE);
                    // квадрат и имя не разрываем между строками
                    if ui.available_size_before_wrap().x < text.size().x + 20.0 {
                        ui.end_row();
                    }
                    country_chip(ui, world, e);
                    let link = ui.link(RichText::new(name).color(Color32::WHITE));
                    if link.on_hover_text("Открыть страницу страны").clicked()
                    {
                        action = Some(CountryAction::Open(e));
                    }
                }
            });
        });
    action
}

/// Число с подписью: квадратик-цвет (если есть), подпись слева, значение у правого края.
fn fact(
    ui: &mut Ui,
    width: f32,
    square: Option<Color32>,
    name: &str,
    value: String,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, ROW), Sense::hover());
    label_with_square(ui, rect, square, name);
    ui.painter().text(
        rect.right_center(),
        Align2::RIGHT_CENTER,
        value,
        FontId::proportional(13.0),
        Color32::from_gray(230),
    );
    response
}

/// Бледная подпись, перед ней квадратик-цвет, если есть. Возвращает место подписи.
fn label_with_square(ui: &Ui, rect: egui::Rect, square: Option<Color32>, name: &str) -> egui::Rect {
    let mut at = rect.left_center();
    if let Some(color) = square {
        let square = egui::Rect::from_min_size(at - Vec2::new(0.0, 4.0), Vec2::splat(8.0));
        ui.painter().rect_filled(square, 0.0, color);
        at.x += 12.0;
    }
    let font = FontId::proportional(12.0);
    let color = ui.visuals().weak_text_color();
    ui.painter()
        .text(at, Align2::LEFT_CENTER, name, font, color)
}

/// Главные числа своей страны в две колонки: слева люди и заводы, справа армия и земля.
fn own_facts(ui: &mut Ui, world: &World, c: CountryId) {
    let country = &world.countries[c];
    let tips = facts_help();
    let left = [
        (None, "Население", format!("{:.1} млн", world.population(c))),
        (None, "Живая сила", format!("{:.0} тыс.", country.manpower)),
        (
            Some(CIVILIAN),
            "Гражданские заводы",
            format!("{:.0}", world.civilian_factories(c)),
        ),
        (
            Some(MILITARY),
            "Военные заводы",
            format!("{:.0}", world.military_factories(c)),
        ),
    ];
    let right = [
        ("Дивизии", format!("{:.0}", country.army())),
        ("из них танковых", format!("{:.0}", country.armor)),
        ("Области", world.area_count(c).to_string()),
        ("Провинции", world.province_count(c).to_string()),
    ];
    ui.spacing_mut().item_spacing.y = 1.0;
    for ((square, name, value), (name2, value2)) in left.into_iter().zip(right) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 16.0;
            fact(ui, 158.0, square, name, value).on_hover_text(tips(name));
            fact(ui, WIDTH - 174.0, None, name2, value2).on_hover_text(tips(name2));
        });
    }
}

/// Что значит каждое число. Подсказки одни и те же для своей и чужой страны.
fn facts_help() -> impl Fn(&str) -> &'static str {
    |name| match name {
        "Население" => "Чем больше людей, тем быстрее копится живая сила.",
        "Живая сила" => "Люди, готовые к службе. На одну новую дивизию нужно 10 тыс.",
        "Гражданские заводы" => {
            "Строят заводы, дороги и укрепления. Часть занята товарами для населения. Занятые чужие области дают половину."
        }
        "Военные заводы" => {
            "Выпускают технику для новых дивизий. Занятые чужие области дают половину."
        }
        "Дивизии" => "Все дивизии страны, вместе с танковыми.",
        "из них танковых" => "Танковые дивизии усиливают всю армию.",
        "Области" => "Область состоит из нескольких провинций.",
        _ => "Сколько провинций страна держит сейчас.",
    }
}

/// Чужая страна рядом с нашей: числа «у них» и «у вас».
fn comparison(ui: &mut Ui, world: &World, c: CountryId, me: CountryId) {
    let tips = facts_help();
    let (they, we) = (&world.countries[c], &world.countries[me]);
    let whole = |v: f32| format!("{v:.0}");
    let thousands = |v: f32| format!("{v:.0} тыс.");
    ui.spacing_mut().item_spacing.y = 1.0;
    compare_row(ui, None, "", ("у них", "у вас"), None)
        .on_hover_text("Красное: у них больше, чем у вас. Зелёное: меньше.");
    let mut row = |square, name, a: f32, b: f32, show: &dyn Fn(f32) -> String| {
        let (a_text, b_text) = (show(a), show(b));
        let color = if a_text == b_text {
            None
        } else {
            Some(if a > b { RED } else { GREEN })
        };
        compare_row(ui, square, name, (&a_text, &b_text), color).on_hover_text(tips(name));
    };
    row(None, "Дивизии", they.army(), we.army(), &whole);
    row(None, "из них танковых", they.armor, we.armor, &whole);
    row(
        Some(MILITARY),
        "Военные заводы",
        world.military_factories(c),
        world.military_factories(me),
        &whole,
    );
    row(
        Some(CIVILIAN),
        "Гражданские заводы",
        world.civilian_factories(c),
        world.civilian_factories(me),
        &whole,
    );
    row(None, "Живая сила", they.manpower, we.manpower, &thousands);
    row(
        None,
        "Население",
        world.population(c),
        world.population(me),
        &|v| format!("{v:.1} млн"),
    );
    let land = |c| format!("{} / {}", world.area_count(c), world.province_count(c));
    compare_row(ui, None, "Области / провинции", (&land(c), &land(me)), None)
        .on_hover_text("Область состоит из нескольких провинций.");
}

/// Строка сравнения: подпись и два числа. Цвет красит первое число.
fn compare_row(
    ui: &mut Ui,
    square: Option<Color32>,
    name: &str,
    (first, second): (&str, &str),
    color: Option<Color32>,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(WIDTH, ROW), Sense::hover());
    label_with_square(ui, rect, square, name);
    let weak = ui.visuals().weak_text_color();
    // пустая подпись это строка заголовков
    let (size, first_color) = if name.is_empty() {
        (SMALL, weak)
    } else {
        (13.0, color.unwrap_or(Color32::from_gray(230)))
    };
    for (x, text, color) in [(FIRST, first, first_color), (SECOND, second, weak)] {
        let at = egui::pos2(rect.left() + x, rect.center().y);
        let font = FontId::proportional(size);
        ui.painter()
            .text(at, Align2::RIGHT_CENTER, text, font, color);
    }
    response
}

/// Кнопка войны или мира, под ней причина, если нажать нельзя.
fn war_and_peace(ui: &mut Ui, world: &World, c: CountryId, me: CountryId) -> Option<CountryAction> {
    if !world.countries[me].alive {
        return None;
    }
    let war = world.wars.iter().find(|w| w.involves(me) && w.involves(c));
    let (text, color, action, tip, problem) = if let Some(war) = war {
        let days = world.day - war.since_day;
        let wait = TALKS_AFTER.saturating_sub(days);
        (
            "Предложить белый мир",
            Color32::from_gray(230),
            CountryAction::OfferPeace,
            "Белый мир: война кончается, границы возвращаются к довоенным. Противник согласится, если вы заняли больше его провинций, чем он ваших. Если поровну, то когда его армия не сильнее вашей.",
            (wait > 0)
                .then(|| format!("Война идёт {days} дн. Говорить о мире станут через {wait} дн.")),
        )
    } else {
        let neighbor = world.neighbor_countries(me).contains(&c);
        (
            "Объявить войну",
            Color32::from_rgb(255, 120, 100),
            CountryAction::DeclareWar,
            "Война начнётся сразу.",
            (!neighbor).then(|| "Общей границы нет: воевать можно только с соседями.".to_string()),
        )
    };
    ui.add_space(5.0);
    let button = Button::new(RichText::new(text).color(color)).min_size(Vec2::new(WIDTH, 24.0));
    let response = ui
        .with_layout(Layout::top_down(Align::Center), |ui| {
            ui.add_enabled(problem.is_none(), button)
        })
        .inner
        .on_hover_text(tip)
        .on_disabled_hover_text(problem.as_deref().unwrap_or_default());
    if let Some(problem) = &problem {
        ui.label(RichText::new(problem).weak().size(SMALL));
    }
    // второй щелчок двойного попадает уже в сменившуюся кнопку: его не считаем
    (response.clicked() && !response.double_clicked()).then_some(action)
}

/// Добыча ресурсов: три в первой строке, два длинных названия во второй.
fn resources(ui: &mut Ui, world: &World, c: CountryId) {
    ui.spacing_mut().item_spacing.y = 1.0;
    kit::section(ui, "Добыча ресурсов");
    for line in [
        &[Resource::Coal, Resource::Iron, Resource::Oil][..],
        &[Resource::Grain, Resource::Rare],
    ] {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            for (&r, width) in line.iter().zip([128.0, 108.0, 64.0]) {
                let i = Resource::ALL.iter().position(|&x| x == r).unwrap_or(0);
                let total: u32 = world
                    .areas
                    .iter()
                    .filter(|a| a.controller == c)
                    .map(|a| a.resources[i] as u32)
                    .sum();
                let (rect, response) =
                    ui.allocate_exact_size(Vec2::new(width, ROW), Sense::hover());
                let name = label_with_square(ui, rect, None, r.name());
                let at = name.right_center() + Vec2::new(6.0, 0.0);
                let font = FontId::proportional(13.0);
                let color = Color32::from_gray(230);
                ui.painter()
                    .text(at, Align2::LEFT_CENTER, total, font, color);
                response.on_hover_text("Сумма по всем областям, которые держит страна.");
            }
        });
    }
}

/// Короткие названия ступеней для кнопок, полное пишем ниже.
const STEPS: [&str; 5] = ["Мирная", "Частичная", "Военная", "Полная", "Тотальная"];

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

/// Курс экономики: пять ступеней в ряд и сравнение нынешней с выбранной или наведённой.
/// Возвращает курс, который выбрал игрок.
fn economy(ui: &mut Ui, world: &World, me: CountryId) -> Option<EconomyMode> {
    let country = &world.countries[me];
    let now = country.mode;
    let target = country.mode_target;
    kit::section(ui, "Курс экономики");
    ui.add_space(2.0);
    let mut chosen = None;
    let mut hovered = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        for (m, name) in EconomyMode::ALL.into_iter().zip(STEPS) {
            // часть пройденного перехода, если он идёт к этой ступени
            let progress = target
                .filter(|&(t, _)| t == m)
                .map(|(t, left)| 1.0 - left as f32 / transition_days(now, t) as f32);
            let response = step(ui, name, m == now, progress);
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
    let population = world.population(me) * 1000.0;
    compare_modes(ui, now, shown, population);

    // строка состояния есть всегда: окно не меняет высоту, когда мышь ходит по ступеням
    let days = transition_days(now, shown);
    let (text, color) = match (hovered, target) {
        (Some(m), Some(_)) if m == now => ("Нажмите, чтобы отменить переход".to_string(), GOLD),
        (Some(m), t) if m != now && t.is_none_or(|(t, _)| t != m) => {
            (format!("Нажмите: переход займёт {days} дн."), GOLD)
        }
        (_, Some((t, left))) => (format!("Переход: {}, ещё {left} дн.", t.name()), GOLD),
        _ => (
            "Наведите на ступень, чтобы сравнить".to_string(),
            ui.visuals().weak_text_color(),
        ),
    };
    ui.label(RichText::new(text).size(SMALL).color(color))
        .on_hover_text("Переход на ступень выше идёт 45 дней, ниже 15. До его конца действует нынешний курс. Щелчок по нынешней ступени отменяет переход.");
    chosen
}

/// Одна ступень курса. Нынешняя закрашена, к выбранной идёт переход: она в золотой рамке,
/// полоска снизу показывает, сколько пройдено.
fn step(ui: &mut Ui, name: &str, current: bool, progress: Option<f32>) -> egui::Response {
    let size = Vec2::new((WIDTH - 8.0) / 5.0, 22.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let fill = if current {
        ui.visuals().selection.bg_fill
    } else if response.hovered() {
        Color32::from_rgb(72, 74, 88)
    } else {
        EMPTY
    };
    ui.painter().rect_filled(rect, 0.0, fill);
    if let Some(done) = progress {
        let size = Vec2::new(rect.width() * done, 4.0);
        let bar = egui::Rect::from_min_size(rect.left_bottom() - Vec2::new(0.0, 4.0), size);
        ui.painter().rect_filled(bar, 0.0, GOLD);
        let stroke = Stroke::new(1.5, GOLD);
        ui.painter()
            .rect_stroke(rect, 0.0, stroke, egui::StrokeKind::Inside);
    }
    let color = if current {
        Color32::WHITE
    } else if progress.is_some() {
        GOLD
    } else {
        Color32::from_gray(205)
    };
    let font = FontId::proportional(11.0);
    ui.painter()
        .text(rect.center(), Align2::CENTER_CENTER, name, font, color);
    response
}

/// Числа нынешней ступени и рядом показанной: зелёное лучше, красное хуже.
fn compare_modes(ui: &mut Ui, now: EconomyMode, shown: EconomyMode, population: f32) {
    let same = now == shown;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(WIDTH, ROW), Sense::hover());
    ui.painter().text(
        rect.left_center(),
        Align2::LEFT_CENTER,
        shown.name(),
        FontId::proportional(13.0),
        Color32::from_gray(230),
    );
    let weak = ui.visuals().weak_text_color();
    let headers = [
        (FIRST, "сейчас"),
        (SECOND, if same { "" } else { "станет" }),
    ];
    for (x, text) in headers {
        let at = egui::pos2(rect.left() + x, rect.center().y);
        let font = FontId::proportional(SMALL);
        ui.painter()
            .text(at, Align2::RIGHT_CENTER, text, font, weak);
    }
    let mut row = |name: &str,
                   value: fn(EconomyMode) -> f32,
                   more_is_better: bool,
                   unit: f32,
                   tail: &str,
                   tip: &str| {
        let (a, b) = (value(now), value(shown));
        let show = |v: f32| format!("{:.0}{tail}", v * unit);
        let (rect, response) = ui.allocate_exact_size(Vec2::new(WIDTH, ROW), Sense::hover());
        label_with_square(ui, rect, None, name);
        let good = if (b > a) == more_is_better {
            GREEN
        } else {
            RED
        };
        let next = if same { String::new() } else { show(b) };
        for (x, text, color) in [
            (FIRST, show(a), Color32::from_gray(230)),
            (SECOND, next, good),
        ] {
            let at = egui::pos2(rect.left() + x, rect.center().y);
            let font = FontId::proportional(13.0);
            ui.painter()
                .text(at, Align2::RIGHT_CENTER, text, font, color);
        }
        response.on_hover_text(tip);
    };
    row(
        "Выпуск техники",
        EconomyMode::military_output,
        true,
        100.0,
        "%",
        "Как быстро военные заводы делают технику.",
    );
    row(
        "Скорость стройки",
        EconomyMode::construction_speed,
        true,
        100.0,
        "%",
        "Как быстро гражданские заводы ведут стройки.",
    );
    row(
        "Призыв в год",
        EconomyMode::manpower_per_year,
        true,
        population,
        " тыс.",
        "Сколько людей за год добавится к живой силе. Доля населения: мирная 0.4%, частичная 0.8%, военная 1.5%, полная 2.5%, тотальная 4%.",
    );
    row(
        "Заводы для населения",
        EconomyMode::consumer_share,
        false,
        100.0,
        "%",
        "Доля гражданских заводов, которые делают товары для населения и поэтому не строят.",
    );
}
