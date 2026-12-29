//! Owns the color state and the hot-keys.
//!
//! Gamma Panel ties its hot-keys to its window, and hiding that window to the
//! tray recreates it, which silently drops every hot-key. Here they belong to a
//! dedicated thread instead, so nothing the window does can affect them.
//!
//! Two sources feed the same action: RegisterHotKey, plus polling the keyboard.
//! Polling covers keys Windows will not hand out (F12 is reserved, others may be
//! taken by another program) and presses with Shift / Ctrl held.

use super::gamma::{self, Display, Outcome, Ramp, Settings};
use super::keys::{self, Hotkey};
use crate::lang::tr;
use super::profiles::{self, Contents, Profile, NORMAL};
use eframe::egui;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    RegisterHotKey, UnregisterHotKey, HOT_KEY_MODIFIERS, MOD_NOREPEAT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, PeekMessageW, MSG, PM_REMOVE, WM_HOTKEY,
};

const POLL: Duration = Duration::from_millis(15);
const KEEP_EVERY: Duration = Duration::from_secs(1);
const SCAN_EVERY: Duration = Duration::from_secs(5);
const CAPTURE_TIMEOUT: Duration = Duration::from_secs(10);
const GAPA_EXE: &str = "GapaWinForms.exe";

/// Curve we loaded in a display, and what the driver reports for it.
struct Live {
    settings: Settings,
    readback: Option<Ramp>,
}

pub struct State {
    pub profiles: Vec<Profile>,
    pub displays: Vec<Display>,
    /// Display being adjusted (`None` = all of them).
    pub target: Option<String>,
    pub keep_applied: bool,
    /// Last profile activated by click or hot-key.
    pub active: String,
    pub outcome: Option<Outcome>,
    /// Profile waiting for the user to press its new hot-key.
    pub capture: Option<String>,
    /// Profiles whose key Windows did not hand us; they rely on polling only.
    pub polled_only: HashSet<String>,
    pub gapa_running: bool,
    pub notice: Option<String>,

    path: PathBuf,
    all: Settings,
    per_display: HashMap<String, Settings>,
    live: HashMap<String, Live>,
    rebind: bool,
    closing: bool,
}

pub type Shared = Arc<Mutex<State>>;

impl State {
    fn new(path: PathBuf) -> Self {
        let mut notice = None;
        let contents = profiles::load(&path).unwrap_or_else(|e| {
            if e.kind() != std::io::ErrorKind::NotFound {
                notice = Some(tr("Could not read your profiles: {error}").replace("{error}", &e.to_string()));
            }
            Contents {
                profiles: vec![Profile {
                    name: NORMAL.into(),
                    settings: Settings::default(),
                    hotkey: None,
                }],
                target: None,
                keep_applied: true,
            }
        });
        Self {
            profiles: contents.profiles,
            displays: gamma::displays(),
            target: contents.target,
            keep_applied: contents.keep_applied,
            active: NORMAL.into(),
            outcome: None,
            capture: None,
            polled_only: HashSet::new(),
            gapa_running: false,
            notice,
            path,
            all: Settings::default(),
            per_display: HashMap::new(),
            live: HashMap::new(),
            rebind: true,
            closing: false,
        }
    }

    // ---- Colors ----

    pub fn settings(&self) -> Settings {
        match &self.target {
            Some(device) => self.per_display.get(device).copied().unwrap_or_default(),
            None => self.all,
        }
    }

    /// Changes the selected display(s) and shows it right away.
    pub fn set(&mut self, settings: Settings) {
        let devices: Vec<String> = match &self.target {
            Some(device) => vec![device.clone()],
            None => {
                self.all = settings;
                self.displays.iter().map(|d| d.device.clone()).collect()
            }
        };
        let mut worst = Outcome::Applied;
        for device in devices {
            self.per_display.insert(device.clone(), settings);
            match self.load_curve(&device, settings) {
                Outcome::Rejected => worst = Outcome::Rejected,
                Outcome::Limited if worst == Outcome::Applied => worst = Outcome::Limited,
                _ => {}
            }
        }
        self.outcome = Some(worst);
    }

    fn load_curve(&mut self, device: &str, settings: Settings) -> Outcome {
        let outcome = gamma::apply(device, &settings);
        if outcome == Outcome::Rejected {
            self.live.remove(device);
        } else {
            self.live.insert(
                device.to_string(),
                Live {
                    settings,
                    readback: gamma::read_ramp(device),
                },
            );
        }
        outcome
    }

    pub fn set_target(&mut self, target: Option<String>) {
        self.target = target;
        self.outcome = None;
        self.save();
    }

    /// Games and Windows reset the curve (alt-tab, resolution change, wake up).
    fn reapply_if_reset(&mut self) {
        let lost: Vec<(String, Settings)> = self
            .live
            .iter()
            .filter(|(device, live)| {
                let now = gamma::read_ramp(device);
                now.is_some() && now != live.readback
            })
            .map(|(device, live)| (device.clone(), live.settings))
            .collect();
        for (device, settings) in lost {
            self.load_curve(&device, settings);
        }
    }

    fn refresh_displays(&mut self, found: Vec<Display>) {
        if found == self.displays {
            return;
        }
        let new: Vec<String> = found
            .iter()
            .filter(|d| !self.displays.iter().any(|old| old.device == d.device))
            .map(|d| d.device.clone())
            .collect();
        self.live
            .retain(|device, _| found.iter().any(|d| d.device == *device));
        self.displays = found;
        if self.target.is_none() && self.all != Settings::default() {
            for device in new {
                self.per_display.insert(device.clone(), self.all);
                self.load_curve(&device, self.all);
            }
        }
    }

    // ---- Profiles ----

    pub fn profile(&self, name: &str) -> Option<&Profile> {
        self.profiles.iter().find(|p| p.name == name)
    }

    pub fn activate(&mut self, name: &str) {
        if let Some(settings) = self.profile(name).map(|p| p.settings) {
            self.active = name.to_string();
            self.set(settings);
        }
    }

    /// Stores the current sliders in the active profile.
    pub fn save_changes(&mut self) {
        let settings = self.settings();
        if let Some(p) = self.profiles.iter_mut().find(|p| p.name == self.active) {
            p.settings = settings;
        }
        self.save();
    }

    /// New profile from the current sliders, with a free name. Returns the name.
    pub fn create(&mut self) -> String {
        let name = (1..)
            .map(|n| tr("New preset {n}").replace("{n}", &n.to_string()))
            .find(|name| self.profile(name).is_none())
            .unwrap_or_default();
        self.profiles.push(Profile {
            name: name.clone(),
            settings: self.settings(),
            hotkey: None,
        });
        profiles::sort(&mut self.profiles);
        self.active = name.clone();
        self.save();
        name
    }

    /// Renames a profile, keeping its colors and hot-key.
    pub fn rename(&mut self, old: &str, new: &str) {
        let new = profiles::clean_name(new);
        if new == old || new.is_empty() || old == NORMAL {
            return;
        }
        if self.profile(&new).is_some() {
            self.notice = Some(tr("There is already a preset called \"{name}\".").replace("{name}", &new));
            return;
        }
        if let Some(p) = self.profiles.iter_mut().find(|p| p.name == old) {
            p.name = new.clone();
        }
        if self.active == old {
            self.active = new;
        }
        profiles::sort(&mut self.profiles);
        self.notice = None;
        self.rebind = true; // hot-keys are tracked by name
        self.save();
    }

    pub fn delete(&mut self, name: &str) {
        if name == NORMAL {
            return;
        }
        self.profiles.retain(|p| p.name != name);
        if self.active == name {
            self.active = NORMAL.into();
        }
        self.rebind = true;
        self.save();
    }

    /// One key per profile: assigning a key already in use moves it.
    pub fn set_hotkey(&mut self, name: &str, hotkey: Option<Hotkey>) {
        self.notice = None;
        for p in &mut self.profiles {
            if p.name == name {
                p.hotkey = hotkey;
            } else if hotkey.is_some() && p.hotkey == hotkey {
                self.notice = Some(
                    tr("{key} was moved here from \"{name}\".")
                        .replace("{key}", &hotkey.unwrap().to_string())
                        .replace("{name}", &p.name),
                );
                p.hotkey = None;
            }
        }
        self.rebind = true;
        self.save();
    }

    /// Adds the profiles of a gapa.ini, replacing the ones with the same name.
    pub fn import(&mut self, path: &std::path::Path) {
        let imported = match profiles::load(path) {
            Ok(c) => c.profiles,
            Err(e) => {
                self.notice = Some(tr("Could not read that file: {error}").replace("{error}", &e.to_string()));
                return;
            }
        };
        let is_blank = |p: &Profile| {
            p.name == NORMAL && p.hotkey.is_none() && p.settings == Settings::default()
        };
        if imported.iter().all(is_blank) {
            self.notice = Some(tr("No color presets found in that file.").into());
            return;
        }
        let count = imported.len();
        let replaces_active = imported.iter().any(|p| p.name == self.active);
        for new in imported {
            self.profiles.retain(|p| p.name != new.name);
            for p in &mut self.profiles {
                if new.hotkey.is_some() && p.hotkey == new.hotkey {
                    p.hotkey = None;
                }
            }
            self.profiles.push(new);
        }
        profiles::sort(&mut self.profiles);
        self.rebind = true;
        if replaces_active {
            let active = self.active.clone();
            self.activate(&active);
        }
        self.notice = Some(tr("Imported {n} presets.").replace("{n}", &count.to_string()));
        self.save();
    }

    pub fn save(&mut self) {
        let contents = Contents {
            profiles: self.profiles.clone(),
            target: self.target.clone(),
            keep_applied: self.keep_applied,
        };
        if let Err(e) = profiles::save(&self.path, &contents) {
            self.notice = Some(tr("Could not save your profiles: {error}").replace("{error}", &e.to_string()));
        }
    }

    /// Puts every display we changed back to neutral. Call right before exiting.
    pub fn shutdown(&mut self) {
        self.closing = true;
        let changed: Vec<String> = self
            .live
            .iter()
            .filter(|(_, live)| live.settings != Settings::default())
            .map(|(device, _)| device.clone())
            .collect();
        for device in changed {
            gamma::apply(&device, &Settings::default());
        }
        self.live.clear();
    }
}

/// Presets for the pictures of the app. Nothing is saved or applied: the engine
/// thread is never started and the file does not exist.
#[cfg(feature = "shots")]
pub fn sample() -> Shared {
    let mut state = State::new(PathBuf::from("no-such-file.ini"));
    let preset = |name: &str, vk, gamma, brightness, contrast| Profile {
        name: name.into(),
        settings: [gamma::Channel { gamma, brightness, contrast }; 3],
        hotkey: Some(Hotkey { vk, mods: 0 }),
    };
    state.profiles = vec![
        preset(NORMAL, 0x74, 1.0, 0.0, 1.0),
        preset("Customs", 0x75, 1.35, 0.02, 1.05),
        preset("Factory night", 0x76, 2.1, 0.06, 1.1),
        preset("Interchange", 0x77, 1.7, 0.04, 1.1),
        preset("Night raid", 0x78, 1.9, 0.05, 1.12),
    ];
    state.displays = vec![Display { device: "sample".into(), label: "Display 1".into() }];
    state.active = "Night raid".into();
    state.all = state.profiles[4].settings;
    state.outcome = Some(Outcome::Applied);
    Arc::new(Mutex::new(state))
}

pub fn start(ctx: egui::Context) -> Shared {
    let state = Arc::new(Mutex::new(State::new(profiles::path())));
    let shared = state.clone();
    thread::spawn(move || run(&ctx, &shared));
    state
}

fn run(ctx: &egui::Context, shared: &Shared) {
    // Registered hot-keys, by id. They belong to this thread, not to a window.
    let mut registered: HashMap<i32, String> = HashMap::new();
    let mut down: HashSet<u8> = HashSet::new();
    let mut capturing: Option<Instant> = None;
    let mut next_keep = Instant::now();
    let mut next_scan = Instant::now();

    loop {
        thread::sleep(POLL);

        // Slow Win32 queries stay outside the lock.
        let scan = (Instant::now() >= next_scan).then(|| {
            next_scan = Instant::now() + SCAN_EVERY;
            (gamma::displays(), crate::process_running(GAPA_EXE))
        });

        let mut state = shared.lock().unwrap();
        if state.closing {
            return;
        }
        if let Some((displays, gapa)) = scan {
            state.refresh_displays(displays);
            if state.gapa_running && !gapa {
                state.rebind = true; // its keys are free again
            }
            state.gapa_running = gapa;
        }

        // Waiting for a new hot-key: release ours so any key can be chosen.
        if state.capture.is_some() {
            let started = *capturing.get_or_insert_with(|| {
                unregister_all(&mut registered);
                down = (1..=254).filter(|vk| keys::is_down(*vk)).collect();
                Instant::now()
            });
            if capture_key(&mut state, &mut down)
                || started.elapsed() > CAPTURE_TIMEOUT
                || !our_window_is_focused()
            {
                state.capture = None;
                state.rebind = true;
                ctx.request_repaint();
            }
            continue;
        }
        capturing = None;

        if std::mem::take(&mut state.rebind) {
            unregister_all(&mut registered);
            register_all(&mut state, &mut registered);
            // A key still held from choosing it must not fire.
            down.extend(bound_keys(&state).filter(|vk| keys::is_down(*vk)));
        }

        let mut pressed: Option<String> = None;
        let mut msg = MSG::default();
        while unsafe { PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE) }.as_bool() {
            if msg.message == WM_HOTKEY {
                pressed = registered.get(&(msg.wParam.0 as i32)).cloned().or(pressed);
            }
        }
        let bound: HashSet<u8> = bound_keys(&state).collect();
        for vk in bound {
            if !keys::is_down(vk) {
                down.remove(&vk);
            } else if down.insert(vk) {
                pressed = keys::resolve(vk, keys::held_modifiers(), &state.profiles)
                    .map(|p| p.name.clone())
                    .or(pressed);
            }
        }
        if let Some(name) = pressed {
            state.activate(&name);
            ctx.request_repaint();
        }

        if Instant::now() >= next_keep {
            next_keep = Instant::now() + KEEP_EVERY;
            if state.keep_applied {
                state.reapply_if_reset();
            }
        }
    }
}

fn bound_keys(state: &State) -> impl Iterator<Item = u8> + '_ {
    state.profiles.iter().filter_map(|p| p.hotkey).map(|h| h.vk)
}

/// Handles one key press while choosing a hot-key. Returns true when finished.
fn capture_key(state: &mut State, down: &mut HashSet<u8>) -> bool {
    for vk in 8..=254u8 {
        if !keys::is_down(vk) {
            down.remove(&vk);
            continue;
        }
        if !down.insert(vk) || keys::is_modifier(vk) {
            continue;
        }
        let name = state.capture.clone().unwrap_or_default();
        match vk {
            keys::VK_ESCAPE => {}
            keys::VK_BACK | keys::VK_DELETE => state.set_hotkey(&name, None),
            _ => state.set_hotkey(
                &name,
                Some(Hotkey {
                    vk,
                    mods: keys::held_modifiers(),
                }),
            ),
        }
        return true;
    }
    false
}

fn our_window_is_focused() -> bool {
    crate::main_hwnd().is_some_and(|own| own == unsafe { GetForegroundWindow() })
}

fn unregister_all(registered: &mut HashMap<i32, String>) {
    for (id, _) in registered.drain() {
        let _ = unsafe { UnregisterHotKey(None, id) };
    }
}

fn register_all(state: &mut State, registered: &mut HashMap<i32, String>) {
    state.polled_only.clear();
    for (id, p) in (1..).zip(&state.profiles) {
        let Some(h) = p.hotkey else { continue };
        let mods = HOT_KEY_MODIFIERS(h.mods as u32) | MOD_NOREPEAT;
        if unsafe { RegisterHotKey(None, id, mods, h.vk as u32) }.is_ok() {
            registered.insert(id, p.name.clone());
        } else {
            state.polled_only.insert(p.name.clone());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const F9: Hotkey = Hotkey { vk: 0x78, mods: 0 };

    /// State saved in its own temporary file, so tests never see real presets.
    fn state(test: &str) -> State {
        let path = std::env::temp_dir().join(format!("tools-{}-{test}.ini", std::process::id()));
        let _ = std::fs::remove_file(&path);
        State::new(path)
    }

    fn names(s: &State) -> Vec<&str> {
        s.profiles.iter().map(|p| p.name.as_str()).collect()
    }

    fn reload(s: &State) -> State {
        let loaded = State::new(s.path.clone());
        let _ = std::fs::remove_file(&s.path);
        loaded
    }

    #[test]
    fn rename_keeps_colors_and_hotkey() {
        let mut s = state("rename");
        s.all[0].gamma = 2.4;
        let name = s.create();
        s.set_hotkey(&name, Some(F9));
        s.rename(&name, "  Night Woods \n");
        assert_eq!(names(&s), [NORMAL, "Night Woods"]);
        assert_eq!(s.active, "Night Woods");

        let s = reload(&s);
        let p = s.profile("Night Woods").unwrap();
        assert_eq!((p.hotkey, p.settings[0].gamma), (Some(F9), 2.4));
    }

    #[test]
    fn rename_refuses_taken_empty_and_normal() {
        let mut s = state("refuse");
        let a = s.create();
        let b = s.create();
        s.rename(&a, &b);
        assert!(s.notice.is_some());
        s.rename(&a, "   ");
        s.rename(NORMAL, "x");
        assert_eq!(names(&s), [NORMAL, "New preset 1", "New preset 2"]);
        reload(&s);
    }

    #[test]
    fn a_hotkey_belongs_to_one_preset() {
        let mut s = state("move");
        let a = s.create();
        let b = s.create();
        s.set_hotkey(&a, Some(F9));
        s.set_hotkey(&b, Some(F9));
        assert_eq!(s.profile(&a).unwrap().hotkey, None);
        assert_eq!(s.profile(&b).unwrap().hotkey, Some(F9));
        reload(&s);
    }

    #[test]
    fn import_replaces_same_name_and_moves_hotkeys() {
        let mut other = state("import-src");
        other.all[0].gamma = 2.4;
        let shared = other.create();
        other.set_hotkey(&shared, Some(F9));

        let mut s = state("import-dst");
        let same = s.create();
        let mine = s.create();
        s.set_hotkey(&mine, Some(F9));
        s.activate(&same);
        s.import(&other.path);

        assert_eq!(names(&s), [NORMAL, "New preset 1", "New preset 2"]);
        assert_eq!(s.profile(&same).unwrap().hotkey, Some(F9));
        assert_eq!(s.profile(&mine).unwrap().hotkey, None);
        assert_eq!(s.all[0].gamma, 2.4, "the open preset shows the imported colors");
        reload(&s);
        reload(&other);
    }

    #[test]
    fn import_of_an_unrelated_file_changes_nothing() {
        let mut s = state("import-bad");
        s.create();
        s.import(std::path::Path::new("Cargo.toml"));
        assert_eq!(names(&s), [NORMAL, "New preset 1"]);
        reload(&s);
    }

    #[test]
    fn normal_cannot_be_deleted() {
        let mut s = state("delete");
        let a = s.create();
        s.delete(NORMAL);
        s.delete(&a);
        assert_eq!(names(&s), [NORMAL]);
        assert_eq!(s.active, NORMAL);
        reload(&s);
    }
}
