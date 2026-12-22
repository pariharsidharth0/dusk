# Dusk

A lightweight Windows 11 desktop widget and system tray utility for shutdown timers, scheduled power actions, idle auto-shutdown, and instant power controls. Built with **Tauri v2**, **Rust**, and **TypeScript**.

## Features

- **Floating desktop widget + system tray**: Frameless dark frosted card, draggable, pinnable always-on-top, collapsible into a compact floating pill. Closing the widget hides it to the system tray without cancelling active timers.
- **Countdown timer**: Quick presets (`15m`, `30m`, `1h`, `2h`) plus custom hours & minutes.
- **Wall-clock schedule**: Set a specific 24-hour `HH:MM` target time with automatic today/tomorrow rollover and relative time preview.
- **Idle auto-shutdown**: Monitors real Windows input inactivity (`GetLastInputInfo`) with a live idle readout and threshold presets.
- **Selectable actions**: Trigger `Shutdown`, `Restart`, `Sleep`, `Hibernate`, or `Lock` from any timer mode.
- **Quick actions footer**: One-click `Sleep` / `Lock`, and two-step inline confirmation for immediate `Restart` / `Shutdown`.
- **Warning & safety**: Configurable warning window (`Off`, `30s`, `1m`, `2m`, `5m`) with optional system chime, native Windows notification, auto-reveal on top, `+5 min` snooze, and external `shutdown.exe /a` abort when cancelling.
- **System tray controls**: Live tooltip countdown, color-coded tray icon (idle / armed / warning), left-click show/hide, right-click quick presets (`15m`, `30m`, `1h`, `Cancel`, `Sleep`, `Lock`, `Quit`).
- **Windows integration**: Persistent settings and window position in `%APPDATA%\Dusk\config.json`, plus optional launch at startup via `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`.

## Development

```powershell
npm install
npm run tauri dev
```

## Production Build

```powershell
npm run tauri build
```

The standalone executable and installer are written under `src-tauri/target/release/`.
