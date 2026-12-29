//! Pictures of the app for the website and the README, with sample data:
//!
//!     cargo run --features shots -- <folder>
//!
//! It never reads the logs or the settings, registers no hot-key and does not
//! touch the monitor colors, so it is safe to run while playing.

use super::*;

const SCALE: f32 = 2.0;
/// Frames drawn before each picture, so layout and fonts settle.
const SETTLE: u32 = 12;
const LANGS: [(Lang, &str); 2] = [(Lang::En, "en"), (Lang::Pt, "pt")];

struct Shot {
    file: &'static str,
    prepare: fn(&mut RaidRadar),
}

const SHOTS: [Shot; 6] = [
    Shot {
        file: "raid-vision",
        prepare: |app| {
            app.tab = Tab::RaidVision;
            app.edit_folder = false;
            app.folder = r"C:\Battlestate Games\Escape from Tarkov\Logs".into();
            app.prev_folder = app.folder.clone();
        },
    },
    Shot {
        file: "raid-monitor-same",
        prepare: |app| {
            app.tab = Tab::RaidMonitor;
            verdict(app, true);
        },
    },
    Shot {
        file: "raid-monitor-different",
        prepare: |app| verdict(app, false),
    },
    Shot {
        file: "raid-monitor-history",
        prepare: |app| {
            verdict(app, true);
            app.show_history = true;
        },
    },
    Shot {
        file: "discord",
        prepare: |app| {
            app.show_history = false;
            app.show_discord = true;
        },
    },
    Shot {
        file: "raid-monitor-setup",
        prepare: |app| {
            app.show_discord = false;
            app.folder.clear();
            app.prev_folder.clear();
            *app.shared.lock().unwrap() = Shared {
                checked: true,
                headline: msg("Waiting\u{2026}").into(),
                note: msg("Choose your Tarkov Logs folder above to start.").into(),
                ..Default::default()
            };
        },
    },
];

pub fn run() -> eframe::Result<()> {
    let folder = PathBuf::from(std::env::args().nth(1).unwrap_or_else(|| ".".into()));
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([660.0 * SCALE, 760.0 * SCALE])
            .with_clamp_size_to_monitor_size(false)
            .with_decorations(false)
            .with_title(APP_TITLE),
        ..Default::default()
    };
    eframe::run_native(
        "tarkov-space-tools-shots",
        options,
        Box::new(|cc| {
            theme::install(&cc.egui_ctx);
            cc.egui_ctx.set_zoom_factor(SCALE);
            Ok(Box::new(Shots { app: sample(cc), folder, index: 0, frames: 0 }))
        }),
    )
}

struct Shots {
    app: RaidRadar,
    folder: PathBuf,
    index: usize,
    frames: u32,
}

impl eframe::App for Shots {
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        let Some((lang, suffix)) = LANGS.get(self.index / SHOTS.len()) else { return };
        let shot = &SHOTS[self.index % SHOTS.len()];
        if self.frames == 0 {
            lang::set(*lang);
            (shot.prepare)(&mut self.app);
        }
        self.app.update(ctx, frame);
        self.frames += 1;
        if self.frames == SETTLE {
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot);
        }
        let picture = ctx.input(|i| {
            i.raw.events.iter().find_map(|e| match e {
                egui::Event::Screenshot { image, .. } => Some(image.clone()),
                _ => None,
            })
        });
        if let Some(picture) = picture {
            let [w, h] = picture.size.map(|n| n as u32);
            let path = self.folder.join(format!("{}-{suffix}.png", shot.file));
            image::save_buffer(&path, picture.as_raw(), w, h, image::ColorType::Rgba8)
                .expect("could not save the picture");
            self.index += 1;
            self.frames = 0;
            if self.index == SHOTS.len() * LANGS.len() {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
        ctx.request_repaint();
    }
}

fn sample(cc: &eframe::CreationContext<'_>) -> RaidRadar {
    let icon = decode_png(include_bytes!("../assets/icon_128.png")).map(|(rgba, w, h)| {
        let img = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &rgba);
        cc.egui_ctx.load_texture("app-icon", img, egui::TextureOptions::LINEAR)
    });
    RaidRadar {
        tab: Tab::RaidVision,
        vision: vision::Panel::sample(),
        folder: String::new(),
        prev_folder: String::new(),
        shared: Arc::default(),
        ctrl: mpsc::channel().0,
        sound: Arc::new(AtomicBool::new(true)),
        sound_ui: true,
        icon,
        show_history: false,
        edit_folder: false,
        visible: Arc::new(AtomicBool::new(true)),
        update: Arc::new(Mutex::new(update::Status::UpToDate)),
        show_discord: false,
        discord_enabled: true,
        discord_official: true,
        discord_webhook: String::new(),
        discord_token: String::new(),
        discord_user: String::new(),
        discord_shared: Arc::default(),
        discord_test: Arc::default(),
        discord_test_at: None,
    }
}

/// Addresses are from the ranges reserved for documentation.
fn raid(side: &str, ip: &str, location: &str, time: &str) -> RaidView {
    RaidView {
        time: format!("2026-12-28 {time}"),
        ip: ip.into(),
        location: location.into(),
        mode: "Deathmatch".into(),
        profile: if side == "PMC" { "YourNick (6a9f1c2e8b40d7351e0c9a12)" } else { "SCAV" }.into(),
        mode_tag: "PvP Season".into(),
        side: side.into(),
    }
}

fn verdict(app: &mut RaidRadar, same: bool) {
    let pmc = raid("PMC", "203.0.113.24:17008", "Shoreline", "21:04:11");
    let scav_ip = if same { "203.0.113.24:17008" } else { "198.51.100.73:17015" };
    let scav = raid("SCAV", scav_ip, "Shoreline", "21:19:46");
    *app.shared.lock().unwrap() = Shared {
        checked: true,
        monitoring: true,
        game_running: true,
        in_raid: true,
        status: if same { Status::Same } else { Status::Different },
        headline: if same { msg("SAME RAID") } else { "DIFFERENT RAID" }.into(),
        note: if same {
            msg("You entered the same raid as your previous PMC match.")
        } else {
            "Different raid from your previous PMC match."
        }
        .into(),
        history: vec![
            scav.clone(),
            pmc.clone(),
            raid("PMC", "198.51.100.18:17003", "Customs", "20:22:37"),
            raid("SCAV", "192.0.2.61:17011", "Woods", "19:48:02"),
            raid("PMC", "192.0.2.140:17006", "Streets of Tarkov", "19:05:20"),
            raid("PMC", "198.51.100.18:17021", "Interchange", "18:31:55"),
            raid("SCAV", "192.0.2.77:17004", "Reserve", "17:58:09"),
            raid("PMC", "203.0.113.90:17013", "Lighthouse", "17:12:44"),
        ],
        current: Some(scav),
        previous: Some(pmc),
        ..Default::default()
    };
}
