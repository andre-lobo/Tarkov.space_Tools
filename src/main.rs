#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod lang;
mod monitor;
#[cfg(feature = "shots")]
mod shots;
mod theme;
mod update;
mod vision;

use eframe::egui;
use lang::{msg, tr, Lang};
use theme::*;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use std::{fs, thread};

use notify::{RecursiveMode, Watcher};
use tray_icon::menu::{Menu, MenuEvent, MenuItem};
use tray_icon::{TrayIconBuilder, TrayIconEvent};
use windows::Win32::System::Diagnostics::Debug::Beep;

const APP_TITLE: &str = "Tarkov.space Tools";
const GAME_EXE: &str = "EscapeFromTarkov.exe";

/// Human-readable version string, e.g. "v1.0.0 · build 12 · 14ec9d3".
/// The hash/build number are injected by build.rs and change every commit.
fn app_version() -> String {
    format!(
        "v{} \u{00b7} build {} \u{00b7} {}",
        env!("CARGO_PKG_VERSION"),
        env!("BUILD_NUM"),
        env!("BUILD_HASH"),
    )
}

fn decode_png(bytes: &[u8]) -> Option<(Vec<u8>, u32, u32)> {
    let img = image::load_from_memory(bytes).ok()?.to_rgba8();
    let (w, h) = img.dimensions();
    Some((img.into_raw(), w, h))
}

/// One tool per tab.
#[derive(Clone, Copy, PartialEq)]
enum Tab {
    RaidVision,
    RaidMonitor,
}

fn main() -> eframe::Result<()> {
    #[cfg(feature = "shots")]
    return shots::run();
    #[cfg(not(feature = "shots"))]
    run()
}

#[cfg_attr(feature = "shots", allow(dead_code))]
fn run() -> eframe::Result<()> {
    // Two copies would fight over the hot-keys and send every alert twice.
    if !claim_single_instance() {
        show_running_instance();
        return Ok(());
    }

    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([660.0, 760.0])
        .with_resizable(false)
        .with_maximize_button(false)
        .with_title(APP_TITLE);

    if let Some((rgba, w, h)) = decode_png(include_bytes!("../assets/icon_128.png")) {
        viewport = viewport.with_icon(std::sync::Arc::new(egui::IconData {
            rgba,
            width: w,
            height: h,
        }));
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    let result = eframe::run_native(APP_TITLE, options, Box::new(|cc| Ok(Box::new(RaidRadar::new(cc)))));
    vision::shutdown();
    result
}

#[derive(Clone, Copy, PartialEq)]
enum Status {
    Idle,
    Same,
    Different,
    Info,
}

impl Default for Status {
    fn default() -> Self {
        Status::Idle
    }
}

/// One raid-create event parsed from application_000.log.
#[derive(Clone)]
struct Raid {
    ts: String,
    profile_id: String,
    addr: String, // ip:port
    location: String,
    game_mode: String,
    sid: String,
    mode_tag: String, // PvP / PvE / PvP Season (from "Session mode:")
}

impl Raid {
    fn key(&self) -> String {
        // Include the profile id: PMC and SCAV share the same Sid when they enter
        // the SAME raid instance, so keying on Sid alone would drop the SCAV entry.
        if self.sid.is_empty() {
            format!("{}|{}", self.profile_id, self.addr)
        } else {
            format!("{}|{}", self.sid, self.profile_id)
        }
    }
}

/// Local player identity resolved from the logs (cached).
/// PMC profile ids are those "selected" at login (one per game mode: PvE / PvP /
/// PvP Season). Any raid profile id that is NOT a selected profile is a SCAV.
#[derive(Clone, Default)]
struct ProfileCtx {
    pmc_ids: HashSet<String>,
    nick_by_id: HashMap<String, String>,
    resolved: bool,
}

/// Display-ready view of a raid for the UI.
#[derive(Clone, Default)]
struct RaidView {
    time: String,
    ip: String,
    location: String,
    mode: String,
    profile: String,
    mode_tag: String,
    side: String, // "PMC" / "SCAV" / ""
}

fn build_view(r: &Raid, ctx: &ProfileCtx) -> RaidView {
    RaidView {
        time: fmt_time(&r.ts),
        ip: if r.addr.is_empty() { "-".into() } else { r.addr.clone() },
        location: normalize_map(&r.location),
        mode: capitalize(&r.game_mode),
        profile: profile_label(r, ctx),
        mode_tag: r.mode_tag.clone(),
        side: profile_side(r, ctx).to_string(),
    }
}

/// Map the game's internal location id to the friendly map name.
fn normalize_map(raw: &str) -> String {
    let k = raw.trim().to_lowercase();
    if k.is_empty() {
        return "-".into();
    }
    if k.starts_with("factory4") || k == "factory" {
        return "Factory".into();
    }
    if k.starts_with("sandbox") {
        return "Ground Zero".into();
    }
    let name = match k.as_str() {
        "bigmap" | "customs" => "Customs",
        "interchange" => "Interchange",
        "lighthouse" => "Lighthouse",
        "rezervbase" | "reserve" => "Reserve",
        "shoreline" => "Shoreline",
        "tarkovstreets" | "streets" => "Streets of Tarkov",
        "woods" | "woods_snow" => "Woods",
        "laboratory" | "lab" => "The Lab",
        "labyrinth" => "The Labyrinth",
        "terminal" => "Terminal",
        "icebreaker" => "Icebreaker",
        _ => return raw.trim().to_string(), // unknown -> show as-is
    };
    name.into()
}

/// "PMC" / "SCAV" / "" (unresolved).
fn profile_side(r: &Raid, ctx: &ProfileCtx) -> &'static str {
    if r.profile_id.is_empty() || ctx.pmc_ids.is_empty() {
        ""
    } else if ctx.pmc_ids.contains(&r.profile_id) {
        "PMC"
    } else {
        "SCAV"
    }
}

/// Map the raw "Session mode:" value to a friendly tag.
fn mode_label(raw: &str) -> String {
    match raw {
        "PvpSeason" => "PvP Season".into(),
        "Regular" => "PvP".into(),
        "Pve" => "PvE".into(),
        other => other.to_string(),
    }
}

/// "2026-09-04 00:43:23.734" -> "2026-09-04 00:43:23" (24h, drop milliseconds).
fn fmt_time(ts: &str) -> String {
    ts.split('.').next().unwrap_or(ts).trim().to_string()
}

fn capitalize(s: &str) -> String {
    if s.is_empty() {
        return "-".into();
    }
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

/// PMC -> "nick (ProfileId)"; SCAV -> "SCAV"; unresolved -> shortened id.
fn profile_label(r: &Raid, ctx: &ProfileCtx) -> String {
    if r.profile_id.is_empty() {
        return "-".into();
    }
    if ctx.pmc_ids.contains(&r.profile_id) {
        let nick = ctx
            .nick_by_id
            .get(&r.profile_id)
            .cloned()
            .unwrap_or_else(|| "PMC".into());
        format!("{} ({})", nick, r.profile_id)
    } else if ctx.pmc_ids.is_empty() {
        // Couldn't resolve any PMC id yet -> don't guess SCAV.
        short_id(&r.profile_id)
    } else {
        "SCAV".into()
    }
}

fn short_id(id: &str) -> String {
    if id.is_empty() {
        "-".into()
    } else if id.len() > 12 {
        format!("{}\u{2026}{}", &id[..6], &id[id.len() - 4..])
    } else {
        id.to_string()
    }
}

/// State shared between the UI thread and the background watcher thread.
#[derive(Clone, Default)]
struct Shared {
    /// The folder was looked at at least once.
    checked: bool,
    monitoring: bool,
    game_running: bool,
    in_raid: bool,
    status: Status,
    headline: String,
    note: String,
    current: Option<RaidView>,
    previous: Option<RaidView>,
    history: Vec<RaidView>,
}

struct RaidRadar {
    tab: Tab,
    vision: vision::Panel,
    folder: String,
    prev_folder: String,
    shared: Arc<Mutex<Shared>>,
    ctrl: mpsc::Sender<String>,
    sound: Arc<AtomicBool>,
    sound_ui: bool,
    icon: Option<egui::TextureHandle>,
    show_history: bool,
    /// The Logs folder is being changed.
    edit_folder: bool,
    visible: Arc<AtomicBool>,
    update: Arc<Mutex<update::Status>>,
    // Discord alert
    show_discord: bool,
    discord_enabled: bool,
    discord_official: bool,
    discord_webhook: String,
    discord_token: String,
    discord_user: String,
    discord_shared: Arc<Mutex<DiscordConfig>>,
    discord_test: Arc<Mutex<Option<monitor::Test>>>,
    discord_test_at: Option<Instant>,
}

impl RaidRadar {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        theme::install(&cc.egui_ctx);
        lang::load();
        let folder = load_config();
        let shared = Arc::new(Mutex::new(Shared::default()));
        let sound = Arc::new(AtomicBool::new(true));
        let (ctrl_tx, ctrl_rx) = mpsc::channel::<String>();

        let dcfg = load_discord();
        let discord_shared = Arc::new(Mutex::new(dcfg.clone()));

        spawn_worker(
            cc.egui_ctx.clone(),
            shared.clone(),
            sound.clone(),
            discord_shared.clone(),
            folder.clone(),
            ctrl_rx,
        );

        let icon = decode_png(include_bytes!("../assets/icon_128.png")).map(|(rgba, w, h)| {
            let img = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &rgba);
            cc.egui_ctx
                .load_texture("app-icon", img, egui::TextureOptions::LINEAR)
        });

        // System tray icon + menu (runs on its own thread with a Win32 message loop).
        let visible = Arc::new(AtomicBool::new(true));
        spawn_tray(cc.egui_ctx.clone(), visible.clone());

        Self {
            tab: Tab::RaidVision,
            vision: vision::Panel::new(&cc.egui_ctx),
            prev_folder: folder.clone(),
            folder,
            shared,
            ctrl: ctrl_tx,
            sound,
            sound_ui: true,
            icon,
            show_history: false,
            edit_folder: false,
            visible,
            update: Arc::new(Mutex::new(update::Status::Idle)),
            show_discord: false,
            discord_enabled: dcfg.enabled,
            discord_official: dcfg.official,
            discord_webhook: dcfg.webhook,
            discord_token: dcfg.token,
            discord_user: dcfg.user,
            discord_shared,
            discord_test: Arc::default(),
            discord_test_at: None,
        }
    }
}

fn check_update(ctx: egui::Context, state: Arc<Mutex<update::Status>>) {
    *state.lock().unwrap() = update::Status::Checking;
    ctx.request_repaint();
    thread::spawn(move || {
        let status = update::check();
        *state.lock().unwrap() = status;
        ctx.request_repaint();
    });
}

/// Open a URL in the default browser (no console flash).
fn open_url(url: &str) {
    use windows::core::{HSTRING, PCWSTR};
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let op = HSTRING::from("open");
    let file = HSTRING::from(url);
    unsafe {
        ShellExecuteW(
            None,
            PCWSTR(op.as_ptr()),
            PCWSTR(file.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        );
    }
}

static TRAY_THREAD: AtomicU32 = AtomicU32::new(0);

/// The menu can only be changed by the thread that made it.
fn retranslate_tray() {
    use windows::Win32::Foundation::{LPARAM, WPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{PostThreadMessageW, WM_APP};
    let thread = TRAY_THREAD.load(Ordering::Relaxed);
    if thread != 0 {
        let _ = unsafe { PostThreadMessageW(thread, WM_APP, WPARAM(0), LPARAM(0)) };
    }
}

/// Creates the tray icon on a dedicated thread that runs a Win32 message loop,
/// so tray/menu events are pumped reliably (independent of the egui loop).
fn spawn_tray(ctx: egui::Context, visible: Arc<AtomicBool>) {
    thread::spawn(move || {
        let (rgba, w, h) = match decode_png(include_bytes!("../assets/icon_32.png")) {
            Some(v) => v,
            None => return,
        };
        let icon = match tray_icon::Icon::from_rgba(rgba, w, h) {
            Ok(i) => i,
            Err(_) => return,
        };
        let menu = Menu::new();
        let toggle = MenuItem::new(tr("Show / Hide"), true, None);
        let quit = MenuItem::new(tr("Quit"), true, None);
        let _ = menu.append(&toggle);
        let _ = menu.append(&quit);
        let toggle_id = toggle.id().clone();
        let quit_id = quit.id().clone();

        // Keep the tray alive for the life of the thread.
        let _tray = match TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_tooltip(APP_TITLE)
            .with_icon(icon)
            .build()
        {
            Ok(t) => t,
            Err(_) => return,
        };

        // Menu clicks (Show/Hide, Quit).
        {
            let ctx = ctx.clone();
            let visible = visible.clone();
            MenuEvent::set_event_handler(Some(move |ev: MenuEvent| {
                if ev.id == quit_id {
                    vision::shutdown();
                    std::process::exit(0);
                } else if ev.id == toggle_id {
                    let show = !window_is_visible();
                    visible.store(show, Ordering::Relaxed);
                    set_window_visible(show);
                    ctx.request_repaint();
                }
            }));
        }
        // Left-click the tray icon to restore.
        {
            let ctx = ctx.clone();
            let visible = visible.clone();
            TrayIconEvent::set_event_handler(Some(move |ev: TrayIconEvent| {
                if let TrayIconEvent::Click {
                    button: tray_icon::MouseButton::Left,
                    button_state: tray_icon::MouseButtonState::Up,
                    ..
                } = ev
                {
                    visible.store(true, Ordering::Relaxed);
                    set_window_visible(true);
                    ctx.request_repaint();
                }
            }));
        }

        // Win32 message loop: dispatches tray + menu messages to their handlers.
        unsafe {
            use windows::Win32::System::Threading::GetCurrentThreadId;
            use windows::Win32::UI::WindowsAndMessaging::{
                DispatchMessageW, GetMessageW, TranslateMessage, MSG, WM_APP,
            };
            TRAY_THREAD.store(GetCurrentThreadId(), Ordering::Relaxed);
            let mut event = MSG::default();
            while GetMessageW(&mut event, None, 0, 0).as_bool() {
                if event.hwnd.is_invalid() && event.message == WM_APP {
                    toggle.set_text(tr("Show / Hide"));
                    quit.set_text(tr("Quit"));
                }
                let _ = TranslateMessage(&event);
                DispatchMessageW(&event);
            }
        }
    });
}

impl eframe::App for RaidRadar {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Keep ticking so background/tray-driven repaints stay responsive.
        ctx.request_repaint_after(Duration::from_millis(300));
        self.sync_settings();

        // egui needs the side panels before the central one, or they overlap it.
        egui::TopBottomPanel::bottom("bottom_bar")
            .frame(egui::Frame::none().fill(BG).inner_margin(egui::Margin::symmetric(12.0, 10.0)))
            .show(ctx, |ui| row(ui, 32.0, |ui| self.bottom_bar(ui)));

        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(BG).inner_margin(egui::Margin::symmetric(12.0, 12.0)))
            .show(ctx, |ui| {
                row(ui, 32.0, |ui| self.header(ui));
                // Everything below belongs to the open tab and stays inside its border.
                let page = tab_frame(ui, &mut self.tab);
                let mut page = ui.new_child(egui::UiBuilder::new().max_rect(page));
                match self.tab {
                    Tab::RaidVision => self.vision.ui(&mut page),
                    Tab::RaidMonitor => self.monitor_page(&mut page),
                }
            });

        self.history_modal(ctx);
        self.discord_modal(ctx);
    }
}

impl RaidRadar {
    /// Hands what changed on screen to the worker thread.
    fn sync_settings(&mut self) {
        if self.folder != self.prev_folder {
            self.prev_folder = self.folder.clone();
            save_config(&self.folder);
            let _ = self.ctrl.send(self.folder.clone());
        }
        self.sound.store(self.sound_ui, Ordering::Relaxed);
        let config = self.discord_config();
        *self.discord_shared.lock().unwrap() = config;
    }

    fn discord_config(&self) -> DiscordConfig {
        DiscordConfig {
            enabled: self.discord_enabled,
            official: self.discord_official,
            webhook: self.discord_webhook.clone(),
            token: self.discord_token.clone(),
            user: self.discord_user.clone(),
        }
    }

    fn header(&mut self, ui: &mut egui::Ui) {
        if let Some(icon) = &self.icon {
            ui.image((icon.id(), egui::vec2(28.0, 28.0)));
        }
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.label(bold("Tarkov", 20.0, TEXT));
            ui.label(bold(".space", 20.0, TLD));
            ui.label(bold(" Tools", 20.0, ACCENT));
        });
        right(ui, |ui| {
            let mut language = lang::current();
            segmented(ui, &mut language, &[(Lang::En, "EN"), (Lang::Pt, "PT")], 38.0);
            if language != lang::current() {
                lang::set(language);
                lang::save();
                retranslate_tray();
            }
        });
    }

    fn bottom_bar(&mut self, ui: &mut egui::Ui) {
        ui.label(text(app_version(), 11.5, MUTED));
        let status = self.update.lock().unwrap().clone();
        match status {
            update::Status::Idle | update::Status::Error => {
                let label = if status == update::Status::Error {
                    tr("Check failed, try again")
                } else {
                    tr("Check updates")
                };
                if ui.add(secondary(label)).clicked() {
                    check_update(ui.ctx().clone(), self.update.clone());
                }
            }
            update::Status::Checking => {
                ui.label(text(tr("Checking\u{2026}"), 12.5, MUTED));
            }
            update::Status::UpToDate => {
                ui.label(text(tr("Up to date"), 12.5, GREEN));
            }
            update::Status::Available(version) => {
                let label = tr("Get v{version}").replace("{version}", &version);
                if ui.add(primary(&label)).clicked() {
                    open_url(&update::release_page(&version));
                }
            }
        }
        right(ui, |ui| {
            if ui.add(secondary(tr("Minimize to tray")).min_size(egui::vec2(0.0, 30.0))).clicked() {
                self.visible.store(false, Ordering::Relaxed);
                set_window_visible(false);
            }
        });
    }
}

/// Tabs on top of a bordered page. The open tab shares the page's border and has no
/// line under it, so both read as one piece. Returns the area inside the page.
fn tab_frame(ui: &mut egui::Ui, tab: &mut Tab) -> egui::Rect {
    const HEIGHT: f32 = 38.0;
    const WIDTH: f32 = 170.0;
    let area = ui.available_rect_before_wrap();
    let page = egui::Rect::from_min_max(area.min + egui::vec2(0.0, HEIGHT), area.max).shrink(0.5);
    let line = |color| egui::Stroke::new(1.0_f32, color);
    let top = egui::Rounding {
        nw: 8.0,
        ne: 8.0,
        sw: 0.0,
        se: 0.0,
    };

    let tabs = [
        (Tab::RaidVision, "Raid Vision"),
        (Tab::RaidMonitor, "Raid Monitor"),
    ];
    let mut items = Vec::new();
    for (i, (value, text)) in tabs.into_iter().enumerate() {
        let left = page.left() + 14.0 + i as f32 * (WIDTH + 6.0);
        let rect = egui::Rect::from_min_max(
            egui::pos2(left, area.top() + 0.5),
            egui::pos2(left + WIDTH, page.top()),
        );
        let response = ui
            .interact(rect, ui.id().with(("tab", i)), egui::Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        if response.clicked() {
            *tab = value;
        }
        items.push((value, text, rect, response));
    }

    let painter = ui.painter();
    painter.rect(page, 8.0, BG, line(ACCENT));
    for (value, text, rect, response) in items {
        let on = *tab == value;
        response.widget_info(|| {
            egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, on, text)
        });
        let color = if on {
            let bottom = rect.bottom();
            painter.rect(rect.with_max_y(bottom - 1.0), top, BG, line(ACCENT));
            // Opens the tab into the page.
            let seam = rect.shrink2(egui::vec2(1.0, 0.0));
            let seam = seam.with_min_y(bottom - 3.0).with_max_y(bottom + 2.0);
            painter.rect_filled(seam, 0.0, BG);
            ACCENT
        } else {
            let closed = rect.with_max_y(rect.bottom() - 1.0).with_min_y(rect.top() + 4.0);
            painter.rect(closed, top, PANEL, line(BORDER));
            if response.hovered() {
                TEXT
            } else {
                MUTED
            }
        };
        painter.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            text,
            bold_font(15.0),
            color,
        );
    }
    page.shrink2(egui::vec2(14.0, 12.0))
}

// ---- Background monitoring worker ----

fn spawn_worker(
    ctx: egui::Context,
    shared: Arc<Mutex<Shared>>,
    sound: Arc<AtomicBool>,
    discord: Arc<Mutex<DiscordConfig>>,
    initial_folder: String,
    ctrl_rx: mpsc::Receiver<String>,
) {
    thread::spawn(move || {
        let (ev_tx, ev_rx) = mpsc::channel::<notify::Result<notify::Event>>();
        let mut watcher = notify::recommended_watcher(move |res| {
            let _ = ev_tx.send(res);
        })
        .ok();

        let mut folder = initial_folder;
        let mut watched: Option<PathBuf> = None;
        let mut initialized = false;
        let mut last_key = String::new();
        let mut pctx = ProfileCtx::default();
        let mut tick: u32 = 0;

        let apply_folder =
            |new: &str,
             watcher: &mut Option<notify::RecommendedWatcher>,
             watched: &mut Option<PathBuf>| {
                if let (Some(w), Some(old)) = (watcher.as_mut(), watched.as_ref()) {
                    let _ = w.unwatch(old);
                }
                *watched = None;
                let p = Path::new(new.trim());
                if !new.trim().is_empty() && p.is_dir() {
                    if let Some(w) = watcher.as_mut() {
                        if w.watch(p, RecursiveMode::Recursive).is_ok() {
                            *watched = Some(p.to_path_buf());
                        }
                    }
                }
            };

        apply_folder(&folder, &mut watcher, &mut watched);
        run_check(
            &shared,
            &sound,
            &discord,
            &ctx,
            &folder,
            &mut initialized,
            &mut last_key,
            &mut pctx,
        );

        loop {
            let mut folder_changed = false;
            while let Ok(new) = ctrl_rx.try_recv() {
                folder = new;
                folder_changed = true;
            }
            if folder_changed {
                apply_folder(&folder, &mut watcher, &mut watched);
                initialized = false;
                last_key.clear();
                pctx = ProfileCtx::default();
            }

            let mut dirty = folder_changed;
            match ev_rx.recv_timeout(Duration::from_millis(1000)) {
                Ok(_) => {
                    dirty = true;
                    while ev_rx.try_recv().is_ok() {}
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => {}
            }

            tick = tick.wrapping_add(1);
            // Re-check on change, and every ~3s (game open/closed state).
            if dirty || tick % 3 == 0 {
                run_check(
                    &shared,
                    &sound,
                    &discord,
                    &ctx,
                    &folder,
                    &mut initialized,
                    &mut last_key,
                    &mut pctx,
                );
            }
        }
    });
}

#[allow(clippy::too_many_arguments)]
fn run_check(
    shared: &Arc<Mutex<Shared>>,
    sound: &Arc<AtomicBool>,
    discord: &Arc<Mutex<DiscordConfig>>,
    ctx: &egui::Context,
    folder: &str,
    initialized: &mut bool,
    last_key: &mut String,
    pctx: &mut ProfileCtx,
) {
    let ev = evaluate(folder, initialized, last_key, pctx);

    // Capture triggers before ev is moved into shared state.
    let play_sound = ev.is_new_same; // sound only on a live SAME RAID
    let discord_msg = ev.discord_msg.clone(); // Discord on every newly-found raid

    {
        let mut s = shared.lock().unwrap();
        s.monitoring = ev.monitoring;
        s.game_running = ev.game_running;
        s.in_raid = ev.in_raid;
        s.status = ev.status;
        s.headline = ev.headline;
        s.note = ev.note;
        s.current = ev.current;
        s.previous = ev.previous;
        s.history = ev.history;
        s.checked = true;
    }
    ctx.request_repaint();

    if play_sound && sound.load(Ordering::Relaxed) {
        play_alert();
    }
    if let Some(msg) = discord_msg {
        let cfg = discord.lock().unwrap().clone();
        if cfg.enabled && cfg.is_configured() {
            thread::spawn(move || {
                let _ = discord_send(&cfg, &msg);
            });
        }
    }
}

struct Eval {
    monitoring: bool,
    game_running: bool,
    in_raid: bool,
    status: Status,
    headline: String,
    note: String,
    current: Option<RaidView>,
    previous: Option<RaidView>,
    history: Vec<RaidView>,
    is_new_same: bool,
    discord_msg: Option<String>,
}

impl Eval {
    fn simple(monitoring: bool, status: Status, headline: &str, note: &str) -> Self {
        Eval {
            monitoring,
            game_running: is_game_running(),
            in_raid: false,
            status,
            headline: headline.into(),
            note: note.into(),
            current: None,
            previous: None,
            history: Vec::new(),
            is_new_same: false,
            discord_msg: None,
        }
    }
}

fn evaluate(
    folder: &str,
    initialized: &mut bool,
    last_key: &mut String,
    pctx: &mut ProfileCtx,
) -> Eval {
    let root = folder.trim();
    if root.is_empty() {
        return Eval::simple(
            false,
            Status::Idle,
            msg("Waiting\u{2026}"),
            msg("Choose your Tarkov Logs folder above to start."),
        );
    }
    let root = Path::new(root);
    if !root.is_dir() {
        return Eval::simple(
            false,
            Status::Info,
            msg("INVALID FOLDER"),
            msg("This path is not a folder."),
        );
    }

    let subs = subfolders_by_mtime_desc(root);
    if subs.is_empty() {
        return Eval::simple(
            true,
            Status::Info,
            msg("MONITORING"),
            msg("No session folder yet. Start the game."),
        );
    }

    // Resolve local player identity once (cached to disk).
    if !pctx.resolved {
        *pctx = resolve_profile(&subs);
    }

    let recent = recent_raids(&subs, 10);

    if recent.is_empty() {
        *initialized = true;
        last_key.clear();
        let note = if find_application_log(&subs[0]).is_none() {
            msg("No application log yet in this session.")
        } else {
            msg("No raid detected yet.")
        };
        return Eval::simple(true, Status::Info, msg("MONITORING"), note);
    }

    let history: Vec<RaidView> = recent.iter().map(|r| build_view(r, pctx)).collect();
    let game_running = is_game_running();

    // Ground truth for the actual raid server comes from the network-connection
    // log of the latest session; profiles (PMC/SCAV) come from the application
    // log, matched by timestamp.
    let latest = &subs[0];
    let app_latest: Vec<Raid> = find_application_log(latest)
        .and_then(|p| parse_raids(&p).ok())
        .unwrap_or_default();
    let (conns, connected) = parse_connections(latest);
    let in_raid = connected && !conns.is_empty();

    // Build a display view + side (PMC/SCAV) for a connection.
    let view_for = |c: &Conn| -> (RaidView, &'static str) {
        match match_raid(&app_latest, c) {
            Some(r) => {
                let mut v = build_view(r, pctx);
                v.ip = c.addr.clone(); // authoritative server address
                (v, profile_side(r, pctx))
            }
            None => (conn_view(c), ""),
        }
    };

    // Baseline for the sound: keyed on the current connection (or last match).
    let new_key = match conns.last() {
        Some(c) => format!("{}|{}", c.ts, c.addr),
        None => recent.first().map(|r| r.key()).unwrap_or_default(),
    };
    let key_changed = new_key != *last_key;
    let was_initialized = *initialized;
    *last_key = new_key;
    *initialized = true;

    // No connection this session yet -> menu, show the last match from history.
    if conns.is_empty() {
        let cur_view = recent.first().map(|r| build_view(r, pctx));
        return Eval {
            monitoring: true,
            game_running,
            in_raid,
            status: Status::Idle,
            headline: msg("IN MENU").into(),
            note: msg("Not in a raid. Waiting for the next one.").into(),
            current: cur_view,
            previous: None,
            history,
            is_new_same: false,
            discord_msg: None,
        };
    }

    // Current (or last) connection + the one before it.
    let cur = conns.last().unwrap();
    let (cur_view, cur_side) = view_for(cur);
    let prev = if conns.len() >= 2 {
        Some(&conns[conns.len() - 2])
    } else {
        None
    };
    let (prev_view, prev_side) = match prev {
        Some(p) => {
            let (v, s) = view_for(p);
            (Some(v), s)
        }
        None => (None, ""),
    };

    // A raid we just connected to this tick (live).
    let new_raid_live = in_raid && was_initialized && key_changed;
    let pmc_to_scav = cur_side == "SCAV" && prev_side == "PMC";
    let same = pmc_to_scav && prev.map_or(false, |p| p.addr == cur.addr);

    // Discord message on every newly-found raid (PMC or SCAV; SCAV also says
    // Same/Different when the previous match was PMC).
    let discord_msg = if new_raid_live {
        // Bold headline, English, no emoji.
        let head = if cur_side == "PMC" {
            "Raid found: PMC"
        } else if cur_side == "SCAV" {
            if pmc_to_scav {
                if same {
                    "SAME RAID: SCAV in your previous PMC raid"
                } else {
                    "Raid found: SCAV (different raid)"
                }
            } else {
                "Raid found: SCAV"
            }
        } else {
            "Raid found"
        };
        let mode = if cur_view.mode_tag.is_empty() {
            cur_view.mode.clone()
        } else {
            cur_view.mode_tag.clone()
        };
        Some(format!(
            "**{}**\n**Server:** {}\n**Map:** {}\n**Mode:** {}\n**Time:** {}",
            head, cur_view.ip, cur_view.location, mode, cur_view.time
        ))
    } else {
        None
    };

    // Verdict on a PMC -> SCAV pair (display). Sound only fires live.
    if pmc_to_scav {
        let is_new_same = same && in_raid && was_initialized && key_changed;
        let (status, headline) = if same {
            (Status::Same, msg("SAME RAID"))
        } else {
            (Status::Different, msg("DIFFERENT RAID"))
        };
        let note = match (same, in_raid) {
            (true, true) => msg("You entered the same raid as your previous PMC match."),
            (false, true) => msg("Different raid from your previous PMC match."),
            (true, false) => msg("Your last SCAV was in the same raid as your previous PMC match."),
            (false, false) => msg("Your last SCAV was in a different raid from your previous PMC match."),
        };
        return Eval {
            monitoring: true,
            game_running,
            in_raid,
            status,
            headline: headline.into(),
            note: note.into(),
            current: Some(cur_view),
            previous: prev_view,
            history,
            is_new_same,
            discord_msg,
        };
    }

    // No PMC -> SCAV pair: plain in-raid / menu state.
    let (status, headline, note) = if in_raid {
        (
            Status::Info,
            msg("IN RAID"),
            msg("The same-raid check runs when you enter as SCAV."),
        )
    } else {
        (
            Status::Idle,
            msg("IN MENU"),
            msg("Not in a raid. Waiting for the next one."),
        )
    };
    Eval {
        monitoring: true,
        game_running,
        in_raid,
        status,
        headline: headline.into(),
        note: note.into(),
        current: Some(cur_view),
        previous: None,
        history,
        is_new_same: false,
        discord_msg,
    }
}

// ---- Profile resolution ----

/// Resolve PMC profile ids (selected at login, one per game mode) and each
/// PMC's nickname. Results are cached to disk so a nickname stays known even
/// after the log that contained it is rotated/deleted.
fn resolve_profile(subs: &[PathBuf]) -> ProfileCtx {
    // Start from the on-disk cache (previously discovered ids/nicks).
    let (mut pmc_ids, mut nick_by_id) = load_profiles_cache();

    // Every mode's PMC is logged as a "SelectedProfile" at login. Scan all sessions
    // (application logs are small).
    for folder in subs {
        if let Some(applog) = find_application_log(folder) {
            if let Ok(bytes) = fs::read(&applog) {
                let text = String::from_utf8_lossy(&bytes);
                for line in text.lines() {
                    if line.contains("SelectedProfile") {
                        if let Some(id) = value_after(line, "ProfileId:") {
                            pmc_ids.insert(id);
                        }
                    }
                }
            }
        }
    }

    // Fill any missing nickname from profile/dogtag JSON (bounded to recent sessions;
    // once found it is cached forever).
    let need_nick = pmc_ids.iter().any(|id| !nick_by_id.contains_key(id));
    if need_nick {
        'scan: for folder in subs.iter().take(40) {
            if let Ok(rd) = fs::read_dir(folder) {
                for e in rd.flatten() {
                    let p = e.path();
                    let name = p
                        .file_name()
                        .map(|s| s.to_string_lossy().to_lowercase())
                        .unwrap_or_default();
                    if !name.ends_with(".log") {
                        continue;
                    }
                    // Profile JSON only appears in these logs; skip the huge Unity log.
                    if !(name.contains("backend")
                        || name.contains("application")
                        || name.contains("push-notifications"))
                    {
                        continue;
                    }
                    if let Ok(bytes) = fs::read(&p) {
                        let text = String::from_utf8_lossy(&bytes);
                        for id in &pmc_ids {
                            if nick_by_id.contains_key(id) {
                                continue;
                            }
                            let needle = format!("\"ProfileId\":\"{}\",\"Nickname\":\"", id);
                            if let Some(pos) = text.find(&needle) {
                                let rest = &text[pos + needle.len()..];
                                if let Some(end) = rest.find('"') {
                                    nick_by_id.insert(id.clone(), rest[..end].to_string());
                                }
                            }
                        }
                    }
                    if pmc_ids.iter().all(|id| nick_by_id.contains_key(id)) {
                        break 'scan;
                    }
                }
            }
        }
    }

    save_profiles_cache(&pmc_ids, &nick_by_id);

    ProfileCtx {
        pmc_ids,
        nick_by_id,
        resolved: true,
    }
}

fn profiles_cache_path() -> PathBuf {
    let base = std::env::var("APPDATA").unwrap_or_else(|_| ".".into());
    let dir = Path::new(&base).join("Raid IP Monitor");
    let _ = fs::create_dir_all(&dir);
    dir.join("profiles.txt")
}

/// Loads cached "pmcid=nick" lines (nick may be empty).
fn load_profiles_cache() -> (HashSet<String>, HashMap<String, String>) {
    let mut ids = HashSet::new();
    let mut nicks = HashMap::new();
    if let Ok(text) = fs::read_to_string(profiles_cache_path()) {
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() {
                continue;
            }
            let (id, nick) = match line.split_once('=') {
                Some((a, b)) => (a.trim().to_string(), b.trim().to_string()),
                None => (line.to_string(), String::new()),
            };
            if !id.is_empty() {
                ids.insert(id.clone());
                if !nick.is_empty() {
                    nicks.insert(id, nick);
                }
            }
        }
    }
    (ids, nicks)
}

fn save_profiles_cache(ids: &HashSet<String>, nicks: &HashMap<String, String>) {
    let mut out = String::new();
    for id in ids {
        let nick = nicks.get(id).cloned().unwrap_or_default();
        out.push_str(&format!("{}={}\n", id, nick));
    }
    let _ = fs::write(profiles_cache_path(), out);
}

/// Value after `key` up to the next whitespace (for "ProfileId:xxxx AccountId:yyy").
fn value_after(line: &str, key: &str) -> Option<String> {
    let start = line.find(key)? + key.len();
    let rest = &line[start..];
    let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
    let v = rest[..end].trim();
    if v.is_empty() {
        None
    } else {
        Some(v.to_string())
    }
}

// ---- Log parsing helpers ----

fn subfolders_by_mtime_desc(root: &Path) -> Vec<PathBuf> {
    let mut v: Vec<(std::time::SystemTime, PathBuf)> = Vec::new();
    if let Ok(rd) = fs::read_dir(root) {
        for entry in rd.flatten() {
            let path = entry.path();
            if path.is_dir() {
                let mtime = entry
                    .metadata()
                    .and_then(|m| m.modified())
                    .unwrap_or(std::time::UNIX_EPOCH);
                v.push((mtime, path));
            }
        }
    }
    v.sort_by(|a, b| b.0.cmp(&a.0));
    v.into_iter().map(|(_, p)| p).collect()
}

fn recent_raids(folders_newest_first: &[PathBuf], want: usize) -> Vec<Raid> {
    let mut acc: Vec<Raid> = Vec::new();
    for folder in folders_newest_first {
        let log = match find_application_log(folder) {
            Some(l) => l,
            None => continue,
        };
        if let Ok(mut rs) = parse_raids(&log) {
            rs.reverse();
            for r in rs {
                acc.push(r);
                if acc.len() >= want {
                    return acc;
                }
            }
        }
    }
    acc
}

fn find_network_connection_log(folder: &Path) -> Option<PathBuf> {
    let mut candidates: Vec<PathBuf> = Vec::new();
    for entry in fs::read_dir(folder).ok()?.flatten() {
        let path = entry.path();
        if path.is_file() {
            let name = path.file_name()?.to_string_lossy().to_lowercase();
            if name.contains("network-connection") && name.ends_with(".log") {
                candidates.push(path);
            }
        }
    }
    candidates.sort();
    candidates.into_iter().next()
}

/// Are we currently connected to a raid server (in a raid) in this session?
/// One actual game-server connection (from network-connection log).
#[derive(Clone)]
struct Conn {
    ts: String,
    addr: String, // ip:port  (the real raid instance)
}

/// Parse the real game-server connections (chronological) and whether we are
/// currently connected (in a raid). This is the ground truth for the raid IP.
fn parse_connections(folder: &Path) -> (Vec<Conn>, bool) {
    let log = match find_network_connection_log(folder) {
        Some(l) => l,
        None => return (Vec::new(), false),
    };
    let bytes = fs::read(&log).unwrap_or_default();
    let text = String::from_utf8_lossy(&bytes);
    let mut conns: Vec<Conn> = Vec::new();
    let mut connected = false;
    for line in text.lines() {
        let msg = line.rsplit('|').next().unwrap_or("").trim();
        if let Some(rest) = msg.strip_prefix("Connect (address: ") {
            if let Some(addr) = rest.strip_suffix(')') {
                let addr = addr.trim().to_string();
                let ts = line.split('|').next().unwrap_or("").trim().to_string();
                // A new raid = a Connect while not currently connected. A Connect
                // while already connected is just a reconnect burst -> skip it.
                // (Re-entering the SAME server after a Disconnect IS a new raid.)
                if !connected {
                    conns.push(Conn { ts, addr });
                }
                connected = true;
            }
        } else if msg.starts_with("Disconnect (address:")
            || msg.starts_with("Enter to the 'Disconnected' state")
            || msg.starts_with("Thread was being aborted")
        {
            connected = false;
        } else if msg.starts_with("Enter to the 'Connected' state") {
            connected = true;
        }
    }
    (conns, connected)
}

/// Timestamp "YYYY-MM-DD HH:MM:SS.mmm" -> comparable YYYYMMDDHHMMSS integer.
fn ts_key(ts: &str) -> i64 {
    let digits: String = ts.chars().filter(|c| c.is_ascii_digit()).take(14).collect();
    digits.parse().unwrap_or(0)
}

/// Match a connection to the application-log raid at (nearly) the same time,
/// to learn its profile (PMC/SCAV). App TRACE and the connect share a timestamp.
fn match_raid<'a>(app: &'a [Raid], c: &Conn) -> Option<&'a Raid> {
    let target = ts_key(&c.ts);
    // Prefer a raid with the same address; otherwise nearest time.
    let same_addr = app
        .iter()
        .filter(|r| r.addr == c.addr)
        .min_by_key(|r| (ts_key(&r.ts) - target).abs());
    if same_addr.is_some() {
        return same_addr;
    }
    app.iter().min_by_key(|r| (ts_key(&r.ts) - target).abs())
}

/// Minimal view when no application raid could be matched to a connection.
fn conn_view(c: &Conn) -> RaidView {
    RaidView {
        time: fmt_time(&c.ts),
        ip: c.addr.clone(),
        location: "-".into(),
        mode: "-".into(),
        profile: "-".into(),
        mode_tag: String::new(),
        side: String::new(),
    }
}

fn find_application_log(folder: &Path) -> Option<PathBuf> {
    let mut candidates: Vec<PathBuf> = Vec::new();
    for entry in fs::read_dir(folder).ok()?.flatten() {
        let path = entry.path();
        if path.is_file() {
            let name = path.file_name()?.to_string_lossy().to_lowercase();
            if name.contains("application") && name.ends_with(".log") {
                candidates.push(path);
            }
        }
    }
    candidates.sort();
    candidates.into_iter().next()
}

fn field(line: &str, key: &str) -> String {
    let pat = format!("{}: ", key);
    if let Some(start) = line.find(&pat) {
        let rest = &line[start + pat.len()..];
        let end = rest
            .find(|c: char| c == ',' || c == '\'')
            .unwrap_or(rest.len());
        return rest[..end].trim().to_string();
    }
    String::new()
}

fn parse_raids(log: &Path) -> std::io::Result<Vec<Raid>> {
    let bytes = fs::read(log)?;
    let text = String::from_utf8_lossy(&bytes);
    let mut out: Vec<Raid> = Vec::new();
    let mut cur_mode = String::new();
    for line in text.lines() {
        // Track the current session mode (PvP / PvE / PvP Season).
        if let Some(pos) = line.find("Session mode: ") {
            let raw = line[pos + "Session mode: ".len()..].trim();
            cur_mode = mode_label(raw);
        }
        if !line.contains("TRACE-NetworkGameCreate") {
            continue;
        }
        let ip = field(line, "Ip");
        if ip.is_empty() {
            continue;
        }
        let port = field(line, "Port");
        let addr = if port.is_empty() {
            ip.clone()
        } else {
            format!("{}:{}", ip, port)
        };
        let raid = Raid {
            ts: line.split('|').next().unwrap_or("").trim().to_string(),
            profile_id: field(line, "Profileid"),
            addr,
            location: field(line, "Location"),
            game_mode: field(line, "GameMode"),
            sid: field(line, "Sid"),
            mode_tag: cur_mode.clone(),
        };
        if let Some(last) = out.last() {
            if last.key() == raid.key() {
                continue;
            }
        }
        out.push(raid);
    }
    Ok(out)
}

// ---- Game process detection ----

fn is_game_running() -> bool {
    process_running(GAME_EXE)
}

fn process_running(exe: &str) -> bool {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    };
    unsafe {
        let snap = match CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) {
            Ok(h) => h,
            Err(_) => return false,
        };
        let mut entry = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut found = false;
        if Process32FirstW(snap, &mut entry).is_ok() {
            loop {
                let len = entry
                    .szExeFile
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(entry.szExeFile.len());
                let name = String::from_utf16_lossy(&entry.szExeFile[..len]);
                if name.eq_ignore_ascii_case(exe) {
                    found = true;
                    break;
                }
                if Process32NextW(snap, &mut entry).is_err() {
                    break;
                }
            }
        }
        let _ = CloseHandle(snap);
        found
    }
}

// ---- Native window show/hide (reliable, via Win32) ----

/// Find this process's own top-level window (the one with a title).
fn main_hwnd() -> Option<windows::Win32::Foundation::HWND> {
    use windows::Win32::Foundation::{BOOL, HWND, LPARAM};
    use windows::Win32::System::Threading::GetCurrentProcessId;
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindowTextLengthW, GetWindowThreadProcessId,
    };
    unsafe extern "system" fn cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let data = &mut *(lparam.0 as *mut (u32, Option<HWND>));
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == data.0 && GetWindowTextLengthW(hwnd) > 0 {
            data.1 = Some(hwnd);
            return BOOL(0); // stop enumeration
        }
        BOOL(1)
    }
    unsafe {
        let mut data: (u32, Option<HWND>) = (GetCurrentProcessId(), None);
        let _ = EnumWindows(Some(cb), LPARAM(&mut data as *mut _ as isize));
        data.1
    }
}

fn window_is_visible() -> bool {
    use windows::Win32::UI::WindowsAndMessaging::IsWindowVisible;
    main_hwnd().is_some_and(|hwnd| unsafe { IsWindowVisible(hwnd) }.as_bool())
}

/// False when another copy of the app is already open. The handle is kept for
/// the life of the process on purpose: Windows frees it when we exit.
fn claim_single_instance() -> bool {
    use windows::core::w;
    use windows::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
    use windows::Win32::System::Threading::CreateMutexW;
    unsafe {
        CreateMutexW(None, false, w!("TarkovSpaceTools.SingleInstance")).is_err()
            || GetLastError() != ERROR_ALREADY_EXISTS
    }
}

fn show_running_instance() {
    use windows::core::{HSTRING, PCWSTR};
    use windows::Win32::UI::WindowsAndMessaging::{
        FindWindowW, SetForegroundWindow, ShowWindow, SW_SHOW,
    };
    let title = HSTRING::from(APP_TITLE);
    unsafe {
        if let Ok(hwnd) = FindWindowW(PCWSTR::null(), PCWSTR(title.as_ptr())) {
            let _ = ShowWindow(hwnd, SW_SHOW);
            let _ = SetForegroundWindow(hwnd);
        }
    }
}

/// Show or hide the app's own window (reliable, independent of the window title).
fn set_window_visible(show: bool) {
    use windows::Win32::UI::WindowsAndMessaging::{
        SetForegroundWindow, ShowWindow, SW_HIDE, SW_SHOW,
    };
    if let Some(hwnd) = main_hwnd() {
        unsafe {
            let _ = ShowWindow(hwnd, if show { SW_SHOW } else { SW_HIDE });
            if show {
                let _ = SetForegroundWindow(hwnd);
            }
        }
    }
}

// ---- Alert sound (native Win32 Beep) ----

fn play_alert() {
    thread::spawn(|| unsafe {
        for _ in 0..2 {
            let _ = Beep(1200, 180);
            let _ = Beep(1650, 240);
        }
    });
}

// ---- Discord notifications ----

const DISCORD_RELAY_URL: &str = "https://www.tarkov.space/api/raid-alert";
const DISCORD_INVITE_URL: &str = "https://discord.gg/7KCq97jrxA";

#[derive(Clone, Default)]
struct DiscordConfig {
    enabled: bool,
    official: bool, // use the Tarkov.space official bot (relay); only needs user id
    webhook: String,
    token: String,
    user: String,
}

impl DiscordConfig {
    fn is_configured(&self) -> bool {
        !self.user.trim().is_empty() || !self.webhook.trim().is_empty()
    }
}

fn json_escape(s: &str) -> String {
    let mut o = String::new();
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            '\r' => o.push_str("\\r"),
            '\t' => o.push_str("\\t"),
            c if (c as u32) < 0x20 => o.push_str(&format!("\\u{:04x}", c as u32)),
            c => o.push(c),
        }
    }
    o
}

fn json_first_id(text: &str) -> Option<String> {
    let p = text.find("\"id\":\"")? + 6;
    let rest = &text[p..];
    let end = rest.find('"')?;
    Some(rest[..end].to_string())
}

fn discord_post_relay(user: &str, content: &str) -> Result<(), String> {
    let body = format!(
        "{{\"userId\":\"{}\",\"message\":\"{}\"}}",
        json_escape(user.trim()),
        json_escape(content)
    );
    ureq::post(DISCORD_RELAY_URL)
        .set("Content-Type", "application/json")
        .timeout(Duration::from_secs(10))
        .send_string(&body)
        .map(|_| ())
        .map_err(|e| e.to_string())
}

fn discord_post_webhook(url: &str, content: &str) -> Result<(), String> {
    let body = format!("{{\"content\":\"{}\"}}", json_escape(content));
    ureq::post(url)
        .set("Content-Type", "application/json")
        .timeout(Duration::from_secs(10))
        .send_string(&body)
        .map(|_| ())
        .map_err(|e| e.to_string())
}

fn discord_send_dm(token: &str, user: &str, content: &str) -> Result<(), String> {
    let auth = format!("Bot {}", token);
    // 1) open a DM channel with the user
    let open = format!("{{\"recipient_id\":\"{}\"}}", json_escape(user));
    let resp = ureq::post("https://discord.com/api/v10/users/@me/channels")
        .set("Authorization", &auth)
        .set("Content-Type", "application/json")
        .timeout(Duration::from_secs(10))
        .send_string(&open)
        .map_err(|e| e.to_string())?;
    let text = resp.into_string().map_err(|e| e.to_string())?;
    let channel = json_first_id(&text).ok_or("could not open DM channel")?;
    // 2) post the message
    let body = format!("{{\"content\":\"{}\"}}", json_escape(content));
    ureq::post(&format!(
        "https://discord.com/api/v10/channels/{}/messages",
        channel
    ))
    .set("Authorization", &auth)
    .set("Content-Type", "application/json")
    .timeout(Duration::from_secs(10))
    .send_string(&body)
    .map(|_| ())
    .map_err(|e| e.to_string())
}

/// Send to whichever destinations are configured (official relay, webhook, own bot DM).
fn discord_send(cfg: &DiscordConfig, content: &str) -> Result<(), String> {
    let mut sent = false;
    let mut last_err: Option<String> = None;
    if !cfg.user.trim().is_empty() {
        match discord_post_relay(&cfg.user, content) {
            Ok(()) => sent = true,
            Err(e) => last_err = Some(e),
        }
    }
    if !cfg.webhook.trim().is_empty() {
        match discord_post_webhook(cfg.webhook.trim(), content) {
            Ok(()) => sent = true,
            Err(e) => last_err = Some(e),
        }
    }
    if !cfg.token.trim().is_empty() && !cfg.user.trim().is_empty() {
        match discord_send_dm(cfg.token.trim(), cfg.user.trim(), content) {
            Ok(()) => sent = true,
            Err(e) => last_err = Some(e),
        }
    }
    if sent {
        Ok(())
    } else {
        Err(last_err.unwrap_or_else(|| "No destination configured".into()))
    }
}

fn discord_config_path() -> PathBuf {
    let base = std::env::var("APPDATA").unwrap_or_else(|_| ".".into());
    let dir = Path::new(&base).join("Raid IP Monitor");
    let _ = fs::create_dir_all(&dir);
    dir.join("discord.txt")
}

fn load_discord() -> DiscordConfig {
    let mut c = DiscordConfig::default();
    if let Ok(text) = fs::read_to_string(discord_config_path()) {
        for line in text.lines() {
            if let Some((k, v)) = line.split_once('=') {
                let v = v.trim().to_string();
                match k.trim() {
                    "enabled" => c.enabled = v == "1" || v.eq_ignore_ascii_case("true"),
                    "official" => c.official = v == "1" || v.eq_ignore_ascii_case("true"),
                    "webhook" => c.webhook = v,
                    "token" => c.token = v,
                    "user" => c.user = v,
                    _ => {}
                }
            }
        }
    }
    c
}

fn save_discord(c: &DiscordConfig) {
    let out = format!(
        "enabled={}\nofficial={}\nwebhook={}\ntoken={}\nuser={}\n",
        if c.enabled { 1 } else { 0 },
        if c.official { 1 } else { 0 },
        c.webhook.trim(),
        c.token.trim(),
        c.user.trim(),
    );
    let _ = fs::write(discord_config_path(), out);
}

// ---- Config persistence (last used folder) ----

fn config_path() -> PathBuf {
    let base = std::env::var("APPDATA").unwrap_or_else(|_| ".".into());
    let dir = Path::new(&base).join("Raid IP Monitor");
    let _ = fs::create_dir_all(&dir);
    dir.join("config.txt")
}

fn load_config() -> String {
    let new = config_path();
    if let Ok(s) = fs::read_to_string(&new) {
        return s.trim().to_string();
    }
    let base = std::env::var("APPDATA").unwrap_or_else(|_| ".".into());
    for old in ["Raid IP Monitor", "RaidRadar"] {
        let p = Path::new(&base).join(old).join("config.txt");
        if let Ok(s) = fs::read_to_string(&p) {
            let s = s.trim().to_string();
            let _ = fs::write(&new, &s);
            return s;
        }
    }
    String::new()
}

fn save_config(folder: &str) {
    let _ = fs::write(config_path(), folder.trim());
}
