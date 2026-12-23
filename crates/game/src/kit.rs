//! Общие детали всех окон: цвета, размеры, строки, полоски, кнопки.
//! Новое окно собираем отсюда, чтобы всё выглядело одинаково.

use bevy_egui::egui;
use egui::emath::GuiRounding;
use egui::{
    Align, Button, Color32, CornerRadius, Layout, Margin, Rect, RichText, Sense, Stroke, Ui, Vec2,
};
use sim::{CountryId, ProvinceId, World};

use crate::icons::{ICON, Icon};

/// Фон окон: тёплая бумага.
pub const PANEL: Color32 = Color32::from_rgb(240, 229, 200);
/// Кнопки и карточки поверх окна: чуть светлее бумаги.
pub const CARD: Color32 = Color32::from_rgb(251, 244, 224);
/// Кнопка под мышью.
pub const HOVER: Color32 = Color32::from_rgb(255, 226, 158);
/// Незаполненная часть полосок и квадратиков.
pub const EMPTY: Color32 = Color32::from_rgb(214, 199, 164);
/// Текст и рамки окон.
pub const INK: Color32 = Color32::from_rgb(58, 42, 34);
/// Второстепенный текст.
pub const WEAK: Color32 = Color32::from_rgb(126, 104, 82);
/// Тонкие линии внутри окна.
pub const LINE: Color32 = Color32::from_rgb(205, 188, 150);
/// Рамка окон.
pub const BORDER: Color32 = INK;
/// Главный цвет: заголовки, включённые кнопки, важное для игрока.
pub const GOLD: Color32 = Color32::from_rgb(176, 88, 28);
pub const RED: Color32 = Color32::from_rgb(186, 48, 38);
pub const GREEN: Color32 = Color32::from_rgb(62, 126, 58);
pub const CIVILIAN: Color32 = Color32::from_rgb(46, 112, 172);
pub const MILITARY: Color32 = Color32::from_rgb(192, 84, 44);
pub const QUEUED: Color32 = Color32::from_rgb(226, 172, 66);
pub const FORT: Color32 = Color32::from_rgb(122, 108, 88);

/// Отступ окон от края экрана.
pub const EDGE: f32 = 8.0;
/// Где начинаются окна: сразу под верхней панелью (её высота 58).
pub const TOP: f32 = 66.0;
/// Ширина содержимого окна слева и окна целиком, вместе с рамкой.
pub const LEFT_WIDTH: f32 = 300.0;
pub const LEFT_TOTAL: f32 = LEFT_WIDTH + 2.0 * PADDING;
/// Поля внутри окна.
pub const PADDING: f32 = 10.0;
/// Размер «пикселя» интерфейса: толщина рамок и выемка на углах.
pub const PIXEL: f32 = 2.0;
/// Крупный текст: название окна, главное число.
pub const BIG: f32 = 21.0;
/// Обычный текст.
pub const TEXT: f32 = 16.0;
/// Мелкий текст: пояснения и подписи.
pub const SMALL: f32 = 14.0;

/// Подсказка к приказам атаковать, когда наступать некому.
pub const NO_OFFENSIVE: &str =
    "Приказы не работают: доля сил в наступлении 0%. Поднимите её в окне «Война».";

/// Светлый пиксельный стиль: бумага, тёмные рамки, пиксельный шрифт.
pub fn style(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let data = include_bytes!("../assets/fonts/Handjet-Medium.ttf");
    let font = egui::FontData::from_static(data);
    fonts.font_data.insert("pixel".into(), font.into());
    for family in fonts.families.values_mut() {
        family.insert(0, "pixel".into()); // обычные шрифты остаются в запасе для редких знаков
    }
    ctx.set_fonts(fonts);
    ctx.all_styles_mut(|s| {
        s.visuals = egui::Visuals::light();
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
            w.fg_stroke = Stroke::new(1.0, INK);
            w.bg_stroke = Stroke::new(1.0, INK);
            w.bg_fill = CARD;
            w.weak_bg_fill = CARD;
            w.expansion = 0.0;
        }
        s.visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, LINE);
        s.visuals.widgets.hovered.weak_bg_fill = HOVER;
        s.visuals.widgets.hovered.bg_fill = HOVER;
        s.visuals.widgets.active.weak_bg_fill = QUEUED;
        s.visuals.extreme_bg_color = EMPTY;
        s.visuals.hyperlink_color = CIVILIAN;
        s.visuals.window_fill = PANEL;
        s.visuals.panel_fill = PANEL;
        s.visuals.window_stroke = Stroke::new(PIXEL, BORDER);
        s.visuals.window_shadow = egui::Shadow::NONE;
        s.visuals.popup_shadow = egui::Shadow::NONE;
        s.visuals.selection.bg_fill = QUEUED;
        s.visuals.selection.stroke = Stroke::new(1.0, INK);
        s.visuals.weak_text_color = Some(WEAK);
        s.spacing.item_spacing = Vec2::new(6.0, 3.0);
        s.spacing.button_padding = Vec2::new(6.0, 1.0);
        s.spacing.interact_size.y = 20.0;
        s.spacing.window_margin = Margin::same(8);
        for (kind, font) in s.text_styles.iter_mut() {
            if matches!(kind, egui::TextStyle::Body | egui::TextStyle::Button) {
                font.size = TEXT;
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
        .stroke(Stroke::new(PIXEL, BORDER))
        .inner_margin(Margin::same(8))
}

/// Прямоугольник с пиксельными выемками на углах: рамка и заливка.
pub fn pixel_rect(rect: Rect, fill: Color32, border: Color32) -> egui::Shape {
    let rect = rect.round_ui();
    let block = |r: Rect, c: Color32| egui::Shape::rect_filled(r, 0.0, c);
    egui::Shape::Vec(vec![
        block(rect.shrink2(Vec2::new(PIXEL, 0.0)), border),
        block(rect.shrink2(Vec2::new(0.0, PIXEL)), border),
        block(rect.shrink(PIXEL), fill),
    ])
}

/// Содержимое на пиксельной плашке. Годится и для окон, и для карточек внутри них.
pub fn pixel_box<R>(
    ui: &mut Ui,
    fill: Color32,
    border: Color32,
    margin: impl Into<Margin>,
    content: impl FnOnce(&mut Ui) -> R,
) -> egui::InnerResponse<R> {
    let place = ui.painter().add(egui::Shape::Noop);
    let out = egui::Frame::new()
        .inner_margin(margin.into())
        .show(ui, content);
    ui.painter()
        .set(place, pixel_rect(out.response.rect, fill, border));
    out
}

/// Окно игры: стоит у края экрана, растёт по содержимому. Возвращает место на экране.
pub fn panel(
    ctx: &egui::Context,
    id: &str,
    align: egui::Align2,
    offset: Vec2,
    content: impl FnOnce(&mut Ui),
) -> Rect {
    egui::Area::new(egui::Id::new(id))
        .anchor(align, offset)
        .show(ctx, |ui| {
            pixel_box(ui, PANEL, BORDER, PADDING as i8, content);
        })
        .response
        .rect
}

/// Пиксельная кнопка: текст, значок или то и другое, справа может стоять пояснение.
/// Обычное использование: `ui.add(PixelButton::new("Построить").icon(Icon::Build))`,
/// отключённая: `ui.add_enabled(false, ...)`.
#[derive(Clone, Default)]
pub struct PixelButton {
    text: String,
    icon: Option<Icon>,
    right: String,
    on: bool,
    danger: bool,
    min: Vec2,
}

impl PixelButton {
    pub fn new(text: impl Into<String>) -> PixelButton {
        PixelButton {
            text: text.into(),
            min: Vec2::new(0.0, 24.0),
            ..Default::default()
        }
    }

    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Бледный текст у правого края: срок или цена.
    pub fn right(mut self, text: impl Into<String>) -> Self {
        self.right = text.into();
        self
    }

    /// Включена: открытая вкладка, выбранный режим.
    pub fn on(mut self, on: bool) -> Self {
        self.on = on;
        self
    }

    /// Красная надпись: война, отмена.
    pub fn danger(mut self) -> Self {
        self.danger = true;
        self
    }

    pub fn min_size(mut self, size: impl Into<Vec2>) -> Self {
        self.min = size.into();
        self
    }
}

impl egui::Widget for PixelButton {
    fn ui(self, ui: &mut Ui) -> egui::Response {
        let font = |size| egui::FontId::proportional(size);
        let layout = |ui: &Ui, text: &str, size| {
            ui.painter()
                .layout_no_wrap(text.to_owned(), font(size), Color32::PLACEHOLDER)
        };
        let text = layout(ui, &self.text, TEXT);
        let right = layout(ui, &self.right, SMALL);
        let icon = if self.icon.is_some() { ICON } else { 0.0 };
        let gap = if self.icon.is_some() && !self.text.is_empty() {
            5.0
        } else {
            0.0
        };
        let tail = if self.right.is_empty() {
            0.0
        } else {
            right.size().x + 10.0
        };
        let inner = icon + gap + text.size().x;
        let size = Vec2::new(inner + tail + 14.0, text.size().y.max(icon) + 6.0).max(self.min);
        let (rect, response) = ui.allocate_exact_size(size, Sense::click());
        let enabled = ui.is_enabled();
        let (fill, ink) = if !enabled {
            (PANEL, WEAK)
        } else if response.is_pointer_button_down_on() {
            (QUEUED, INK)
        } else if self.on {
            (GOLD, CARD)
        } else if response.hovered() {
            (HOVER, INK)
        } else {
            (CARD, INK)
        };
        let ink = if self.danger && enabled && !self.on {
            RED
        } else {
            ink
        };
        let border = if enabled { BORDER } else { LINE };
        ui.painter().add(pixel_rect(rect, fill, border));
        // надпись посередине, а с пояснением справа прижата к левому краю
        let mut x = if tail > 0.0 {
            rect.left() + 7.0
        } else {
            (rect.center().x - inner / 2.0).round()
        };
        let middle = |h: f32| (rect.center().y - h / 2.0).round();
        if let Some(which) = self.icon {
            let at = egui::Pos2::new(x, middle(ICON));
            crate::icons::paint(ui.painter(), at, which, enabled);
            x += icon + gap;
        }
        let at = egui::Pos2::new(x, middle(text.size().y));
        ui.painter().galley(at, text, ink);
        let at = egui::Pos2::new(rect.right() - 7.0 - right.size().x, middle(right.size().y));
        ui.painter()
            .galley(at, right, if self.on { CARD } else { WEAK });
        response
    }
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
            let cross = PixelButton::new("")
                .icon(Icon::Close)
                .min_size([22.0, 22.0]);
            closed = ui.add(cross).on_hover_text("Закрыть (Esc)").clicked();
        });
    });
    closed
}

/// Тонкая полоса прогресса на всю доступную ширину. Подпись пишем рядом, а не внутри.
pub fn thin_bar(ui: &mut Ui, frac: f32, color: Color32) -> egui::Response {
    let size = Vec2::new(ui.available_width(), 6.0);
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

/// Мелкое пояснение, переносится на новую строку.
pub fn note(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).weak().size(SMALL));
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
        ui.painter()
            .rect_stroke(pip, 0.0, Stroke::new(1.0, INK), egui::StrokeKind::Inside);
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

/// Кнопка-крестик с вопросом: удаляет только второе нажатие, и не на том же месте.
/// Ставить в строку с раскладкой справа налево.
pub fn cross_button(ui: &mut Ui, id: egui::Id, question: &str, hover: &str) -> bool {
    if !confirming(ui, id) {
        let cross = ui.add(PixelButton::new("").icon(Icon::Close));
        if cross.on_hover_text(hover).clicked() {
            let until = ui.input(|i| i.time) + CONFIRM_SECONDS;
            ui.data_mut(|d| d.insert_temp(confirm_id(), (id, until)));
        }
        return false;
    }
    let no = ui.add(PixelButton::new("Нет")).clicked();
    let yes = ui
        .add(PixelButton::new("Да").danger())
        .on_hover_text(hover)
        .clicked();
    ui.label(RichText::new(question).color(RED));
    if yes || no {
        ui.data_mut(|d| d.remove::<(egui::Id, f64)>(confirm_id()));
    }
    yes
}

/// Заводы квадратиками во всю ширину: занятые цветом, свободные жёлтые.
/// Когда заводов много, квадратики мельче и идут в несколько рядов.
pub fn factory_strip(ui: &mut Ui, busy: u32, free: u32, color: Color32) -> egui::Response {
    let width = ui.available_width();
    let total = busy + free;
    let step = ((width + 2.0) / total.max(1) as f32)
        .floor()
        .clamp(6.0, 12.0);
    let per_row = ((width + 2.0) / step).floor().max(1.0) as u32;
    let rows = total.div_ceil(per_row).max(1);
    let size = Vec2::new(width, rows as f32 * step - 2.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    for i in 0..total {
        let cell = Vec2::new((i % per_row) as f32, (i / per_row) as f32) * step;
        let pip = Rect::from_min_size(rect.min + cell, Vec2::splat(step - 2.0));
        let fill = if i < busy { color } else { QUEUED };
        ui.painter().rect_filled(pip, 0.0, fill);
    }
    response
}
