//! Верхняя панель: флаг, главные числа, кнопки вкладок, дата и скорость.

use bevy_egui::egui;
use egui::{
    Align, Align2, Color32, FontId, Layout, Pos2, Rect, RichText, Sense, Ui, UiBuilder, Vec2,
};
use sim::{CountryId, MEN_PER_DIVISION, World};

use crate::Game;
use crate::dock::Dock;
use crate::icons::{self, Icon};
use crate::kit::{
    BIG, BORDER, EDGE, EMPTY, GOLD, HOVER, INK, PANEL, PIXEL, PixelButton, RED, TEXT, WEAK,
};

const HEIGHT: f32 = 58.0;
const FLAG: Vec2 = Vec2::new(72.0, 46.0);
/// Место под дату, паузу и скорость: не меняется, поэтому ничего не прыгает.
const TIME: f32 = 206.0;
/// Высота ряда чисел, ниже стоят кнопки.
const NUMBERS: f32 = 24.0;
const PAUSE: Vec2 = Vec2::new(86.0, 25.0);
/// Одно деление шкалы скорости.
const NOTCH: Vec2 = Vec2::new(22.0, 25.0);

pub fn draw(ctx: &egui::Context, game: &mut Game) {
    let Some(me) = game.world.player else { return };
    let size = Vec2::new(ctx.content_rect().width(), HEIGHT);
    egui::Area::new("top".into())
        .anchor(Align2::LEFT_TOP, [0.0, 0.0])
        .show(ctx, |ui| {
            // щелчки по самой панели не проходят на карту
            let (bar, _) = ui.allocate_exact_size(size, Sense::click());
            ui.painter().rect_filled(bar, 0.0, PANEL);
            let line = Rect::from_min_max(Pos2::new(bar.left(), bar.bottom() - PIXEL), bar.max);
            ui.painter().rect_filled(line, 0.0, BORDER);

            let place = |x: f32, y: f32, w: f32, h: f32| {
                Rect::from_min_size(bar.min + Vec2::new(x, y), Vec2::new(w, h))
            };
            part(ui, place(EDGE, 5.0, FLAG.x, FLAG.y), |ui| {
                let country = &game.world.countries[me];
                let hint = format!(
                    "{}\nПравитель: {}\nОткрыть свою страну (Z)",
                    country.name, country.leader
                );
                let flag = icons::flag(ui, &game.world, me, FLAG).on_hover_text(hint);
                if flag
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .clicked()
                {
                    game.toggle_dock(Dock::Country(me));
                }
            });
            let left = EDGE + FLAG.x + 12.0;
            let room = bar.width() - left - TIME - 2.0 * EDGE;
            part(ui, place(left, 3.0, room, NUMBERS), |ui| {
                numbers(ui, &game.world, me);
            });
            part(ui, place(left, 28.0, room, 26.0), |ui| {
                dock_buttons(ui, game, me);
            });
            let time = bar.width() - TIME - EDGE;
            part(ui, place(time, 3.0, TIME, NUMBERS), |ui| date(ui, game));
            part(ui, place(time, 28.0, TIME, 26.0), |ui| speed(ui, game));
        });
}

/// Часть панели в строгом месте, содержимое идёт слева направо.
fn part(ui: &mut Ui, rect: Rect, content: impl FnOnce(&mut Ui)) {
    let builder = UiBuilder::new()
        .max_rect(rect)
        .layout(Layout::left_to_right(Align::Center));
    ui.scope_builder(builder, content);
}

fn date(ui: &mut Ui, game: &Game) {
    let date = game.world.date;
    let color = if game.paused { WEAK } else { INK };
    let text = RichText::new(date.text()).size(BIG).color(color);
    ui.label(text).on_hover_text(format!(
        "Время года: {}.\nЗимой и в весеннюю распутицу наступать труднее.",
        date.season().name()
    ));
}

/// Пауза и шкала из пяти делений.
fn speed(ui: &mut Ui, game: &mut Game) {
    // на паузе кнопка яркая, а шкала бледная: сразу видно, что время стоит
    let (text, icon, hint) = if game.paused {
        ("Пуск", Icon::Play, "Время стоит. Запустить (пробел)")
    } else {
        ("Пауза", Icon::Pause, "Время идёт. Остановить (пробел)")
    };
    let button = PixelButton::new(text)
        .icon(icon)
        .on(game.paused)
        .min_size(PAUSE);
    if ui.add(button).on_hover_text(hint).clicked() {
        game.paused = !game.paused;
    }
    ui.spacing_mut().item_spacing.x = 0.0;
    for s in 1..=5 {
        let (rect, response) = ui.allocate_exact_size(NOTCH, Sense::click());
        let fill = if response.hovered() {
            HOVER
        } else if s > game.speed {
            EMPTY
        } else if game.paused {
            WEAK
        } else {
            GOLD
        };
        // ступеньки: чем быстрее, тем выше
        let height = 5.0 + 4.0 * s as f32;
        let step = Rect::from_min_max(Pos2::new(rect.left(), rect.bottom() - height), rect.max);
        let step = step.shrink2(Vec2::new(1.0, 0.0));
        ui.painter().rect_filled(step, 0.0, INK);
        ui.painter().rect_filled(step.shrink(PIXEL), 0.0, fill);
        let days = format!("{:.1}", crate::SECONDS_PER_DAY[s - 1]).replace('.', ",");
        let hint = format!("Скорость {s} из 5: день за {days} с.\nКлавиши 1-5");
        if response.on_hover_text(hint).clicked() {
            game.speed = s;
        }
    }
}

/// Название страны и её главные числа.
fn numbers(ui: &mut Ui, world: &World, me: CountryId) {
    let country = &world.countries[me];
    ui.spacing_mut().item_spacing.x = 14.0;
    ui.label(RichText::new(&country.name).size(BIG));

    let civilian = world.civilian_factories(me);
    let builders = world.construction_factories(me);
    number(
        ui,
        Icon::Civilian,
        &format!("{civilian:.0}"),
        "888",
        INK,
        &format!(
            "Гражданские заводы: {civilian:.0}\n\
             Строят: {builders}\n\
             Делают товары для населения: {:.0}\n\
             Чем больше строящих, тем быстрее стройка.",
            (civilian - builders as f32).max(0.0)
        ),
    );
    let military = world.military_factories(me);
    let free = world.free_military_factories(me);
    number(
        ui,
        Icon::Military,
        &format!("{military:.0}"),
        "888",
        INK,
        &format!(
            "Военные заводы: {military:.0}\nСвободно: {free}\n\
             Выпускают новые дивизии.",
        ),
    );
    let army = country.army();
    number(
        ui,
        Icon::Division,
        &format!("{army:.0}"),
        "888",
        INK,
        &format!(
            "Дивизии: {army:.0}\nПехотные: {:.0}, танковые: {:.0}\n\
             Сами расходятся по границам и фронту.",
            country.infantry, country.armor
        ),
    );
    let few = country.manpower < MEN_PER_DIVISION;
    let monthly = world.population(me) * 1000.0 * country.mode.manpower_per_year() / 12.0;
    let mut hint = format!(
        "Живая сила: {:.0} тыс. человек в запасе\n\
         Приходит в месяц: {monthly:.0} тыс.\n\
         На новую дивизию нужно {MEN_PER_DIVISION:.0} тыс.\n\
         Военный курс экономики даёт больше.",
        country.manpower
    );
    if few {
        hint += "\nСейчас людей не хватает даже на одну дивизию.";
    }
    number(
        ui,
        Icon::Manpower,
        &format!("{:.0} тыс.", country.manpower),
        "8888 тыс.",
        if few { RED } else { INK },
        &hint,
    );
    let population = format!("{:.1} млн", world.population(me)).replace('.', ",");
    number(
        ui,
        Icon::Population,
        &population,
        "888,8 млн",
        INK,
        &format!(
            "Население: {population}\n\
             Считаются только свои области, не занятые врагом.\n\
             Отсюда приходит живая сила.",
        ),
    );
}

/// Значок и число. `room`: текст, под который оставлено место, чтобы соседи не двигались.
fn number(ui: &mut Ui, icon: Icon, value: &str, room: &str, color: Color32, hint: &str) {
    let layout = |text: &str| {
        let font = FontId::proportional(TEXT);
        ui.painter().layout_no_wrap(text.to_owned(), font, color)
    };
    let (text, room) = (layout(value), layout(room));
    let width = icons::ICON + 5.0 + text.size().x.max(room.size().x);
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 20.0), Sense::hover());
    let middle = |h: f32| (rect.center().y - h / 2.0).round();
    let at = Pos2::new(rect.left().round(), middle(icons::ICON));
    icons::paint(ui.painter(), at, icon, true);
    let at = Pos2::new(at.x + icons::ICON + 5.0, middle(text.size().y));
    ui.painter().galley(at, text, color);
    response.on_hover_text(hint);
}

/// Вкладки окна слева.
fn dock_buttons(ui: &mut Ui, game: &mut Game, me: CountryId) {
    let country = &game.world.countries[me];
    let queue = format!(
        "Что строится и в каком порядке.\nВ очереди: {}",
        country.queue.len()
    );
    let lines = format!(
        "Какие дивизии выпускают военные заводы.\nЛиний: {}",
        country.lines.len()
    );
    let about = "Главные числа, курс экономики, война и мир.".to_string();
    for (tab, name, icon, key, hint) in [
        (Dock::Country(me), "Страна", Icon::Country, "Z", about),
        (Dock::Construction, "Стройка", Icon::Build, "X", queue),
        (Dock::Production, "Производство", Icon::Produce, "C", lines),
    ] {
        let button = PixelButton::new(name)
            .icon(icon)
            .on(game.dock == Some(tab))
            .min_size([92.0, 25.0]);
        let hint = format!("{hint}\nКлавиша {key}: открыть или закрыть");
        if ui.add(button).on_hover_text(hint).clicked() {
            game.toggle_dock(tab);
        }
    }
}
