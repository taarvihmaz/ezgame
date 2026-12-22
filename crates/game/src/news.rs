//! Новости и легенда карты в левом нижнем углу.

use bevy_egui::egui;
use egui::{Align, Align2, Color32, Layout, Pos2, RichText, Sense, Vec2};
use sim::{MAX_INFRASTRUCTURE, Terrain};

use crate::kit::{self, EDGE, GOLD, SMALL, color32};
use crate::map_paint::{industry_color, infrastructure_color, resource_color, terrain_color};
use crate::{Game, MapMode};

/// Ширина свёрнутых новостей: как у окна с вкладками над ними.
const WIDTH: f32 = crate::dock::WIDTH;
/// Сколько новостей видно в свёрнутом и в развёрнутом виде.
const SHORT: usize = 2;
const LONG: usize = 10;
/// Ширина развёрнутого списка: меньше, если рядом открыта панель области.
const LIST: f32 = 400.0;
/// Рамка и отступы окна с обеих сторон.
const FRAME: f32 = 18.0;

/// Последние новости в левом нижнем углу, рядом легенда карты.
/// Щелчок по новостям открывает и закрывает список подлиннее.
pub fn draw(ctx: &egui::Context, game: &mut Game) {
    let memory = egui::Id::new("news open");
    let open = ctx.data(|d| d.get_temp(memory).unwrap_or(false));
    let strip = egui::Area::new("news".into())
        .anchor(Align2::LEFT_BOTTOM, [EDGE, -EDGE])
        .show(ctx, |ui| kit::frame().show(ui, |ui| latest(ui, game, open)));
    let strip = strip.response;
    let strip_click = ctx.input(|i| i.pointer.primary_clicked()) && strip.contains_pointer();
    if strip_click {
        ctx.data_mut(|d| d.insert_temp(memory, !open));
    }

    // легенда и список встают правее новостей и окна с вкладками, если оно открыто
    let mut right = strip.rect.right();
    if game.dock.is_some()
        && let Some(dock) = ctx.memory(|m| m.area_rect("dock"))
    {
        right = right.max(dock.right());
    }
    right += EDGE;
    let mut bottom = ctx.content_rect().bottom() - EDGE;
    if !matches!(game.map_mode, MapMode::Political | MapMode::Areas) {
        let legend = egui::Area::new("legend".into())
            .anchor(Align2::LEFT_BOTTOM, [right, -EDGE])
            .show(ctx, |ui| {
                kit::frame()
                    .inner_margin(egui::Margin::symmetric(8, 5))
                    .show(ui, |ui| ui.horizontal(|ui| legend(ui, game)))
            });
        bottom = legend.response.rect.top() - EDGE;
    }
    if !open {
        return;
    }
    // слева открыто окно с вкладками: список встаёт правее, иначе прямо над новостями
    let corner = if game.dock.is_some() {
        Pos2::new(right, bottom)
    } else {
        Pos2::new(EDGE, strip.rect.top() - EDGE)
    };
    list(ctx, game, corner);
}

/// Новость касается игрока: в ней его страна или область, за которую он воюет.
fn important(game: &Game, text: &str) -> bool {
    // про области мир пишет только тогда, когда их теряет или берёт игрок
    let mine = |me: usize| text.contains(&game.world.countries[me].name);
    game.world.player.is_some_and(mine) || text.contains(": область ")
}

fn news_color(ui: &egui::Ui, game: &Game, text: &str) -> Color32 {
    if important(game, text) {
        GOLD
    } else {
        ui.visuals().text_color()
    }
}

/// Две последние новости, каждая одной строкой.
fn latest(ui: &mut egui::Ui, game: &Game, open: bool) {
    ui.set_width(WIDTH);
    let news = &game.world.news;
    let line = 16.0;
    for i in 0..news.len().clamp(1, SHORT) {
        let size = Vec2::new(WIDTH, line);
        ui.allocate_ui_with_layout(size, Layout::right_to_left(Align::Center), |ui| {
            ui.set_min_size(size);
            if i == 0 {
                ui.label(if open { "⏷" } else { "⏶" });
            }
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                let Some(n) = news.iter().rev().nth(i) else {
                    return;
                };
                let date = format!("{:02}.{:02}", n.date.day, n.date.month);
                ui.label(RichText::new(date).weak().size(SMALL));
                let text = RichText::new(&n.text)
                    .size(12.5)
                    .color(news_color(ui, game, &n.text));
                ui.add(egui::Label::new(text).truncate());
            });
        });
    }
    let what = if open {
        "Щёлкните, чтобы закрыть список новостей"
    } else {
        "Щёлкните, чтобы открыть список последних новостей"
    };
    ui.interact(ui.min_rect(), ui.id().with("tip"), Sense::hover())
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(what);
}

/// Развёрнутый список: свежие сверху, `corner` это левый нижний угол.
fn list(ctx: &egui::Context, game: &Game, corner: Pos2) {
    let mut width = LIST;
    if game.selected.is_some()
        && let Some(panel) = ctx.memory(|m| m.area_rect("province"))
    {
        width = width.min(panel.left() - EDGE - corner.x - FRAME).max(220.0);
    }
    egui::Area::new("news list".into())
        .pivot(Align2::LEFT_BOTTOM)
        .fixed_pos(corner)
        .constrain(false)
        .show(ctx, |ui| {
            kit::frame().show(ui, |ui| {
                ui.set_width(width);
                ui.label(RichText::new("Последние новости").strong().color(GOLD))
                    .on_hover_text("Золотым выделено то, что касается вашей страны.");
                egui::ScrollArea::vertical()
                    .max_height(330.0)
                    .show(ui, |ui| {
                        for n in game.world.news.iter().rev().take(LONG) {
                            let color = news_color(ui, game, &n.text);
                            ui.horizontal_top(|ui| {
                                let date = RichText::new(n.date.text()).weak().size(SMALL);
                                ui.allocate_ui(Vec2::new(98.0, 16.0), |ui| {
                                    ui.set_min_width(98.0);
                                    ui.label(date);
                                });
                                let text = RichText::new(&n.text).size(12.5).color(color);
                                ui.add(egui::Label::new(text).wrap());
                            });
                        }
                    });
            });
        });
}

/// Квадрат цвета в легенде карты.
fn swatch(ui: &mut egui::Ui, color: [u8; 3]) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(12.0), egui::Sense::hover());
    ui.painter().rect_filled(rect, 0.0, color32(color));
}

/// Полоса цветов от `from` до `to` с подписями по краям.
fn color_scale(ui: &mut egui::Ui, from: &str, colors: impl Iterator<Item = [u8; 3]>, to: &str) {
    ui.label(from);
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        for color in colors {
            swatch(ui, color);
        }
    });
    ui.label(to);
}

/// Что значат цвета карты в нынешнем режиме.
fn legend(ui: &mut egui::Ui, game: &Game) {
    let title = |ui: &mut egui::Ui, text: String| {
        ui.label(RichText::new(text).strong().color(GOLD));
    };
    match game.map_mode {
        MapMode::Political | MapMode::Areas => {}
        MapMode::Terrain => {
            title(ui, "Рельеф".into());
            for t in Terrain::ALL {
                swatch(ui, terrain_color(t));
                ui.label(t.name());
            }
        }
        MapMode::Industry => {
            title(ui, "Заводы в области".into());
            color_scale(ui, "0", (0..=12).map(industry_color), "12 и больше");
        }
        MapMode::Resources => {
            title(ui, format!("Добыча: {}", game.resource.name()));
            let colors = (0..=10).map(|n| resource_color(game.resource, n));
            color_scale(ui, "нет", colors, "10");
        }
        MapMode::Infrastructure => {
            title(ui, "Дороги и порты области".into());
            let colors = (0..=MAX_INFRASTRUCTURE).map(infrastructure_color);
            color_scale(ui, "0", colors, &MAX_INFRASTRUCTURE.to_string());
        }
    }
}
