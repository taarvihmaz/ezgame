//! Общие детали всех окон: цвета, размеры, строки, полоски, кнопки.
//! Новое окно собираем отсюда, чтобы всё выглядело одинаково.

use bevy_egui::egui;
use egui::{
    Align, Button, Color32, CornerRadius, Layout, Margin, Rect, RichText, Sense, Stroke, Ui, Vec2,
};
use sim::{CountryId, ProvinceId, World};

pub const GOLD: Color32 = Color32::from_rgb(230, 196, 110);
pub const RED: Color32 = Color32::from_rgb(240, 110, 80);
pub const GREEN: Color32 = Color32::from_rgb(130, 200, 120);
pub const LINE: Color32 = Color32::from_rgb(70, 68, 62);
/// Рамка окон.
pub const BORDER: Color32 = Color32::from_rgb(90, 84, 70);
/// Фон окон.
pub const PANEL: Color32 = Color32::from_rgb(26, 28, 36);
/// Незаполненная часть полосок и квадратиков.
pub const EMPTY: Color32 = Color32::from_rgb(46, 48, 58);
pub const CIVILIAN: Color32 = Color32::from_rgb(110, 165, 215);
pub const MILITARY: Color32 = Color32::from_rgb(205, 105, 75);
pub const QUEUED: Color32 = Color32::from_rgb(150, 130, 80);
pub const FORT: Color32 = Color32::from_rgb(200, 190, 165);

/// Отступ окон от края экрана.
pub const EDGE: f32 = 8.0;
/// Где начинаются окна: сразу под верхней строкой.
pub const TOP: f32 = 42.0;
/// Мелкий текст: пояснения и подписи.
pub const SMALL: f32 = 11.5;

/// Подсказка к приказам атаковать, когда наступать некому.
pub const NO_OFFENSIVE: &str =
    "Приказы не работают: доля сил в наступлении 0%. Поднимите её в окне «Война».";

/// Тёмный пиксельный стиль без скруглений, плотнее обычного egui.
pub fn style(ctx: &egui::Context) {
    ctx.all_styles_mut(|s| {
        s.visuals = egui::Visuals::dark();
        let r = CornerRadius::ZERO;
        s.visuals.window_corner_radius = r;
        s.visuals.menu_corner_radius = r;
        for w in [
            &mut s.visuals.widgets.noninteractive,
            &mut s.visuals.widgets.inactive,
            &mut s.visuals.widgets.hovered,
            &mut s.visuals.widgets.active,
            &mut s.visuals.widgets.open,
        ] {
            w.corner_radius = r;
        }
        s.visuals.window_fill = PANEL;
        s.visuals.panel_fill = PANEL;
        s.visuals.window_stroke = Stroke::new(1.0, BORDER);
        s.visuals.window_shadow = egui::Shadow::NONE;
        s.visuals.popup_shadow = egui::Shadow::NONE;
        s.visuals.selection.bg_fill = Color32::from_rgb(140, 100, 40);
        // обычный текст светлее стандартного: мелкие подписи должны читаться
        s.visuals.widgets.noninteractive.fg_stroke.color = Color32::from_gray(205);
        s.visuals.weak_text_color = Some(Color32::from_gray(150));
        s.spacing.item_spacing = Vec2::new(6.0, 3.0);
        s.spacing.button_padding = Vec2::new(6.0, 1.0);
        s.spacing.interact_size.y = 18.0;
        s.spacing.window_margin = Margin::same(8);
        for (kind, font) in s.text_styles.iter_mut() {
            if matches!(kind, egui::TextStyle::Body | egui::TextStyle::Button) {
                font.size = 13.0;
            }
        }
        s.interaction.selectable_labels = false; // иначе мышь выделяет надписи, как текст
        // полоса прокрутки видна всегда: иначе непонятно, что список длиннее окна
        s.spacing.scroll.floating_allocated_width = 8.0;
        s.spacing.scroll.dormant_background_opacity = 0.4;
        s.spacing.scroll.dormant_handle_opacity = 0.6;
    });
}

pub fn color32(c: [u8; 3]) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

pub fn country_chip(ui: &mut Ui, world: &World, c: CountryId) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(12.0, 12.0), Sense::hover());
    ui.painter()
        .rect_filled(rect, 0.0, color32(world.countries[c].color));
    ui.painter().rect_stroke(
        rect,
        0.0,
        Stroke::new(1.0, Color32::BLACK),
        egui::StrokeKind::Inside,
    );
}

/// Рамка окна: используют все окна и плашки.
pub fn frame() -> egui::Frame {
    egui::Frame::new()
        .fill(PANEL)
        .stroke(Stroke::new(1.0, BORDER))
        .inner_margin(Margin::same(8))
}

/// Окно без высокого заголовка egui: шапку рисуем сами через `header`.
pub fn window(id: &str) -> egui::Window<'static> {
    egui::Window::new(id.to_owned())
        .id(egui::Id::new(id))
        .title_bar(false)
        .resizable(false)
        .collapsible(false)
        .frame(frame())
}

/// Низкая шапка окна: слева содержимое, справа крестик. Возвращает true, если окно закрыли.
pub fn header(ui: &mut Ui, content: impl FnOnce(&mut Ui)) -> bool {
    let mut closed = false;
    ui.horizontal(|ui| {
        content(ui);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let cross = Button::new(RichText::new("✖").size(SMALL)).frame(false);
            closed = ui.add(cross).on_hover_text("Закрыть (Esc)").clicked();
        });
    });
    closed
}

/// Тонкая полоса прогресса на всю доступную ширину. Подпись пишем рядом, а не внутри.
pub fn thin_bar(ui: &mut Ui, frac: f32, color: Color32) -> egui::Response {
    let size = Vec2::new(ui.available_width(), 5.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter().rect_filled(rect, 0.0, EMPTY);
    let mut done = rect;
    done.set_width(rect.width() * frac.clamp(0.0, 1.0));
    ui.painter().rect_filled(done, 0.0, color);
    response
}

/// Короткое имя провинции: город или область с номером («Баден 2»).
pub fn short_name(world: &World, p: ProvinceId) -> String {
    if let Some(city) = &world.map.provinces[p].city {
        return city.clone();
    }
    let area = world.map.area_of(p);
    let number = area.provinces.iter().position(|&q| q == p).unwrap_or(0) + 1;
    format!("{} {number}", area.name)
}

pub fn heading(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).color(GOLD).strong().size(14.0));
}

/// Подзаголовок с тонкой линией до края колонки.
pub fn section(ui: &mut Ui, text: &str) {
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
pub fn row(ui: &mut Ui, name: &str, value: impl Into<RichText>) -> egui::Response {
    ui.horizontal(|ui| {
        ui.label(RichText::new(name).weak());
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(value.into());
        });
    })
    .response
}

/// Строка с уровнем: подпись, квадратики и число. Первая часть это построенное.
pub fn level_row(ui: &mut Ui, name: &str, parts: &[(u32, Color32)], max: u32) -> egui::Response {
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
pub fn note(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).weak().size(12.0));
}

/// Ряд квадратиков: закрашенные по частям, остальные пустые.
pub fn pips(ui: &mut Ui, parts: &[(u32, Color32)], total: u32) -> egui::Response {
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
pub fn change(factor: f32, more: &str, less: &str) -> String {
    let percent = ((factor - 1.0) * 100.0).round();
    if percent == 0.0 {
        "как обычно".into()
    } else if percent > 0.0 {
        format!("{more} на {percent:.0}%")
    } else {
        format!("{less} на {:.0}%", -percent)
    }
}

/// Полоса прогресса с подписью внутри, для боёв и других важных отсчётов.
pub fn bar(ui: &mut Ui, frac: f32, text: String) {
    ui.add(
        egui::ProgressBar::new(frac.clamp(0.0, 1.0))
            .text(text)
            .desired_width(ui.available_width())
            .desired_height(15.0)
            .corner_radius(0.0),
    );
}

/// Слово в нужном числе: 1 завод, 2 завода, 5 заводов.
pub fn plural(n: u32, one: &'static str, few: &'static str, many: &'static str) -> &'static str {
    match (n % 10, n % 100) {
        (_, 11..=14) => many,
        (1, _) => one,
        (2..=4, _) => few,
        _ => many,
    }
}

/// Маленькая кнопка-значок одинаковой ширины.
pub fn icon(text: &str) -> Button<'_> {
    Button::new(RichText::new(text).size(SMALL)).min_size(Vec2::new(20.0, 18.0))
}

/// Сколько секунд ждём подтверждения, потом вопрос пропадает.
const CONFIRM_SECONDS: f64 = 5.0;

fn confirm_id() -> egui::Id {
    egui::Id::new("confirm_remove")
}

/// Ждёт ли эта строка подтверждения (нажали крестик, но ещё не ответили).
pub fn confirming(ui: &Ui, id: egui::Id) -> bool {
    let now = ui.input(|i| i.time);
    ui.data(|d| d.get_temp::<(egui::Id, f64)>(confirm_id()))
        .is_some_and(|(asked, until)| asked == id && now < until)
}

/// Крестик с вопросом: удаляет только второе нажатие, и не на том же месте.
/// Ставить в строку с раскладкой справа налево.
pub fn remove_button(ui: &mut Ui, id: egui::Id, question: &str, hover: &str) -> bool {
    if !confirming(ui, id) {
        if ui.add(icon("✖")).on_hover_text(hover).clicked() {
            let until = ui.input(|i| i.time) + CONFIRM_SECONDS;
            ui.data_mut(|d| d.insert_temp(confirm_id(), (id, until)));
        }
        return false;
    }
    let no = ui.button("Нет").clicked();
    let yes = ui
        .button(RichText::new("Да").color(RED))
        .on_hover_text(hover)
        .clicked();
    ui.label(RichText::new(question).color(RED));
    if yes || no {
        ui.data_mut(|d| d.remove::<(egui::Id, f64)>(confirm_id()));
    }
    yes
}
