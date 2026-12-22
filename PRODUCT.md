# Dusk

**Dusk** is a lightweight Windows 11 desktop widget and system tray utility for scheduled shutdowns, idle auto-shutdown, and instant power control.

## Target User & Scene
Desktop Windows users who want a quiet, always-within-reach utility to turn off, restart, sleep, hibernate, or lock their PC after a countdown, at a specific wall-clock time, or after a period of inactivity—without opening terminal windows or digging through Task Scheduler.

## Core Features
- **Floating widget + System tray icon**: Frameless dark frosted card, draggable, pinnable always-on-top, collapsible to a compact status pill, hides to tray on close.
- **Countdown timer**: 15m / 30m / 1h / 2h presets plus custom hours & minutes.
- **Wall-clock schedule**: Exact `HH:MM` target time with automatic today/tomorrow rollover.
- **Idle auto-shutdown**: Real Windows `GetLastInputInfo` inactivity monitor with live progress bar.
- **Quick power actions**: Shutdown, Restart, Sleep, Hibernate, Lock, and Cancel (aborts both internal timers and external `shutdown.exe` schedules).
- **Safety & warnings**: Configurable pre-action warning with snooze (`+5m`), optional system chime, native toast notification, auto-reveal window, and two-step inline confirmation for immediate Shutdown/Restart.
- **Windows integration**: Optional launch at startup via `HKCU\...\Run`, persistent settings & window position in `%APPDATA%\Dusk\config.json`.

## Platform & Stack
- Tauri v2 (Rust backend + Win32 FFI via `windows-sys`)
- Vite + TypeScript + vanilla CSS (no runtime framework bloat)
