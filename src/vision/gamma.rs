//! Color curves (gamma / brightness / contrast) and the Win32 calls that push
//! them to a display. Nothing here touches the game: it is the same gamma ramp
//! Windows itself uses for monitor calibration.

use windows::core::{HSTRING, PCWSTR};
use windows::Win32::Graphics::Gdi::{
    CreateDCW, DeleteDC, EnumDisplayDevicesW, EnumDisplaySettingsW, DEVMODEW, DISPLAY_DEVICEW,
    DISPLAY_DEVICE_ATTACHED_TO_DESKTOP, DISPLAY_DEVICE_MIRRORING_DRIVER,
    DISPLAY_DEVICE_PRIMARY_DEVICE, ENUM_CURRENT_SETTINGS, HDC,
};
use windows::Win32::UI::ColorSystem::{GetDeviceGammaRamp, SetDeviceGammaRamp};

pub const MIN_MULT: f64 = 0.2; // gamma and contrast
pub const MAX_MULT: f64 = 4.0;
pub const MIN_BRIGHTNESS: f64 = -1.0;
pub const MAX_BRIGHTNESS: f64 = 1.0;

const LEVELS: usize = 256;

/// Windows refuses a whole ramp when any entry is more than half the range away
/// from neutral (unless the GdiIcmGammaRange registry override is set).
const WINDOWS_LIMIT: i32 = 32512;

/// 256 output levels for each of red, green and blue.
pub type Ramp = [u16; LEVELS * 3];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Channel {
    pub gamma: f64,
    pub brightness: f64,
    pub contrast: f64,
}

impl Default for Channel {
    fn default() -> Self {
        Self {
            gamma: 1.0,
            brightness: 0.0,
            contrast: 1.0,
        }
    }
}

/// Red, green, blue.
pub type Settings = [Channel; 3];

pub fn build_ramp(settings: &Settings) -> Ramp {
    let mut ramp = [0u16; LEVELS * 3];
    for (c, ch) in settings.iter().enumerate() {
        let exponent = 1.0 / ch.gamma.clamp(MIN_MULT, MAX_MULT);
        let contrast = ch.contrast.clamp(MIN_MULT, MAX_MULT);
        let brightness = ch.brightness.clamp(MIN_BRIGHTNESS, MAX_BRIGHTNESS);
        for i in 0..LEVELS {
            let v = (i as f64 / 255.0).powf(exponent);
            let v = (v - 0.5) * contrast + 0.5 + brightness;
            ramp[c * LEVELS + i] = (v.clamp(0.0, 1.0) * 65535.0).round() as u16;
        }
    }
    ramp
}

/// Closest curve to `ramp` that Windows accepts.
pub fn limit_ramp(ramp: &Ramp) -> Ramp {
    let mut out = *ramp;
    for (i, v) in out.iter_mut().enumerate() {
        let neutral = (i % LEVELS) as i32 * 257;
        *v = (*v as i32)
            .clamp(neutral - WINDOWS_LIMIT, neutral + WINDOWS_LIMIT)
            .clamp(0, 65535) as u16;
    }
    out
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Outcome {
    /// The exact curve is on screen.
    Applied,
    /// Too strong for Windows: the closest accepted curve is on screen.
    Limited,
    /// The display / driver refused it.
    Rejected,
}

/// Runs `f` with a device context for the display.
fn with_dc<T>(device: &str, f: impl FnOnce(HDC) -> T) -> Option<T> {
    let name = HSTRING::from(device);
    unsafe {
        let dc = CreateDCW(
            PCWSTR::null(),
            PCWSTR(name.as_ptr()),
            PCWSTR::null(),
            None,
        );
        if dc.is_invalid() {
            return None;
        }
        let out = f(dc);
        let _ = DeleteDC(dc);
        Some(out)
    }
}

fn set_ramp(device: &str, ramp: &Ramp) -> bool {
    with_dc(device, |dc| unsafe {
        SetDeviceGammaRamp(dc, ramp.as_ptr().cast()).as_bool()
    })
    .unwrap_or(false)
}

/// Ramp currently loaded in the display.
pub fn read_ramp(device: &str) -> Option<Ramp> {
    let mut ramp = [0u16; LEVELS * 3];
    with_dc(device, |dc| unsafe {
        GetDeviceGammaRamp(dc, ramp.as_mut_ptr().cast()).as_bool()
    })
    .filter(|ok| *ok)
    .map(|_| ramp)
}

/// Loads the curve, falling back to the closest one Windows accepts.
pub fn apply(device: &str, settings: &Settings) -> Outcome {
    let ramp = build_ramp(settings);
    if set_ramp(device, &ramp) {
        return Outcome::Applied;
    }
    let limited = limit_ramp(&ramp);
    if limited != ramp && set_ramp(device, &limited) {
        return Outcome::Limited;
    }
    Outcome::Rejected
}

#[derive(Clone, Debug, PartialEq)]
pub struct Display {
    /// Windows device name, e.g. `\\.\DISPLAY1`.
    pub device: String,
    pub label: String,
}

fn from_wide(s: &[u16]) -> String {
    let len = s.iter().position(|&c| c == 0).unwrap_or(s.len());
    String::from_utf16_lossy(&s[..len])
}

/// Displays that are part of the desktop.
pub fn displays() -> Vec<Display> {
    let new_device = || DISPLAY_DEVICEW {
        cb: std::mem::size_of::<DISPLAY_DEVICEW>() as u32,
        ..Default::default()
    };
    let mut out = Vec::new();
    for index in 0.. {
        let mut adapter = new_device();
        if !unsafe { EnumDisplayDevicesW(PCWSTR::null(), index, &mut adapter, 0) }.as_bool() {
            break;
        }
        if adapter.StateFlags & DISPLAY_DEVICE_ATTACHED_TO_DESKTOP == 0
            || adapter.StateFlags & DISPLAY_DEVICE_MIRRORING_DRIVER != 0
        {
            continue;
        }
        let device = from_wide(&adapter.DeviceName);
        let wide = HSTRING::from(device.as_str());

        let mut monitor = new_device();
        let found =
            unsafe { EnumDisplayDevicesW(PCWSTR(wide.as_ptr()), 0, &mut monitor, 0) }.as_bool();
        let mut name = from_wide(&monitor.DeviceString);
        if !found || name.trim().is_empty() {
            name = from_wide(&adapter.DeviceString);
        }

        let mut mode = DEVMODEW {
            dmSize: std::mem::size_of::<DEVMODEW>() as u16,
            ..Default::default()
        };
        let size = if unsafe {
            EnumDisplaySettingsW(PCWSTR(wide.as_ptr()), ENUM_CURRENT_SETTINGS, &mut mode)
        }
        .as_bool()
        {
            format!(" ({}x{})", mode.dmPelsWidth, mode.dmPelsHeight)
        } else {
            String::new()
        };

        let number = device.trim_start_matches(r"\\.\DISPLAY");
        let primary = if adapter.StateFlags & DISPLAY_DEVICE_PRIMARY_DEVICE != 0 {
            " \u{00b7} primary"
        } else {
            ""
        };
        out.push(Display {
            label: format!("{number}. {name}{size}{primary}"),
            device,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(gamma: f64, brightness: f64, contrast: f64) -> Settings {
        [Channel {
            gamma,
            brightness,
            contrast,
        }; 3]
    }

    #[test]
    fn neutral_settings_give_the_identity_ramp() {
        let ramp = build_ramp(&Settings::default());
        for (i, v) in ramp.iter().enumerate() {
            assert_eq!(*v as usize, (i % LEVELS) * 257);
        }
    }

    #[test]
    fn channels_are_independent() {
        let mut s = Settings::default();
        s[1].gamma = 2.0;
        let ramp = build_ramp(&s);
        let neutral = build_ramp(&Settings::default());
        assert_eq!(ramp[..256], neutral[..256]);
        assert!(ramp[256 + 100] > neutral[256 + 100]);
        assert_eq!(ramp[512..], neutral[512..]);
    }

    #[test]
    fn limited_ramp_stays_in_range_and_never_decreases() {
        for s in [all(1.6, 0.27, 1.64), all(4.0, 1.0, 4.0), all(0.2, -1.0, 4.0)] {
            let ramp = limit_ramp(&build_ramp(&s));
            for (i, v) in ramp[..256].iter().enumerate() {
                assert!((*v as i32 - i as i32 * 257).abs() <= WINDOWS_LIMIT);
            }
            assert!(ramp[..256].windows(2).all(|w| w[0] <= w[1]));
        }
    }

    #[test]
    fn accepted_ramp_is_not_altered_by_the_limit() {
        let ramp = build_ramp(&all(3.1, -0.08, 1.86));
        assert!(limit_ramp(&ramp) == ramp);
    }
}
