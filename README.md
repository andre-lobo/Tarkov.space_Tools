# Tarkov.space Tools

A lightweight Windows app with two tools for **Escape from Tarkov**, one per tab.
It only reads the game's log files and sets the monitor's color curve: it does not
touch the game itself.

## Download

**[Releases: latest](https://github.com/andre-lobo/Tarkov.space_Tools/releases/latest)**

Download `TarkovSpace_Tools.exe` and run it. No install, a single file, Windows 10/11.

## Raid Monitor

"I died as PMC, then ran in as SCAV: is it the same raid?"

- Live state from the logs: `GAME CLOSED`, `IN MENU`, `IN RAID`.
- **`SAME RAID`** (green, with sound) or **`DIFFERENT RAID`** (red) when you enter as
  SCAV after a PMC raid. Compared by the server's IP **and** port.
- Last 10 matches, across game restarts, with map, mode, PMC / SCAV and time.
- Optional private Discord message for every raid found.

Click **Browse** and pick your Logs folder:

- Steam: `C:\Steam\steamapps\common\Escape from Tarkov\build\Logs`
- Standalone: `C:\Battlestate Games\Escape from Tarkov\Logs`

## Raid Vision

Monitor color presets (gamma, brightness, contrast) that you switch with hotkeys
while playing.

- Create, rename, delete and **import presets from Gapa / Gamma Panel** (`gapa.ini`).
- All colors together or red, green and blue separately, on one display or all.
- Hotkeys keep working when the app is minimized to the tray, while you hold Shift or
  Ctrl, and with keys Windows normally refuses, such as F12.
- Colors are applied again if the game or Windows resets them.
- The monitor goes back to normal when you close the app.

Windows limits how strong a color curve can be. If a preset goes past that, the closest
allowed curve is used and the app says so.

## Where settings are kept

`%APPDATA%\Raid IP Monitor\` (the folder keeps its original name so nobody loses settings).

## Build from source

Requires the Rust toolchain (MSVC).

```bash
cargo test
cargo build --release
```

The binary is `target/release/tarkov-space-tools.exe`. Every push to `main` builds on
GitHub Actions and updates the **latest** release; a `v*` tag creates a versioned one.

---

Built with Rust and [egui/eframe](https://github.com/emilk/egui).
