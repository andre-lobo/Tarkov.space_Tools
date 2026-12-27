//! Hot-key values, names, and the rule that decides which profile a key press means.

use super::profiles::Profile;
use windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;

// Same bits as RegisterHotKey's MOD_* (and gapa.ini).
pub const ALT: u8 = 1;
pub const CTRL: u8 = 2;
pub const SHIFT: u8 = 4;
pub const WIN: u8 = 8;

pub const VK_BACK: u8 = 0x08;
pub const VK_ESCAPE: u8 = 0x1B;
pub const VK_DELETE: u8 = 0x2E;
const VK_SHIFT: u8 = 0x10;
const VK_CONTROL: u8 = 0x11;
const VK_MENU: u8 = 0x12;
const VK_LWIN: u8 = 0x5B;
const VK_RWIN: u8 = 0x5C;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Hotkey {
    pub vk: u8,
    pub mods: u8,
}

impl std::fmt::Display for Hotkey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for (bit, name) in [(CTRL, "Ctrl"), (ALT, "Alt"), (SHIFT, "Shift"), (WIN, "Win")] {
            if self.mods & bit != 0 {
                write!(f, "{name}+")?;
            }
        }
        match self.vk {
            vk @ (0x30..=0x39 | 0x41..=0x5A) => write!(f, "{}", vk as char),
            vk @ 0x60..=0x69 => write!(f, "Num {}", vk - 0x60),
            vk @ 0x70..=0x87 => write!(f, "F{}", vk - 0x6F),
            0x08 => write!(f, "Backspace"),
            0x09 => write!(f, "Tab"),
            0x0D => write!(f, "Enter"),
            0x13 => write!(f, "Pause"),
            0x14 => write!(f, "Caps Lock"),
            0x20 => write!(f, "Space"),
            0x21 => write!(f, "Page Up"),
            0x22 => write!(f, "Page Down"),
            0x23 => write!(f, "End"),
            0x24 => write!(f, "Home"),
            0x25 => write!(f, "Left"),
            0x26 => write!(f, "Up"),
            0x27 => write!(f, "Right"),
            0x28 => write!(f, "Down"),
            0x2C => write!(f, "Print Screen"),
            0x2D => write!(f, "Insert"),
            0x2E => write!(f, "Delete"),
            0x6A => write!(f, "Num *"),
            0x6B => write!(f, "Num +"),
            0x6D => write!(f, "Num -"),
            0x6E => write!(f, "Num ."),
            0x6F => write!(f, "Num /"),
            0x90 => write!(f, "Num Lock"),
            0x91 => write!(f, "Scroll Lock"),
            vk => write!(f, "Key {vk}"),
        }
    }
}

pub fn is_modifier(vk: u8) -> bool {
    matches!(vk, VK_SHIFT..=VK_MENU | VK_LWIN | VK_RWIN | 0xA0..=0xA5)
}

pub fn is_down(vk: u8) -> bool {
    unsafe { GetAsyncKeyState(vk as i32) < 0 }
}

pub fn held_modifiers() -> u8 {
    [
        (VK_MENU, ALT),
        (VK_CONTROL, CTRL),
        (VK_SHIFT, SHIFT),
        (VK_LWIN, WIN),
        (VK_RWIN, WIN),
    ]
    .iter()
    .filter(|(vk, _)| is_down(*vk))
    .fold(0, |mods, (_, bit)| mods | bit)
}

/// Which profile does pressing `vk` with `held` modifiers mean?
///
/// An exact match wins. Otherwise extra Shift / Ctrl are ignored, because in a
/// raid you are often sprinting or crouching while you hit the key. Alt and Win
/// are not ignored: those are combos of other programs (e.g. NVIDIA's Alt+F9).
pub fn resolve(vk: u8, held: u8, profiles: &[Profile]) -> Option<&Profile> {
    let same_key = || {
        profiles
            .iter()
            .filter_map(|p| p.hotkey.filter(|h| h.vk == vk).map(|h| (h.mods, p)))
    };
    if let Some((_, p)) = same_key().find(|(mods, _)| *mods == held) {
        return Some(p);
    }
    same_key()
        .filter(|(mods, _)| held & mods == *mods && (held & !mods) & (ALT | WIN) == 0)
        .max_by_key(|(mods, _)| mods.count_ones())
        .map(|(_, p)| p)
}

#[cfg(test)]
mod tests {
    use super::super::gamma::Settings;
    use super::*;

    const F9: u8 = 0x78;

    fn profile(name: &str, vk: u8, mods: u8) -> Profile {
        Profile {
            name: name.into(),
            settings: Settings::default(),
            hotkey: Some(Hotkey { vk, mods }),
        }
    }

    #[test]
    fn works_while_sprinting_or_crouching() {
        let p = [profile("a", F9, 0)];
        for held in [0, SHIFT, CTRL, SHIFT | CTRL] {
            assert_eq!(resolve(F9, held, &p).unwrap().name, "a");
        }
    }

    #[test]
    fn leaves_other_programs_combos_alone() {
        let p = [profile("a", F9, 0)];
        assert!(resolve(F9, ALT, &p).is_none());
        assert!(resolve(F9, WIN | SHIFT, &p).is_none());
        assert!(resolve(F9 + 1, 0, &p).is_none());
    }

    #[test]
    fn the_exact_combination_wins() {
        let p = [profile("plain", F9, 0), profile("shift", F9, SHIFT)];
        assert_eq!(resolve(F9, 0, &p).unwrap().name, "plain");
        assert_eq!(resolve(F9, SHIFT, &p).unwrap().name, "shift");
        assert_eq!(resolve(F9, SHIFT | CTRL, &p).unwrap().name, "shift");
        assert_eq!(resolve(F9, CTRL, &p).unwrap().name, "plain");
    }

    #[test]
    fn a_missing_modifier_does_not_fire() {
        assert!(resolve(F9, 0, &[profile("a", F9, CTRL)]).is_none());
        assert_eq!(
            resolve(F9, CTRL | ALT, &[profile("a", F9, CTRL | ALT)]).unwrap().name,
            "a"
        );
    }

    #[test]
    fn names() {
        assert_eq!(Hotkey { vk: 0x7B, mods: 0 }.to_string(), "F12");
        assert_eq!(
            Hotkey { vk: b'K', mods: CTRL | SHIFT }.to_string(),
            "Ctrl+Shift+K"
        );
        assert_eq!(Hotkey { vk: 0x63, mods: ALT }.to_string(), "Alt+Num 3");
    }
}
