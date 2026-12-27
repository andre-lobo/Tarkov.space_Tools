//! Color profiles on disk. The file uses the same layout as Gamma Panel's
//! `gapa.ini`, so importing old profiles is just reading that file.

use super::gamma::{
    Channel, Settings, MAX_BRIGHTNESS, MAX_MULT, MIN_BRIGHTNESS, MIN_MULT,
};
use super::keys::Hotkey;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::{fs, io};

/// Always present; it is what "no adjustment" is called.
pub const NORMAL: &str = "Normal";

const CHANNELS: [&str; 3] = ["Red", "Green", "Blue"];

#[derive(Clone, Debug, PartialEq)]
pub struct Profile {
    pub name: String,
    pub settings: Settings,
    pub hotkey: Option<Hotkey>,
}

#[derive(Debug, PartialEq)]
pub struct Contents {
    pub profiles: Vec<Profile>,
    /// Device the profiles apply to (`None` = all displays).
    pub target: Option<String>,
    pub keep_applied: bool,
}

pub fn path() -> PathBuf {
    let base = std::env::var("APPDATA").unwrap_or_else(|_| ".".into());
    Path::new(&base)
        .join("Raid IP Monitor")
        .join("color_profiles.ini")
}

/// Normal first, then by name.
pub fn sort(profiles: &mut [Profile]) {
    profiles.sort_by_key(|p| (p.name != NORMAL, p.name.to_lowercase(), p.name.clone()));
}

pub fn load(path: &Path) -> io::Result<Contents> {
    Ok(parse(&String::from_utf8_lossy(&fs::read(path)?)))
}

/// Writes to a temporary file first, so a failed save never loses profiles.
pub fn save(path: &Path, contents: &Contents) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("ini.tmp");
    fs::write(&tmp, write(contents))?;
    fs::rename(&tmp, path)
}

fn parse(text: &str) -> Contents {
    let mut sections: Vec<(String, HashMap<String, String>)> = Vec::new();
    for line in text.trim_start_matches('\u{feff}').lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with([';', '#']) {
            continue;
        }
        if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            sections.push((name.trim().to_string(), HashMap::new()));
        } else if let (Some((k, v)), Some(section)) = (line.split_once('='), sections.last_mut()) {
            section
                .1
                .insert(k.trim().to_lowercase(), v.trim().to_string());
        }
    }

    let mut contents = Contents {
        profiles: Vec::new(),
        target: None,
        keep_applied: true,
    };
    for (section, values) in &sections {
        if section == "Tools" {
            contents.target = values.get("target").filter(|t| !t.is_empty()).cloned();
            contents.keep_applied = values.get("keepapplied").map_or(true, |v| v != "0");
            continue;
        }
        // Profiles live in numbered sections; [0] is Gamma Panel's unnamed live state.
        let name = match values.get("name") {
            Some(n) if section.parse::<u32>().is_ok() && !n.is_empty() => n.clone(),
            _ => continue,
        };
        let int = |key: String| values.get(&key.to_lowercase())?.parse::<i32>().ok();
        let mut settings = Settings::default();
        for (channel, color) in settings.iter_mut().zip(CHANNELS) {
            let percent = |field: &str| int(format!("Profile_{color}_{field}"));
            *channel = Channel {
                gamma: percent("Gamma").map_or(1.0, from_percent).clamp(MIN_MULT, MAX_MULT),
                brightness: percent("Brightness")
                    .map_or(0.0, from_percent)
                    .clamp(MIN_BRIGHTNESS, MAX_BRIGHTNESS),
                contrast: percent("Contrast")
                    .map_or(1.0, from_percent)
                    .clamp(MIN_MULT, MAX_MULT),
            };
        }
        let hotkey = int("Profile_Key".into())
            .and_then(|vk| u8::try_from(vk).ok())
            .filter(|vk| *vk > 0)
            .map(|vk| Hotkey {
                vk,
                mods: int("Profile_Modifiers".into()).unwrap_or(0) as u8 & 0xF,
            });
        let profile = Profile {
            name,
            settings,
            hotkey,
        };
        match contents.profiles.iter_mut().find(|p| p.name == profile.name) {
            Some(existing) => *existing = profile,
            None => contents.profiles.push(profile),
        }
    }

    if !contents.profiles.iter().any(|p| p.name == NORMAL) {
        contents.profiles.push(Profile {
            name: NORMAL.into(),
            settings: Settings::default(),
            hotkey: None,
        });
    }
    sort(&mut contents.profiles);
    contents
}

fn write(contents: &Contents) -> String {
    let mut out = format!("[Gamma Panel]\nCount={}\n", contents.profiles.len());
    for (i, p) in contents.profiles.iter().enumerate() {
        let (mods, vk) = p.hotkey.map_or((0, 0), |h| (h.mods, h.vk));
        out += &format!(
            "[{}]\nName={}\nProfile_Modifiers={mods}\nProfile_Key={vk}\n",
            i + 1,
            p.name
        );
        for (channel, color) in p.settings.iter().zip(CHANNELS) {
            for (field, value) in [
                ("Gamma", channel.gamma),
                ("Brightness", channel.brightness),
                ("Contrast", channel.contrast),
            ] {
                out += &format!("Profile_{color}_{field}={}\n", (value * 100.0).round() as i32);
            }
        }
    }
    out += &format!(
        "[Tools]\nTarget={}\nKeepApplied={}\n",
        contents.target.as_deref().unwrap_or(""),
        contents.keep_applied as u8
    );
    out
}

fn from_percent(v: i32) -> f64 {
    v as f64 / 100.0
}

/// Profile names go in an ini file: one line, no surrounding spaces.
pub fn clean_name(name: &str) -> String {
    name.chars()
        .filter(|c| !c.is_control())
        .collect::<String>()
        .trim()
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    // Same shape as a real gapa.ini: unnamed live state in [0], names that only
    // differ by case, a profile without hot-key.
    const GAPA: &str = "[Gamma Panel]\r\nCount=3\r\n[0]\r\nProfile_Red_Gamma=250\r\n\
        [1]\r\nName=luz\r\nProfile_Modifiers=0\r\nProfile_Key=121\r\n\
        Profile_Red_Gamma=240\r\nProfile_Red_Brightness=-8\r\nProfile_Red_Contrast=186\r\n\
        Profile_Green_Gamma=240\r\nProfile_Green_Brightness=-8\r\nProfile_Green_Contrast=186\r\n\
        Profile_Blue_Gamma=100\r\nProfile_Blue_Brightness=0\r\nProfile_Blue_Contrast=100\r\n\
        [2]\r\nName=Luz\r\nProfile_Modifiers=6\r\nProfile_Key=0\r\nProfile_Red_Gamma=9999\r\n\
        [3]\r\nName=FOG\r\nProfile_Modifiers=6\r\nProfile_Key=123\r\n";

    #[test]
    fn reads_gamma_panel_profiles() {
        let c = parse(GAPA);
        let names: Vec<_> = c.profiles.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["Normal", "FOG", "Luz", "luz"]);

        let luz = &c.profiles[3];
        assert_eq!(luz.hotkey, Some(Hotkey { vk: 121, mods: 0 }));
        assert_eq!(
            luz.settings[0],
            Channel {
                gamma: 2.4,
                brightness: -0.08,
                contrast: 1.86
            }
        );
        assert_eq!(luz.settings[2], Channel::default());

        assert_eq!(c.profiles[2].hotkey, None);
        assert_eq!(c.profiles[2].settings[0].gamma, MAX_MULT);
        assert_eq!(c.profiles[1].hotkey, Some(Hotkey { vk: 123, mods: 6 }));
        assert_eq!((c.target, c.keep_applied), (None, true));
    }

    #[test]
    fn survives_a_save_and_load() {
        let mut c = parse(GAPA);
        c.target = Some(r"\\.\DISPLAY1".into());
        c.keep_applied = false;
        assert_eq!(parse(&write(&c)), c);
    }

    #[test]
    fn empty_or_broken_file_still_has_normal() {
        for text in ["", "garbage", "[1]\nName=\nProfile_Key=x"] {
            let c = parse(text);
            assert_eq!(c.profiles.len(), 1);
            assert_eq!(c.profiles[0].name, NORMAL);
        }
    }
}
