//! Окно слева с вкладками «Страна», «Стройка», «Производство».
//! Открыта одна вкладка за раз, поэтому окна не закрывают карту и друг друга.

use bevy_egui::egui;
use egui::{Align2, Color32, FontId, Rect, RichText, Sense, Stroke, Vec2};
use sim::CountryId;

use crate::Game;
use crate::kit::{self, BORDER, EDGE, EMPTY, GOLD, SMALL, TOP};

/// Ширина содержимого окна.
pub const WIDTH: f32 = 300.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Dock {
    Country(CountryId),
    Construction,
    Production,
}

pub fn draw(ctx: &egui::Context, game: &mut Game) {
    let (Some(tab), Some(me)) = (game.dock, game.world.player) else {
        return;
    };
    // снизу слева новости: окно до них не доходит, длинное содержимое прокручивается
    let room = (ctx.content_rect().height() - TOP - 130.0).max(200.0);
    let mut closed = false;
    kit::window("dock")
        .anchor(Align2::LEFT_TOP, [EDGE, TOP])
        .default_height(f32::INFINITY) // сколько нужно, предел задаёт прокрутка ниже
        .show(ctx, |ui| {
            ui.set_width(WIDTH);
            // вкладки стоят прямо на линии, без просвета
            let gap = std::mem::take(&mut ui.spacing_mut().item_spacing.y);
            closed = kit::header(ui, |ui| tabs(ui, game, tab, me));
            let size = Vec2::new(ui.available_width(), 1.0);
            let (line, _) = ui.allocate_exact_size(size, Sense::hover());
            ui.painter().rect_filled(line, 0.0, BORDER);
            ui.add_space(6.0);
            ui.spacing_mut().item_spacing.y = gap;
            egui::ScrollArea::vertical()
                .id_salt(match tab {
                    Dock::Country(_) => "country",
                    Dock::Construction => "construction",
                    Dock::Production => "production",
                })
                .max_height(room)
                // без этого egui оставил бы высоту прошлой вкладки и включил прокрутку зря
                .min_scrolled_height(room)
                .show(ui, |ui| {
                    ui.set_width(WIDTH);
                    match tab {
                        Dock::Country(c) => crate::country::content(ui, game, c),
                        Dock::Construction => crate::construction::content(ui, game),
                        Dock::Production => crate::production::content(ui, game),
                    }
                });
        });
    if closed {
        game.dock = None;
    }
}

fn tabs(ui: &mut egui::Ui, game: &mut Game, tab: Dock, me: CountryId) {
    ui.spacing_mut().item_spacing.x = 2.0;
    let world = &game.world;
    let jobs = world.countries[me].queue.len();
    let building = if jobs > 0 {
        format!("Стройка {jobs}")
    } else {
        "Стройка".to_string()
    };
    let home = match tab {
        Dock::Country(c) if c != me => {
            format!("Вернуться к своей стране: {}", world.countries[me].name)
        }
        _ => format!("Ваша страна: {}", world.countries[me].name),
    };
    let queue = format!("Очередь строек: {jobs}");
    let lines = "Что выпускают военные заводы".to_string();
    for (target, name, about, key) in [
        (Dock::Country(me), "Страна".to_string(), home, "Z"),
        (Dock::Construction, building, queue, "X"),
        (Dock::Production, "Производство".to_string(), lines, "C"),
    ] {
        if tab_button(ui, &name, tab == target)
            .on_hover_text(RichText::new(format!("{about}. Клавиша {key}")).size(SMALL))
            .clicked()
        {
            game.dock = Some(target);
        }
    }
}

/// Вкладка: у открытой светлый фон, золотая черта сверху и золотая надпись.
fn tab_button(ui: &mut egui::Ui, text: &str, active: bool) -> egui::Response {
    let font = FontId::proportional(13.0);
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), font, Color32::PLACEHOLDER);
    let size = galley.size() + Vec2::new(18.0, 8.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let (fill, color) = if active {
        (EMPTY, GOLD)
    } else if response.hovered() {
        (EMPTY.gamma_multiply(0.7), Color32::WHITE)
    } else {
        (Color32::from_rgb(33, 35, 44), Color32::from_gray(165))
    };
    let painter = ui.painter();
    painter.rect_filled(rect, 0.0, fill);
    if active {
        painter.rect_stroke(
            rect,
            0.0,
            Stroke::new(1.0, BORDER),
            egui::StrokeKind::Inside,
        );
        let top = Rect::from_min_size(rect.min, Vec2::new(rect.width(), 2.0));
        painter.rect_filled(top, 0.0, GOLD);
    }
    painter.galley(rect.min + Vec2::new(9.0, 4.0), galley, color);
    response
}
