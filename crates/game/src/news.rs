//! Новости справа внизу, над режимами карты.

use bevy_egui::egui;
use egui::{
    Align, Align2, Color32, CursorIcon, Label, Layout, RichText, ScrollArea, Sense, Ui, Vec2,
};
use sim::NewsItem;

use crate::Game;
use crate::icons::Icon;
use crate::kit::{self, EDGE, GOLD, INK, PixelButton, SMALL, TOP};
use crate::map_modes::{self, WIDTH};

/// Имя окна для egui: по нему окно «Война» узнаёт, докуда ему можно расти.
pub const WINDOW: &str = "news";
/// Сколько новостей видно в свёрнутом и в развёрнутом виде.
const SHORT: usize = 2;
const LONG: usize = 10;
/// Высота строки и ширина даты.
const LINE: f32 = 18.0;
const DATE: f32 = 31.0;

/// Последние новости. Щелчок открывает список подлиннее.
pub fn draw(ctx: &egui::Context, game: &mut Game) {
    let memory = egui::Id::new("news open");
    let open = ctx.data(|d| d.get_temp(memory).unwrap_or(false));
    let screen = ctx.content_rect();
    let below = ctx
        .memory(|m| m.area_rect(map_modes::WINDOW))
        .map_or(screen.bottom() - 60.0, |r| r.top());
    let offset = Vec2::new(-EDGE, below - EDGE - screen.bottom());
    let mut toggle = false;
    kit::panel(ctx, WINDOW, Align2::RIGHT_BOTTOM, offset, |ui| {
        ui.set_width(WIDTH);
        toggle = if open {
            // на низком экране оставляем место окну «Война»
            let height = ((screen.height() - TOP) * 0.33).min(280.0);
            list(ui, game, height)
        } else {
            latest(ui, game)
        };
    });
    if toggle {
        ctx.data_mut(|d| d.insert_temp(memory, !open));
    }
}

/// Новость касается игрока: в ней его страна или область, за которую он воюет.
fn important(game: &Game, text: &str) -> bool {
    // про области мир пишет только тогда, когда их теряет или берёт игрок
    let mine = |me: usize| text.contains(&game.world.countries[me].name);
    game.world.player.is_some_and(mine) || text.contains(": область ")
}

fn news_color(game: &Game, text: &str) -> Color32 {
    if important(game, text) { GOLD } else { INK }
}

fn date(ui: &mut Ui, news: &NewsItem) {
    let date = format!("{:02}.{:02}", news.date.day, news.date.month);
    let size = Vec2::new(DATE, LINE);
    ui.allocate_ui_with_layout(size, Layout::left_to_right(Align::Center), |ui| {
        ui.set_min_size(size);
        ui.label(RichText::new(date).weak().size(SMALL))
            .on_hover_text(news.date.text());
    });
}

/// Две последние новости, каждая одной строкой. Возвращает true, если щёлкнули.
fn latest(ui: &mut Ui, game: &Game) -> bool {
    let news = &game.world.news;
    for i in 0..SHORT {
        // место под строку есть всегда, поэтому окно не прыгает
        let size = Vec2::new(WIDTH, LINE);
        ui.allocate_ui_with_layout(size, Layout::right_to_left(Align::Center), |ui| {
            ui.set_min_size(size);
            if i == 0 {
                crate::icons::show(ui, Icon::Up);
            } else {
                ui.add_space(crate::icons::ICON + ui.spacing().item_spacing.x);
            }
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                let Some(n) = news.iter().rev().nth(i) else {
                    if i == 0 {
                        ui.label(RichText::new("Новостей пока нет").weak().size(SMALL));
                    }
                    return;
                };
                date(ui, n);
                let text = RichText::new(&n.text).size(SMALL);
                ui.add(Label::new(text.color(news_color(game, &n.text))).truncate());
            });
        });
    }
    ui.interact(ui.min_rect(), ui.id().with("open"), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text("Последние новости. Щёлкните, чтобы показать больше")
        .clicked()
}

/// Развёрнутый список, свежие сверху. Возвращает true, если его свернули.
fn list(ui: &mut Ui, game: &Game, height: f32) -> bool {
    let mut close = false;
    ui.horizontal(|ui| {
        ui.label(RichText::new("Новости").color(GOLD))
            .on_hover_text("Цветом выделено то, что касается вашей страны");
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let button = PixelButton::new("").icon(Icon::Down);
            close = ui
                .add(button.min_size([22.0, 22.0]))
                .on_hover_text("Свернуть новости")
                .clicked();
        });
    });
    ScrollArea::vertical()
        .max_height(height)
        .min_scrolled_height(height)
        .show(ui, |ui| {
            ui.set_width(WIDTH - 10.0); // справа полоса прокрутки
            if game.world.news.is_empty() {
                ui.label(RichText::new("Новостей пока нет").weak().size(SMALL));
            }
            for n in game.world.news.iter().rev().take(LONG) {
                ui.horizontal_top(|ui| {
                    date(ui, n);
                    let text = RichText::new(&n.text).size(SMALL);
                    ui.add(Label::new(text.color(news_color(game, &n.text))).wrap());
                });
            }
        });
    close
}
