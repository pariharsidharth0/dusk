# Dusk

A lightweight Windows 11 desktop widget and system tray utility for shutdown timers, scheduled power actions, idle auto-shutdown, and instant power controls. Built with **Tauri v2**, **Rust**, and **TypeScript**.

## Download

Grab the latest version from [GitHub Releases](https://github.com/pariharsidharth0/dusk/releases/latest):

- **`Dusk_<version>_x64-setup.exe`** *(recommended)* — Per-user Windows installer (no admin required). Adds a Start Menu shortcut, clean uninstall in *Windows Settings → Apps*, and installs Microsoft WebView2 automatically if missing.
- **`Dusk_<version>_x64_portable.exe`** — Standalone single-file executable. Run it directly from anywhere with no installation.

> **SmartScreen note:** Because Dusk is currently unsigned, Windows may show *"Windows protected your PC"* on first launch. Click **More info → Run anyway** to proceed.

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
npm run tauri build --bundles nsis
```

Outputs:
- Portable executable: `src-tauri/target/release/dusk.exe`
- NSIS installer: `src-tauri/target/release/bundle/nsis/Dusk_<version>_x64-setup.exe`

*(If `link.exe` is not on your `PATH`, run from a Developer PowerShell for Visual Studio or call `vcvars64.bat` first.)*

## Releasing a New Version

Releases are organized version-wise using Git tags and GitHub Releases:

1. Bump `"version"` in `package.json`, `src-tauri/tauri.conf.json`, and `src-tauri/Cargo.toml`.
2. Commit the changes to `main` and push.
3. Tag and push the release:
   ```powershell
   git tag v1.1.0
   git push origin v1.1.0
   ```
4. The GitHub Actions workflow (`.github/workflows/release.yml`) automatically builds both the NSIS installer and portable `.exe` on Windows and publishes a versioned GitHub Release.

## License

Released under the [MIT License](LICENSE).
