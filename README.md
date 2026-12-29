# Tarkov.space Tools

A lightweight Windows app with two tools for **Escape from Tarkov**, one per tab, in
English and Portuguese. It only reads the log files the game writes and sets the
monitor's color curve: it does not touch the game itself.

## Download

**[Tarkov.Space Downloads](https://github.com/andre-lobo/Tarkov.Space_Downloads)** has the
latest version of every Tarkov.space app. This repository holds only the source code.

## Raid Vision

Monitor color presets (gamma, brightness, contrast) that you switch with hotkeys while
playing.

- Create, rename, delete and **import presets from Gapa / Gamma Panel** (`gapa.ini`).
- All colors together or red, green and blue separately, on one display or all.
- Hotkeys keep working when the app is minimized to the tray, while you hold Shift or
  Ctrl, and with keys Windows normally refuses, such as F12.
- Colors are applied again if the game or Windows resets them.
- The monitor goes back to normal when you close the app.

Windows limits how strong a color curve can be. If a preset goes past that, the closest
allowed curve is used and the app says so.

## Raid Monitor

Your PMC died and you went back in as SCAV. Did the SCAV join the raid your PMC was in?
Raid Monitor compares the server of both matches and tells you.

- **`SAME RAID`** (green, with sound) or **`DIFFERENT RAID`** (red), compared by the
  server's IP **and** port, with both matches side by side.
- Live state from the logs: game closed, in menu, in raid.
- Last 10 matches, across game restarts, with map, mode, PMC / SCAV and time.
- Optional private Discord message for every raid found.

Click **Browse** and pick your Logs folder:

- Steam: `C:\Steam\steamapps\common\Escape from Tarkov\build\Logs`
- Standalone: `C:\Battlestate Games\Escape from Tarkov\Logs`

## Where settings are kept

`%APPDATA%\Raid IP Monitor\` (the folder keeps its original name so nobody loses settings).

## Build from source

Requires the Rust toolchain (MSVC).

```bash
cargo test
cargo build --release
```

The build is `target/release/tarkov-space-tools.exe`. See [CLAUDE.md](CLAUDE.md) for how the
code is organized.
