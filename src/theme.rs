//! Look of the app: colors, fonts and the small pieces every screen shares.

use eframe::egui::{
    self, pos2, vec2, Align, Align2, Color32, FontFamily, FontId, Layout, Rect, Response, RichText,
    Rounding, Sense, Stroke, Ui,
};

pub const BG: Color32 = Color32::from_rgb(0x14, 0x16, 0x1A);
pub const PANEL: Color32 = Color32::from_rgb(0x1D, 0x20, 0x26);
pub const ROW: Color32 = Color32::from_rgb(0x27, 0x2B, 0x33);
pub const ROW_HOVER: Color32 = Color32::from_rgb(0x31, 0x36, 0x40);
pub const ROW_ACTIVE: Color32 = Color32::from_rgb(0x33, 0x30, 0x28);
pub const FIELD: Color32 = Color32::from_rgb(0x0E, 0x10, 0x13);
pub const LINE: Color32 = Color32::from_rgb(0x2C, 0x31, 0x39);
pub const BORDER: Color32 = Color32::from_rgb(0x4A, 0x50, 0x5A);
pub const ACCENT: Color32 = Color32::from_rgb(0xC4, 0xAB, 0x7A);
/// ".space" in the brand, the official khaki.
pub const TLD: Color32 = Color32::from_rgb(0xC9, 0xB0, 0x83);
pub const GREEN: Color32 = Color32::from_rgb(0x3F, 0xD1, 0x7A);
pub const RED: Color32 = Color32::from_rgb(0xE8, 0x5F, 0x5F);
pub const TEXT: Color32 = Color32::from_rgb(0xE6, 0xE6, 0xE6);
pub const MUTED: Color32 = Color32::from_rgb(0x9A, 0x9F, 0xA8);
pub const PMC: Color32 = Color32::from_rgb(0x35, 0x5E, 0x9C);
pub const SCAV: Color32 = Color32::from_rgb(0x9C, 0x54, 0x54);

const BOLD: &str = "bold";

/// Call once, before the first frame.
pub fn install(ctx: &egui::Context) {
    ctx.set_fonts(fonts());
    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = vec2(8.0, 8.0);
    style.spacing.button_padding = vec2(10.0, 4.0);
    style.spacing.interact_size.y = 28.0;
    style.spacing.icon_width = 17.0;
    let v = &mut style.visuals;
    *v = egui::Visuals::dark();
    v.override_text_color = Some(TEXT);
    v.panel_fill = BG;
    v.window_fill = BG;
    v.window_stroke = Stroke::new(1.0_f32, BORDER);
    v.window_rounding = Rounding::same(10.0);
    v.extreme_bg_color = FIELD;
    v.selection.bg_fill = ACCENT.gamma_multiply(0.45);
    v.selection.stroke = Stroke::new(1.0_f32, ACCENT);
    v.slider_trailing_fill = true;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, LINE);
    for (w, fill, line) in [
        (&mut v.widgets.inactive, ROW, LINE),
        (&mut v.widgets.hovered, ROW_HOVER, BORDER),
        (&mut v.widgets.active, ROW_HOVER, ACCENT),
        (&mut v.widgets.open, ROW, BORDER),
    ] {
        w.bg_fill = fill;
        w.weak_bg_fill = fill;
        w.bg_stroke = Stroke::new(1.0_f32, line);
        w.rounding = Rounding::same(6.0);
        w.expansion = 0.0;
    }
    ctx.set_style(style);
}

/// Segoe UI comes with Windows. Without it, egui's own font is used.
fn fonts() -> egui::FontDefinitions {
    let mut fonts = egui::FontDefinitions::default();
    let windows = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
    let mut load = |name: &str, file: &str| {
        let path = std::path::Path::new(&windows).join("Fonts").join(file);
        let Ok(bytes) = std::fs::read(path) else { return false };
        fonts.font_data.insert(name.into(), egui::FontData::from_owned(bytes));
        true
    };
    let regular = load("segoe", "segoeui.ttf");
    let bold = load("segoe-bold", "seguisb.ttf");
    let text = fonts.families.entry(FontFamily::Proportional).or_default();
    if regular {
        text.insert(0, "segoe".into());
    }
    let mut strong = text.clone();
    if bold {
        strong.insert(0, "segoe-bold".into());
    }
    fonts.families.insert(FontFamily::Name(BOLD.into()), strong);
    fonts
}

pub fn bold_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(BOLD.into()))
}

pub fn text(value: impl Into<String>, size: f32, color: Color32) -> RichText {
    RichText::new(value).size(size).color(color)
}

pub fn bold(value: impl Into<String>, size: f32, color: Color32) -> RichText {
    RichText::new(value).font(bold_font(size)).color(color)
}

pub fn primary(label: &str) -> egui::Button<'_> {
    egui::Button::new(bold(label, 13.0, BG)).fill(ACCENT)
}

pub fn secondary(label: &str) -> egui::Button<'_> {
    egui::Button::new(text(label, 13.0, TEXT))
}

/// Horizontal row whose items are centered in a fixed height, whatever comes first.
pub fn row<R>(ui: &mut Ui, height: f32, content: impl FnOnce(&mut Ui) -> R) -> R {
    let size = vec2(ui.available_width(), height);
    ui.allocate_ui_with_layout(size, Layout::left_to_right(Align::Center), |ui| {
        ui.set_min_height(height);
        content(ui)
    })
    .inner
}

/// Fills the rest of a row from the right.
pub fn right<R>(ui: &mut Ui, content: impl FnOnce(&mut Ui) -> R) -> R {
    ui.with_layout(Layout::right_to_left(Align::Center), content).inner
}

pub fn card<R>(ui: &mut Ui, content: impl FnOnce(&mut Ui) -> R) -> R {
    egui::Frame::none()
        .fill(PANEL)
        .rounding(8.0)
        .inner_margin(egui::Margin::same(12.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            content(ui)
        })
        .inner
}

/// Rounded status badge: a colored dot and its label.
pub fn status_pill(ui: &mut Ui, label: &str, color: Color32) -> Response {
    let galley = ui.painter().layout_no_wrap(label.into(), bold_font(12.5), color);
    let size = vec2(galley.size().x + 32.0, 26.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    let painter = ui.painter();
    painter.rect(rect, 13.0, color.gamma_multiply(0.10), Stroke::new(1.0_f32, color.gamma_multiply(0.35)));
    painter.circle_filled(pos2(rect.left() + 13.0, rect.center().y), 3.5, color);
    let top = rect.center().y - galley.size().y / 2.0;
    painter.galley(pos2(rect.left() + 22.0, top), galley, color);
    response
}

/// Small tag with a colored background.
pub fn chip(ui: &mut Ui, label: &str, fill: Color32, color: Color32) {
    if label.is_empty() {
        return;
    }
    let galley = ui.painter().layout_no_wrap(label.into(), bold_font(11.0), color);
    let (rect, _) = ui.allocate_exact_size(vec2(galley.size().x + 14.0, 19.0), Sense::hover());
    ui.painter().rect_filled(rect, 5.0, fill);
    ui.painter().galley(rect.center() - galley.size() / 2.0, galley, color);
}

/// Buttons joined in one bar; the chosen one is filled.
pub fn segmented<T: PartialEq + Copy>(ui: &mut Ui, value: &mut T, options: &[(T, &str)], width: f32) {
    let size = vec2(width * options.len() as f32, 24.0);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter().rect(rect, 6.0, FIELD, Stroke::new(1.0_f32, LINE));
    for (i, (option, label)) in options.iter().enumerate() {
        let cell = Rect::from_min_size(rect.min + vec2(width * i as f32, 0.0), vec2(width, 24.0));
        let response = ui
            .interact(cell, ui.id().with(("segment", *label)), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        if response.clicked() {
            *value = *option;
        }
        let on = *value == *option;
        response.widget_info(|| {
            egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, on, *label)
        });
        if on {
            ui.painter().rect_filled(cell.shrink(2.0), 5.0, ACCENT);
        }
        let color = if on { BG } else if response.hovered() { TEXT } else { MUTED };
        ui.painter().text(cell.center(), Align2::CENTER_CENTER, *label, bold_font(11.5), color);
    }
}

/// Dialog over a darkened window. Returns true when it should close: the X, Esc
/// or a click outside.
pub fn modal(ctx: &egui::Context, title: &str, width: f32, content: impl FnOnce(&mut Ui)) -> bool {
    let screen = ctx.screen_rect();
    let mut close = ctx.input(|i| i.key_pressed(egui::Key::Escape));
    egui::Area::new(egui::Id::new("modal-shade"))
        .order(egui::Order::Middle)
        .fixed_pos(screen.min)
        .show(ctx, |ui| {
            ui.painter().rect_filled(screen, 0.0, Color32::from_black_alpha(170));
            close |= ui.allocate_rect(screen, Sense::click()).clicked();
        });
    egui::Window::new(title)
        .title_bar(false)
        .resizable(false)
        .order(egui::Order::Foreground)
        .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
        .frame(egui::Frame::window(&ctx.style()).inner_margin(egui::Margin::same(16.0)))
        .show(ctx, |ui| {
            ui.set_width(width);
            row(ui, 26.0, |ui| {
                ui.label(bold(title, 17.0, ACCENT));
                right(ui, |ui| close |= close_button(ui));
            });
            ui.add_space(4.0);
            content(ui);
        });
    close
}

fn close_button(ui: &mut Ui) -> bool {
    let (rect, response) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::click());
    if response.hovered() {
        ui.painter().rect_filled(rect, 6.0, ROW_HOVER);
    }
    let stroke = Stroke::new(1.5_f32, if response.hovered() { TEXT } else { MUTED });
    let x = rect.shrink(8.0);
    ui.painter().line_segment([x.left_top(), x.right_bottom()], stroke);
    ui.painter().line_segment([x.right_top(), x.left_bottom()], stroke);
    response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}
