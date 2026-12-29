//! Raid Monitor screen. The log reading behind it lives in `main.rs`.

use crate::lang::tr;
use crate::theme::*;
use crate::*;
use eframe::egui::{vec2, Align, Align2, Color32, FontId, Layout, RichText, Sense, Stroke, Ui};

const HISTORY_ROW: f32 = 30.0;

impl RaidRadar {
    pub fn monitor_page(&mut self, ui: &mut Ui) {
        let now = self.shared.lock().unwrap().clone();
        self.toolbar(ui, &now);
        self.folder_row(ui, &now);

        // ---- Verdict ----
        let closed = now.monitoring && !now.game_running;
        let (headline, note) = if closed {
            (tr("GAME CLOSED"), tr("Escape from Tarkov is not running."))
        } else {
            (tr(&now.headline), tr(&now.note))
        };
        let color = match now.status {
            _ if closed => RED,
            Status::Same => GREEN,
            Status::Different => RED,
            Status::Info => ACCENT,
            Status::Idle => MUTED,
        };
        verdict(ui, headline, note, color);

        // ---- Match cards ----
        let Some(current) = &now.current else { return };
        let title = if now.in_raid && !closed { tr("CURRENT MATCH") } else { tr("LAST MATCH") };
        if let Some(previous) = &now.previous {
            // Same server, same color: the comparison is visible at a glance.
            let other = if now.status == Status::Same && !closed { color } else { TEXT };
            ui.columns(2, |sides| {
                match_card(&mut sides[0], "previous", tr("PREVIOUS MATCH"), previous, other);
                match_card(&mut sides[1], "current", title, current, color);
            });
        } else {
            match_card(ui, "current", title, current, color);
        }

        // ---- Earlier matches ----
        let shown = |r: &&RaidView| {
            r.time != current.time && now.previous.as_ref().is_none_or(|p| p.time != r.time)
        };
        let earlier: Vec<&RaidView> = now.history.iter().filter(shown).collect();
        ui.add_space(2.0);
        row(ui, 26.0, |ui| {
            ui.label(bold(tr("HISTORY"), 11.5, ACCENT));
            right(ui, |ui| {
                let label = tr("See all ({n})").replace("{n}", &now.history.len().to_string());
                if !now.history.is_empty() && ui.add(secondary(&label)).clicked() {
                    self.show_history = true;
                }
            });
        });
        if earlier.is_empty() {
            ui.label(text(tr("Your next matches will be listed here."), 12.5, MUTED));
        }
        ui.spacing_mut().item_spacing.y = 4.0;
        let fits = (ui.available_height() / (HISTORY_ROW + 4.0)) as usize;
        for r in earlier.into_iter().take(fits) {
            history_line(ui, r);
        }
    }

    /// What is being watched, and how you are told about it.
    fn toolbar(&mut self, ui: &mut Ui, now: &Shared) {
        row(ui, 28.0, |ui| {
            if now.monitoring {
                status_pill(ui, tr("Monitoring"), GREEN);
                if now.game_running {
                    status_pill(ui, tr("Game open"), GREEN);
                } else {
                    status_pill(ui, tr("Game closed"), RED);
                }
            } else {
                status_pill(ui, tr("Not monitoring"), MUTED);
            }
            right(ui, |ui| {
                let test = ui.add(secondary(tr("Test"))).on_hover_text(tr("Plays the alert sound"));
                if test.clicked() {
                    play_alert();
                }
                ui.checkbox(&mut self.sound_ui, text(tr("Sound"), 13.0, TEXT))
                    .on_hover_text(tr("Play a sound when your SCAV joins the raid your PMC was in"));
                let (label, color) = if self.discord_enabled {
                    (tr("Discord: on"), GREEN)
                } else {
                    (tr("Discord: off"), MUTED)
                };
                if ui.add(egui::Button::new(text(label, 13.0, color))).clicked() {
                    self.show_discord = true;
                }
            });
        });
    }

    /// One line once the folder works; the full field, with examples, until then.
    fn folder_row(&mut self, ui: &mut Ui, now: &Shared) {
        if now.checked && !now.monitoring {
            self.edit_folder = true;
        }
        if !self.edit_folder {
            card(ui, |ui| {
                row(ui, 24.0, |ui| {
                    ui.label(text(tr("Logs folder"), 12.5, MUTED));
                    right(ui, |ui| {
                        if ui.add(secondary(tr("Change"))).clicked() {
                            self.edit_folder = true;
                        }
                        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                            ui.add(egui::Label::new(text(&self.folder, 13.0, TEXT)).truncate());
                        });
                    });
                });
            });
            return;
        }
        card(ui, |ui| {
            ui.label(text(tr("Logs folder"), 12.5, MUTED));
            ui.horizontal(|ui| {
                let field = ui.add_sized(
                    [ui.available_width() - 108.0, 30.0],
                    egui::TextEdit::singleline(&mut self.folder)
                        .vertical_align(Align::Center)
                        .margin(egui::Margin::symmetric(8.0, 4.0))
                        .hint_text(text(r"C:\Battlestate Games\Escape from Tarkov\Logs", 13.0, BORDER)),
                );
                if field.lost_focus() && now.monitoring {
                    self.edit_folder = false;
                }
                if ui.add_sized([100.0, 30.0], primary(tr("Browse"))).clicked() {
                    if let Some(p) = rfd::FileDialog::new().pick_folder() {
                        self.folder = p.display().to_string();
                        self.edit_folder = false;
                    }
                }
            });
            ui.spacing_mut().item_spacing.y = 3.0;
            for (label, path) in [
                (tr("Steam"), r"C:\Steam\steamapps\common\Escape from Tarkov\build\Logs"),
                (tr("Standalone"), r"C:\Battlestate Games\Escape from Tarkov\Logs"),
            ] {
                ui.label(text(format!("{label}:  {path}"), 12.0, MUTED));
            }
        });
    }

    pub fn history_modal(&mut self, ctx: &egui::Context) {
        if !self.show_history {
            return;
        }
        let history = self.shared.lock().unwrap().history.clone();
        let close = modal(ctx, tr("Match history"), 470.0, |ui| {
            ui.label(text(
                tr("Your last 10 matches. They stay here even after you close the game."),
                12.5,
                MUTED,
            ));
            ui.add_space(4.0);
            egui::ScrollArea::vertical().max_height(520.0).min_scrolled_height(520.0).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 6.0;
                for r in &history {
                    history_card(ui, r);
                }
            });
        });
        self.show_history = !close;
    }

    pub fn discord_modal(&mut self, ctx: &egui::Context) {
        if !self.show_discord {
            return;
        }
        let mut done = false;
        let close = modal(ctx, tr("Discord alerts"), 440.0, |ui| {
            ui.checkbox(
                &mut self.discord_enabled,
                bold(tr("Send me a private message for every raid"), 14.0, TEXT),
            );
            ui.label(text(
                tr("It has the map, the server, if you are PMC or SCAV, and the result of the comparison."),
                12.5,
                MUTED,
            ));
            ui.add_space(4.0);
            card(ui, |ui| {
                ui.label(bold(tr("1. Join our Discord server"), 13.5, TEXT));
                ui.label(text(
                    tr("The bot can only message people who are in the server."),
                    12.5,
                    MUTED,
                ));
                let join = primary(tr("Join the Tarkov.space Discord"));
                if ui.add_sized([ui.available_width(), 32.0], join).clicked() {
                    open_url(DISCORD_INVITE_URL);
                }
            });
            card(ui, |ui| {
                ui.label(bold(tr("2. Paste your User ID"), 13.5, TEXT));
                ui.add(
                    egui::TextEdit::singleline(&mut self.discord_user)
                        .desired_width(f32::INFINITY)
                        .margin(egui::Margin::symmetric(8.0, 6.0))
                        .hint_text(text("123456789012345678", 13.0, BORDER)),
                );
                ui.label(text(
                    tr("In Discord, open Settings > Advanced and turn on Developer Mode. Then right-click your name and choose Copy User ID."),
                    12.5,
                    MUTED,
                ));
            });
            ui.add_space(4.0);
            row(ui, 34.0, |ui| {
                self.discord_test_button(ui);
                right(ui, |ui| done = ui.add_sized([110.0, 32.0], secondary(tr("Done"))).clicked());
            });
        });
        if close || done {
            self.show_discord = false;
            save_discord(&self.discord_config());
        }
    }

    /// One test every 10 seconds, so nobody floods the bot.
    fn discord_test_button(&mut self, ui: &mut Ui) {
        let wait = self.discord_test_at.map_or(0.0, |t| 10.0 - t.elapsed().as_secs_f32());
        let label = if wait > 0.0 {
            tr("Send test ({n}s)").replace("{n}", &format!("{}", wait.ceil()))
        } else {
            tr("Send test").to_string()
        };
        let button = primary(&label).min_size(vec2(140.0, 32.0));
        if ui.add_enabled(wait <= 0.0, button).clicked() {
            self.discord_test_at = Some(Instant::now());
            let config = self.discord_config();
            save_discord(&config);
            let result = self.discord_test.clone();
            *result.lock().unwrap() = Some(Test::Sending);
            let ctx = ui.ctx().clone();
            thread::spawn(move || {
                let sent =
                    discord_send(&config, "\u{2705} Test: Tarkov.space Raid Monitor is connected.");
                *result.lock().unwrap() = Some(match sent {
                    Ok(()) => Test::Sent,
                    Err(e) => Test::Failed(e),
                });
                ctx.request_repaint();
            });
        }
        let (label, color) = match &*self.discord_test.lock().unwrap() {
            None => return,
            Some(Test::Sending) => (tr("Sending\u{2026}").to_string(), MUTED),
            Some(Test::Sent) => (tr("Sent! Check your Discord.").to_string(), GREEN),
            Some(Test::Failed(e)) => (tr("Failed: {error}").replace("{error}", e), RED),
        };
        ui.add(egui::Label::new(text(label, 12.5, color)).truncate());
    }
}

/// Result of the last Discord test.
pub enum Test {
    Sending,
    Sent,
    Failed(String),
}

fn verdict(ui: &mut Ui, headline: &str, note: &str, color: Color32) {
    egui::Frame::none()
        .fill(color.gamma_multiply(0.08))
        .stroke(Stroke::new(1.0_f32, color.gamma_multiply(0.45)))
        .rounding(10.0)
        .inner_margin(egui::Margin::symmetric(12.0, 12.0))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.vertical_centered(|ui| {
                ui.label(bold(headline, 32.0, color));
                ui.label(text(note, 13.0, TEXT));
            });
        });
}

fn tags(ui: &mut Ui, r: &RaidView) {
    ui.spacing_mut().item_spacing.x = 5.0;
    chip(ui, &r.mode_tag, ACCENT, BG);
    chip(ui, &r.side, if r.side == "PMC" { PMC } else { SCAV }, TEXT);
}

fn match_card(ui: &mut Ui, id: &str, title: &str, r: &RaidView, color: Color32) {
    card(ui, |ui| {
        row(ui, 20.0, |ui| {
            ui.label(bold(title, 11.5, ACCENT));
            right(ui, |ui| tags(ui, r));
        });
        ui.label(RichText::new(&r.ip).size(19.0).monospace().color(color));
        ui.spacing_mut().interact_size.y = 18.0;
        // "nick (id)": the id gets its own smaller line, so it always fits.
        let (nick, id_text) = r.profile.split_once(" (").unwrap_or((&r.profile, ""));
        egui::Grid::new(id).num_columns(2).spacing(vec2(12.0, 5.0)).show(ui, |ui| {
            for (label, value) in [
                (tr("Map"), r.location.as_str()),
                (tr("Mode"), r.mode.as_str()),
                (tr("Time"), r.time.as_str()),
                (tr("Profile"), nick),
            ] {
                ui.label(text(label, 12.5, MUTED));
                ui.label(text(value, 13.5, TEXT));
                ui.end_row();
            }
        });
        let id_text = id_text.trim_end_matches(')');
        ui.label(RichText::new(if id_text.is_empty() { " " } else { id_text }).size(11.0).monospace().color(MUTED));
    });
}

/// One match in one line: side, map, server and time in fixed columns.
fn history_line(ui: &mut Ui, r: &RaidView) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), HISTORY_ROW), Sense::hover());
    let painter = ui.painter().with_clip_rect(rect);
    painter.rect_filled(rect, 6.0, PANEL);
    let y = rect.center().y;
    let side = egui::Rect::from_center_size(egui::pos2(rect.left() + 32.0, y), vec2(46.0, 19.0));
    if !r.side.is_empty() {
        painter.rect_filled(side, 5.0, if r.side == "PMC" { PMC } else { SCAV });
        painter.text(side.center(), Align2::CENTER_CENTER, &r.side, bold_font(11.0), TEXT);
    }
    let at = |x: f32| egui::pos2(rect.left() + x, y);
    painter.text(at(66.0), Align2::LEFT_CENTER, &r.location, FontId::proportional(13.5), TEXT);
    painter.text(at(212.0), Align2::LEFT_CENTER, &r.mode_tag, FontId::proportional(12.5), MUTED);
    painter.text(at(300.0), Align2::LEFT_CENTER, &r.ip, FontId::monospace(12.5), ACCENT);
    let end = egui::pos2(rect.right() - 12.0, y);
    painter.text(end, Align2::RIGHT_CENTER, &r.time, FontId::proportional(12.5), MUTED);
}

fn history_card(ui: &mut Ui, r: &RaidView) {
    card(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 3.0;
        row(ui, 20.0, |ui| {
            ui.label(RichText::new(&r.ip).monospace().size(14.5).color(ACCENT));
            right(ui, |ui| tags(ui, r));
        });
        let line = format!("{}  \u{00b7}  {}  \u{00b7}  {}", r.location, r.mode, r.time);
        ui.label(text(line, 12.5, TEXT));
        if r.profile != r.side {
            ui.add(egui::Label::new(text(&r.profile, 12.0, MUTED)).truncate());
        }
    });
}
