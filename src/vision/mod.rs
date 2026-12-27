//! Raid Vision: monitor color presets with hot-keys that work inside the game.
//! This file is the screen; `engine` does the work.

mod engine;
mod gamma;
mod keys;
mod profiles;

use crate::{row, status_pill, ACCENT, BG, GREEN, MUTED, PANEL, RED, TEXT};
use eframe::egui::{self, vec2, Align, Align2, Color32, FontId, Layout, RichText, Sense, Stroke};
use engine::{Shared, State};
use gamma::{Outcome, Settings};
use profiles::NORMAL;
use std::sync::OnceLock;

const ROW: Color32 = Color32::from_rgb(0x24, 0x28, 0x2F);
const ROW_ACTIVE: Color32 = Color32::from_rgb(0x33, 0x30, 0x28);
const CHANNEL_COLORS: [Color32; 3] = [
    Color32::from_rgb(0xE8, 0x5C, 0x5C),
    Color32::from_rgb(0x4F, 0xC9, 0x73),
    Color32::from_rgb(0x5B, 0x9B, 0xF0),
];

const LIST_WIDTH: f32 = 238.0;
const CARD_HEIGHT: f32 = 474.0;

/// Kept globally so the colors can be restored from any exit path.
static ENGINE: OnceLock<Shared> = OnceLock::new();

/// Puts the monitor colors back to normal. Call right before the process exits.
pub fn shutdown() {
    if let Some(engine) = ENGINE.get() {
        if let Ok(mut state) = engine.lock() {
            state.shutdown();
        }
    }
}

struct Rename {
    preset: String,
    text: String,
    focused: bool,
}

pub struct Panel {
    state: Shared,
    /// Color channel being edited (`None` = all three together).
    channel: Option<usize>,
    rename: Option<Rename>,
    confirm_delete: bool,
}

impl Panel {
    pub fn new(ctx: &egui::Context) -> Self {
        let state = ENGINE.get_or_init(|| engine::start(ctx.clone())).clone();
        Self {
            state,
            channel: None,
            rename: None,
            confirm_delete: false,
        }
    }

    pub fn ui(&mut self, ui: &mut egui::Ui) {
        let shared = self.state.clone();
        let mut import = false;
        {
            let mut state = shared.lock().unwrap();
            if state.capture.is_some() {
                // The key being chosen must not also type or press buttons here.
                ui.input_mut(|i| {
                    i.events.retain(|e| {
                        !matches!(e, egui::Event::Key { .. } | egui::Event::Text(_))
                    })
                });
            }

            self.display_row(ui, &mut state);
            ui.add_space(4.0);
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 12.0;
                card(ui, LIST_WIDTH, |ui| import = self.preset_list(ui, &mut state));
                let width = ui.available_width();
                card(ui, width, |ui| self.editor(ui, &mut state));
            });
            ui.add_space(2.0);
            footer(ui, &mut state);
        }
        // The file dialog blocks, so it must not run while the state is locked.
        if import {
            if let Some(file) = rfd::FileDialog::new()
                .add_filter("Gapa / Gamma Panel", &["ini"])
                .pick_file()
            {
                shared.lock().unwrap().import(&file);
            }
        }
    }

    fn display_row(&mut self, ui: &mut egui::Ui, state: &mut State) {
        row(ui, 30.0, |ui| {
            ui.spacing_mut().interact_size.y = 28.0;
            ui.label(RichText::new("Display").size(13.0).color(MUTED));
            let current = match &state.target {
                None => "All displays".to_string(),
                Some(device) => state
                    .displays
                    .iter()
                    .find(|d| d.device == *device)
                    .map_or_else(|| "Disconnected display".into(), |d| d.label.clone()),
            };
            let mut target = state.target.clone();
            egui::ComboBox::from_id_salt("vision-display")
                .width(330.0)
                .selected_text(current)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut target, None, "All displays");
                    for d in &state.displays {
                        ui.selectable_value(&mut target, Some(d.device.clone()), &d.label);
                    }
                });
            if target != state.target {
                state.set_target(target);
            }

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let (text, color, hint) = match state.outcome {
                    Some(Outcome::Rejected) => (
                        "Not applied",
                        RED,
                        "The display or its driver refused the change.",
                    ),
                    Some(Outcome::Limited) => (
                        "At Windows limit",
                        ACCENT,
                        "Windows blocks curves this strong, so the closest allowed one is on screen.",
                    ),
                    _ if state.settings() == Settings::default() => {
                        ("Normal colors", MUTED, "The monitor is not being changed.")
                    }
                    _ => ("Applied", GREEN, "These colors are on screen now."),
                };
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.spacing_mut().interact_size.y = 18.0;
                    status_pill(ui, text, color)
                })
                .response
                .on_hover_text(hint);
            });
        });
    }

    /// Left card. Returns true when the user asked to import presets.
    fn preset_list(&mut self, ui: &mut egui::Ui, state: &mut State) -> bool {
        heading(ui, "PRESETS", "click to apply");

        let mut clicked = None;
        egui::ScrollArea::vertical()
            .id_salt("vision-presets")
            .max_height(CARD_HEIGHT - 106.0)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                for p in &state.profiles {
                    let hotkey = p.hotkey.map(|h| h.to_string());
                    if preset_row(ui, &p.name, hotkey.as_deref(), p.name == state.active) {
                        clicked = Some(p.name.clone());
                    }
                }
            });
        if let Some(name) = clicked {
            self.rename = None;
            self.confirm_delete = false;
            state.activate(&name);
        }

        let mut import = false;
        ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let half = (ui.available_width() - 8.0) / 2.0;
                if ui
                    .add_sized([half, 30.0], primary("New preset"))
                    .on_hover_text("Creates a preset from the colors on screen")
                    .clicked()
                {
                    let name = state.create();
                    self.start_rename(&name);
                }
                import = ui
                    .add_sized([half, 30.0], secondary("Import"))
                    .on_hover_text("Loads the presets of Gapa / Gamma Panel (gapa.ini)")
                    .clicked();
            });
        });
        import
    }

    /// Right card: the selected preset.
    fn editor(&mut self, ui: &mut egui::Ui, state: &mut State) {
        let name = state.active.clone();
        self.title_row(ui, state, &name);
        self.hotkey_row(ui, state, &name);
        ui.add_space(2.0);
        ui.separator();
        self.sliders(ui, state);

        let saved = state.profile(&name).map(|p| p.settings).unwrap_or_default();
        let modified = !same(&saved, &state.settings());
        ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                if modified {
                    if ui
                        .add_sized([120.0, 30.0], primary("Save changes"))
                        .clicked()
                    {
                        state.save_changes();
                    }
                    if ui.add_sized([70.0, 30.0], secondary("Undo")).clicked() {
                        state.set(saved);
                    }
                } else {
                    ui.add_sized(
                        [120.0, 30.0],
                        egui::Label::new(RichText::new("All saved").size(12.0).color(MUTED)),
                    );
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .add_sized([110.0, 30.0], secondary("Reset colors"))
                        .on_hover_text("Back to the monitor's normal colors")
                        .clicked()
                    {
                        state.set(Settings::default());
                    }
                });
            });
        });
    }

    fn start_rename(&mut self, name: &str) {
        self.confirm_delete = false;
        self.rename = Some(Rename {
            preset: name.to_string(),
            text: name.to_string(),
            focused: false,
        });
    }

    fn title_row(&mut self, ui: &mut egui::Ui, state: &mut State, name: &str) {
        ui.allocate_ui(vec2(ui.available_width(), 28.0), |ui| {
            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                if self.rename.as_ref().is_some_and(|r| r.preset != name) {
                    self.rename = None;
                }
                if let Some(rename) = &mut self.rename {
                    let field = ui.add_sized(
                        [ui.available_width() - 78.0, 28.0],
                        egui::TextEdit::singleline(&mut rename.text)
                            .char_limit(40)
                            .font(FontId::proportional(15.0))
                            .vertical_align(Align::Center),
                    );
                    if !rename.focused {
                        rename.focused = true;
                        field.request_focus();
                        select_all(ui, &field, rename.text.chars().count());
                    }
                    let ok = ui.add_sized([70.0, 28.0], primary("OK")).clicked();
                    let cancel = ui.input(|i| i.key_pressed(egui::Key::Escape));
                    if cancel {
                        self.rename = None;
                    } else if ok || field.lost_focus() {
                        let rename = self.rename.take().unwrap();
                        state.rename(name, &rename.text);
                    }
                    return;
                }

                ui.add(
                    egui::Label::new(RichText::new(name).size(18.0).strong().color(ACCENT))
                        .truncate(),
                );
                if name == NORMAL {
                    return;
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    if self.confirm_delete {
                        if ui.add_sized([62.0, 26.0], secondary("Keep")).clicked() {
                            self.confirm_delete = false;
                        }
                        let delete = egui::Button::new(
                            RichText::new("Delete").size(12.5).strong().color(BG),
                        )
                        .fill(RED);
                        if ui.add_sized([62.0, 26.0], delete).clicked() {
                            self.confirm_delete = false;
                            state.delete(name);
                        }
                    } else {
                        if ui.add_sized([62.0, 26.0], secondary("Delete")).clicked() {
                            self.confirm_delete = true;
                        }
                        if ui.add_sized([66.0, 26.0], secondary("Rename")).clicked() {
                            self.start_rename(name);
                        }
                    }
                });
            });
        });
    }

    fn hotkey_row(&mut self, ui: &mut egui::Ui, state: &mut State, name: &str) {
        row(ui, 28.0, |ui| {
            ui.label(RichText::new("Hotkey").size(13.0).color(MUTED));
            let hotkey = state.profile(name).and_then(|p| p.hotkey);
            let capturing = state.capture.as_deref() == Some(name);
            let (text, color) = match (capturing, hotkey) {
                (true, _) => ("Press a key\u{2026}".to_string(), ACCENT),
                (_, Some(h)) => (h.to_string(), TEXT),
                (_, None) => ("Click to set".to_string(), MUTED),
            };
            let button = egui::Button::new(RichText::new(text).size(13.0).strong().color(color))
                .fill(ROW)
                .stroke(Stroke::new(1.0_f32, if capturing { ACCENT } else { ROW }));
            if ui
                .add_sized([130.0, 28.0], button)
                .on_hover_text("Click, then press the key. Esc cancels.")
                .clicked()
            {
                state.capture = (!capturing).then(|| name.to_string());
            }
            if hotkey.is_some() && !capturing {
                if ui.add_sized([56.0, 28.0], secondary("Clear")).clicked() {
                    state.set_hotkey(name, None);
                }
                if state.polled_only.contains(name) {
                    ui.label(RichText::new("shared key").size(11.0).color(MUTED))
                        .on_hover_text(
                            "Windows or another program also uses this key. The preset still \
                             works, but that program and the game receive the key too.",
                        );
                }
            }
        });
    }

    fn sliders(&mut self, ui: &mut egui::Ui, state: &mut State) {
        let mut settings = state.settings();

        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 5.0;
            let choices = [
                ("All colors", None, ACCENT),
                ("Red", Some(0), CHANNEL_COLORS[0]),
                ("Green", Some(1), CHANNEL_COLORS[1]),
                ("Blue", Some(2), CHANNEL_COLORS[2]),
            ];
            for (text, value, color) in choices {
                let on = self.channel == value;
                let button = egui::Button::new(RichText::new(text).size(12.0).strong().color(
                    if on { BG } else { MUTED },
                ))
                .fill(if on { color } else { ROW });
                let width = if value.is_none() { 84.0 } else { 60.0 };
                if ui.add_sized([width, 24.0], button).clicked() {
                    self.channel = value;
                }
            }
        });

        // Only the control being moved changes, so a preset with different red,
        // green and blue keeps its other differences.
        let edited = match self.channel {
            Some(c) => c..c + 1,
            None => 0..3,
        };
        let mut shown = settings[edited.start];
        let mut changed = false;
        let mults = gamma::MIN_MULT..=gamma::MAX_MULT;
        if slider(ui, "Gamma", &mut shown.gamma, mults.clone(), 1.0, "") {
            settings[edited.clone()].iter_mut().for_each(|c| c.gamma = shown.gamma);
            changed = true;
        }
        let mut percent = shown.brightness * 100.0;
        if slider(ui, "Brightness", &mut percent, -100.0..=100.0, 0.0, "%") {
            let brightness = percent.round() / 100.0;
            settings[edited.clone()].iter_mut().for_each(|c| c.brightness = brightness);
            changed = true;
        }
        if slider(ui, "Contrast", &mut shown.contrast, mults, 1.0, "") {
            settings[edited].iter_mut().for_each(|c| c.contrast = shown.contrast);
            changed = true;
        }
        if changed {
            state.set(settings);
        }

        ui.add_space(2.0);
        curve(ui, &settings, state.outcome == Some(Outcome::Limited));
    }
}

fn footer(ui: &mut egui::Ui, state: &mut State) {
    let mut keep = state.keep_applied;
    ui.checkbox(
        &mut keep,
        RichText::new("Re-apply automatically if the game or Windows resets the colors")
            .size(12.5)
            .color(TEXT),
    );
    if keep != state.keep_applied {
        state.keep_applied = keep;
        state.save();
    }
    let message = if state.gapa_running {
        Some((
            "Gapa is open and fights for the same hotkeys. Close it to use Raid Vision.",
            RED,
        ))
    } else {
        state.notice.as_deref().map(|n| (n, ACCENT))
    };
    if let Some((text, color)) = message {
        ui.label(RichText::new(text).size(12.5).color(color));
    }
}

/// Settings are stored with two decimals, so that is what "equal" means.
fn same(a: &Settings, b: &Settings) -> bool {
    let close = |x: f64, y: f64| (x - y).abs() < 0.005;
    a.iter().zip(b).all(|(a, b)| {
        close(a.gamma, b.gamma)
            && close(a.brightness, b.brightness)
            && close(a.contrast, b.contrast)
    })
}

fn select_all(ui: &egui::Ui, field: &egui::Response, chars: usize) {
    use egui::text::{CCursor, CCursorRange};
    let mut edit = egui::TextEdit::load_state(ui.ctx(), field.id).unwrap_or_default();
    edit.cursor.set_char_range(Some(CCursorRange::two(
        CCursor::new(0),
        CCursor::new(chars),
    )));
    edit.store(ui.ctx(), field.id);
}

fn card(ui: &mut egui::Ui, width: f32, content: impl FnOnce(&mut egui::Ui)) {
    let margin = 12.0;
    egui::Frame::none()
        .fill(PANEL)
        .rounding(8.0)
        .inner_margin(egui::Margin::same(margin))
        .show(ui, |ui| {
            let size = vec2(width - margin * 2.0, CARD_HEIGHT - margin * 2.0);
            ui.allocate_ui_with_layout(size, Layout::top_down(Align::Min), |ui| {
                ui.set_min_size(size);
                ui.set_max_size(size);
                ui.spacing_mut().item_spacing.y = 8.0;
                content(ui);
            });
        });
}

fn heading(ui: &mut egui::Ui, title: &str, hint: &str) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(title).size(11.0).strong().color(ACCENT));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(RichText::new(hint).size(11.0).color(MUTED));
        });
    });
}

fn primary(text: &str) -> egui::Button<'_> {
    egui::Button::new(RichText::new(text).size(12.5).strong().color(BG)).fill(ACCENT)
}

fn secondary(text: &str) -> egui::Button<'_> {
    egui::Button::new(RichText::new(text).size(12.5).color(TEXT)).fill(ROW)
}

/// Name on the left, hot-key on the right. Returns true when clicked.
fn preset_row(ui: &mut egui::Ui, name: &str, hotkey: Option<&str>, active: bool) -> bool {
    let (rect, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, active, name)
    });
    let painter = ui.painter_at(rect);
    let fill = if active {
        ROW_ACTIVE
    } else if response.hovered() {
        Color32::from_rgb(0x2C, 0x31, 0x39)
    } else {
        ROW
    };
    painter.rect_filled(rect, 5.0, fill);
    if active {
        let bar = egui::Rect::from_min_size(rect.min, vec2(3.0, rect.height()));
        painter.rect_filled(bar, 1.5, ACCENT);
    }

    let mut right = rect.right() - 8.0;
    if let Some(key) = hotkey {
        let galley = painter.layout_no_wrap(key.into(), FontId::monospace(11.5), TEXT);
        let badge = egui::Rect::from_min_size(
            egui::pos2(right - galley.size().x - 12.0, rect.center().y - 10.0),
            vec2(galley.size().x + 12.0, 20.0),
        );
        painter.rect_filled(badge, 4.0, BG);
        painter.galley(badge.center() - galley.size() / 2.0, galley, TEXT);
        right = badge.left() - 8.0;
    }
    let text_area = egui::Rect::from_min_max(rect.min, egui::pos2(right, rect.bottom()));
    ui.painter_at(text_area).text(
        egui::pos2(rect.left() + 12.0, rect.center().y),
        Align2::LEFT_CENTER,
        name,
        FontId::proportional(14.0),
        if active { ACCENT } else { TEXT },
    );
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
}

/// Label and typed value above a full-width slider.
fn slider(
    ui: &mut egui::Ui,
    label: &str,
    value: &mut f64,
    range: std::ops::RangeInclusive<f64>,
    neutral: f64,
    suffix: &str,
) -> bool {
    let decimals = if suffix.is_empty() { 2 } else { 0 };
    let step = if suffix.is_empty() { 0.01 } else { 1.0 };
    let mut changed = false;
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 2.0;
        ui.horizontal(|ui| {
            ui.label(RichText::new(label).size(13.0).color(TEXT));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                changed |= ui
                    .add_sized(
                        [58.0, 20.0],
                        egui::DragValue::new(value)
                            .range(range.clone())
                            .speed(step)
                            .fixed_decimals(decimals)
                            .suffix(suffix),
                    )
                    .on_hover_text("Drag, or click to type a value")
                    .changed();
            });
        });
        ui.spacing_mut().slider_width = ui.available_width();
        ui.visuals_mut().selection.bg_fill = ACCENT.gamma_multiply(0.6);
        let response = ui.add(
            egui::Slider::new(value, range)
                .logarithmic(suffix.is_empty())
                .step_by(step)
                .show_value(false)
                .trailing_fill(true),
        );
        changed |= response.changed();
        if response.double_clicked() {
            *value = neutral;
            changed = true;
        }
    });
    changed
}

/// The curve that is on screen, against the neutral diagonal.
fn curve(ui: &mut egui::Ui, settings: &Settings, limited: bool) {
    let mut ramp = gamma::build_ramp(settings);
    if limited {
        ramp = gamma::limit_ramp(&ramp);
    }
    // Leave room for the button row under it.
    let height = (ui.available_height() - 40.0).max(40.0);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 5.0, BG);
    let area = rect.shrink(5.0);
    let point = |x: f32, y: f32| {
        egui::pos2(
            area.left() + x * area.width(),
            area.bottom() - y * area.height(),
        )
    };
    painter.line_segment(
        [point(0.0, 0.0), point(1.0, 1.0)],
        Stroke::new(1.0_f32, Color32::from_gray(0x3A)),
    );
    let linked = settings[0] == settings[1] && settings[1] == settings[2];
    for (c, color) in CHANNEL_COLORS.iter().enumerate() {
        let line = ramp[c * 256..(c + 1) * 256]
            .iter()
            .enumerate()
            .map(|(i, v)| point(i as f32 / 255.0, *v as f32 / 65535.0))
            .collect();
        let color = if linked { ACCENT } else { *color };
        painter.add(egui::Shape::line(line, Stroke::new(1.6_f32, color)));
        if linked {
            break;
        }
    }
}
