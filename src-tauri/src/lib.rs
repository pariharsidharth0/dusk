mod config;
mod icon;
mod models;
mod win_power;

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use chrono::{Local, NaiveTime, TimeZone};
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{
    AppHandle, Emitter, LogicalSize, Manager, PhysicalPosition, State, WindowEvent,
};
use tauri_plugin_notification::NotificationExt;

use icon::{build_tray_icon, TrayVisualState};
use models::{AppSettings, OverlayCorner, PowerAction, TimerMode, WidgetStatus, WindowPos};

const EXPANDED_W: f64 = 336.0;
const EXPANDED_H: f64 = 540.0;
const COLLAPSED_W: f64 = 286.0;
const COLLAPSED_H: f64 = 68.0;
const OVERLAY_W: f64 = 176.0;
const OVERLAY_H: f64 = 40.0;
const OVERLAY_MARGIN: f64 = 14.0;
const TRAY_ID: &str = "dusk-tray";

#[derive(Debug, Clone)]
enum ActiveJob {
    Countdown {
        action: PowerAction,
        target_ms: i64,
        total_seconds: u64,
    },
    Schedule {
        action: PowerAction,
        target_ms: i64,
        total_seconds: u64,
        label: String,
    },
    Idle {
        action: PowerAction,
        threshold_seconds: u64,
        grace_until_ms: Option<i64>,
    },
}

struct SharedState {
    settings: AppSettings,
    job: Option<ActiveJob>,
    warning_sent: bool,
    last_error: Option<String>,
    last_saved_move: Instant,
    last_tray_visual: TrayVisualState,
    last_tray_tooltip: String,
    last_overlay_visible: bool,
    last_overlay_corner: OverlayCorner,
    quitting: bool,
}

#[derive(Clone)]
struct AppState(Arc<Mutex<SharedState>>);

fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

fn format_hms(secs: u64) -> String {
    let h = secs / 3600;
    let m = (secs % 3600) / 60;
    let s = secs % 60;
    if h > 0 {
        format!("{h:02}:{m:02}:{s:02}")
    } else {
        format!("{m:02}:{s:02}")
    }
}

fn compute_status(state: &SharedState) -> WidgetStatus {
    let idle_seconds = win_power::get_idle_seconds();
    let warning_threshold = state.settings.warning_seconds;
    let current_ms = now_ms();

    match &state.job {
        None => WidgetStatus {
            active: false,
            mode: None,
            action: None,
            remaining_seconds: 0,
            total_seconds: 0,
            idle_seconds,
            idle_threshold_seconds: 0,
            target_timestamp_ms: None,
            target_label: None,
            warning: false,
            last_error: state.last_error.clone(),
        },
        Some(ActiveJob::Countdown {
            action,
            target_ms,
            total_seconds,
        }) => {
            let rem_ms = (*target_ms - current_ms).max(0);
            let rem = ((rem_ms + 999) / 1000) as u64;
            let warning = warning_threshold > 0 && rem <= warning_threshold && rem > 0;
            let target_local = chrono::Utc
                .timestamp_millis_opt(*target_ms)
                .single()
                .map(|dt| dt.with_timezone(&Local).format("%I:%M %p").to_string());
            WidgetStatus {
                active: true,
                mode: Some(TimerMode::Timer),
                action: Some(*action),
                remaining_seconds: rem,
                total_seconds: (*total_seconds).max(rem),
                idle_seconds,
                idle_threshold_seconds: 0,
                target_timestamp_ms: Some(*target_ms),
                target_label: target_local.map(|t| format!("At {t}")),
                warning,
                last_error: state.last_error.clone(),
            }
        }
        Some(ActiveJob::Schedule {
            action,
            target_ms,
            total_seconds,
            label,
        }) => {
            let rem_ms = (*target_ms - current_ms).max(0);
            let rem = ((rem_ms + 999) / 1000) as u64;
            let warning = warning_threshold > 0 && rem <= warning_threshold && rem > 0;
            WidgetStatus {
                active: true,
                mode: Some(TimerMode::Schedule),
                action: Some(*action),
                remaining_seconds: rem,
                total_seconds: (*total_seconds).max(rem),
                idle_seconds,
                idle_threshold_seconds: 0,
                target_timestamp_ms: Some(*target_ms),
                target_label: Some(label.clone()),
                warning,
                last_error: state.last_error.clone(),
            }
        }
        Some(ActiveJob::Idle {
            action,
            threshold_seconds,
            grace_until_ms,
        }) => {
            if let Some(grace) = grace_until_ms {
                if current_ms < *grace {
                    let grace_rem = ((*grace - current_ms + 999) / 1000) as u64;
                    return WidgetStatus {
                        active: true,
                        mode: Some(TimerMode::Idle),
                        action: Some(*action),
                        remaining_seconds: *threshold_seconds,
                        total_seconds: *threshold_seconds,
                        idle_seconds,
                        idle_threshold_seconds: *threshold_seconds,
                        target_timestamp_ms: None,
                        target_label: Some(format!("Snoozed {}", format_hms(grace_rem))),
                        warning: false,
                        last_error: state.last_error.clone(),
                    };
                }
            }
            let rem = threshold_seconds.saturating_sub(idle_seconds);
            let warning = warning_threshold > 0 && rem <= warning_threshold && rem > 0;
            WidgetStatus {
                active: true,
                mode: Some(TimerMode::Idle),
                action: Some(*action),
                remaining_seconds: rem,
                total_seconds: *threshold_seconds,
                idle_seconds,
                idle_threshold_seconds: *threshold_seconds,
                target_timestamp_ms: None,
                target_label: Some(format!("After {} min idle", threshold_seconds / 60)),
                warning,
                last_error: state.last_error.clone(),
            }
        }
    }
}

fn emit_status(app: &AppHandle, status: &WidgetStatus) {
    let _ = app.emit("status-update", status);
}

fn position_overlay(app: &AppHandle, corner: OverlayCorner) {
    let Some(win) = app.get_webview_window("overlay") else {
        return;
    };
    let monitor = win
        .primary_monitor()
        .ok()
        .flatten()
        .or_else(|| win.current_monitor().ok().flatten());
    let Some(m) = monitor else {
        return;
    };
    let wa = m.work_area();
    let scale = m.scale_factor();
    let w = (OVERLAY_W * scale) as i32;
    let h = (OVERLAY_H * scale) as i32;
    let margin = (OVERLAY_MARGIN * scale) as i32;

    let (x, y) = match corner {
        OverlayCorner::TopLeft => (wa.position.x + margin, wa.position.y + margin),
        OverlayCorner::TopRight => (
            wa.position.x + wa.size.width as i32 - w - margin,
            wa.position.y + margin,
        ),
        OverlayCorner::BottomLeft => (
            wa.position.x + margin,
            wa.position.y + wa.size.height as i32 - h - margin,
        ),
        OverlayCorner::BottomRight => (
            wa.position.x + wa.size.width as i32 - w - margin,
            wa.position.y + wa.size.height as i32 - h - margin,
        ),
    };
    let _ = win.set_size(LogicalSize::new(OVERLAY_W, OVERLAY_H));
    let _ = win.set_position(PhysicalPosition::new(x, y));
}

fn sync_overlay(app: &AppHandle, shared: &AppState, status: &WidgetStatus, force_reposition: bool) {
    let (should_show, corner, need_show_or_hide, need_pos) = {
        let Ok(mut guard) = shared.0.lock() else {
            return;
        };
        let show = guard.settings.overlay_enabled
            && (status.active || guard.settings.overlay_always_visible);
        let corner = guard.settings.overlay_corner;
        let vis_changed = guard.last_overlay_visible != show;
        let corner_changed = guard.last_overlay_corner != corner;
        guard.last_overlay_visible = show;
        guard.last_overlay_corner = corner;
        (show, corner, vis_changed, force_reposition || corner_changed || (show && vis_changed))
    };

    let Some(win) = app.get_webview_window("overlay") else {
        return;
    };
    if need_pos {
        position_overlay(app, corner);
    }
    if need_show_or_hide {
        if should_show {
            let _ = win.set_always_on_top(true);
            let _ = win.set_ignore_cursor_events(true);
            let _ = win.show();
        } else {
            let _ = win.hide();
        }
    }
}

fn update_tray(app: &AppHandle, shared: &AppState, status: &WidgetStatus) {
    let desired_visual = if status.warning {
        TrayVisualState::Warning
    } else if status.active {
        TrayVisualState::Armed
    } else {
        TrayVisualState::Idle
    };

    let desired_tooltip = if status.active {
        let act = status.action.map(|a| a.label()).unwrap_or("Power");
        match status.mode {
            Some(TimerMode::Idle) => {
                format!("Dusk — Idle {act}: {} left", format_hms(status.remaining_seconds))
            }
            _ => format!("Dusk — {act} in {}", format_hms(status.remaining_seconds)),
        }
    } else {
        "Dusk — Power Timer".to_string()
    };

    let (change_icon, change_tip) = {
        let Ok(mut guard) = shared.0.lock() else {
            return;
        };
        let ci = guard.last_tray_visual != desired_visual;
        let ct = guard.last_tray_tooltip != desired_tooltip;
        if ci {
            guard.last_tray_visual = desired_visual;
        }
        if ct {
            guard.last_tray_tooltip = desired_tooltip.clone();
        }
        (ci, ct)
    };

    if let Some(tray) = app.tray_by_id(TRAY_ID) {
        if change_icon {
            let _ = tray.set_icon(Some(build_tray_icon(desired_visual)));
        }
        if change_tip {
            let _ = tray.set_tooltip(Some(desired_tooltip));
        }
    }
}

fn reveal_window(app: &AppHandle, force_on_top: bool) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.show();
        let _ = win.unminimize();
        if force_on_top {
            let _ = win.set_always_on_top(true);
        }
        let _ = win.set_focus();
    }
}

fn position_default_bottom_right(app: &AppHandle) {
    let Some(win) = app.get_webview_window("main") else {
        return;
    };
    let monitor = win
        .current_monitor()
        .ok()
        .flatten()
        .or_else(|| win.primary_monitor().ok().flatten());
    if let Some(m) = monitor {
        let size = m.size();
        let scale = m.scale_factor();
        let w = (EXPANDED_W * scale) as i32;
        let h = (EXPANDED_H * scale) as i32;
        let margin_x = (24.0 * scale) as i32;
        let margin_y = (64.0 * scale) as i32; // Clear Windows taskbar
        let x = m.position().x + size.width as i32 - w - margin_x;
        let y = m.position().y + size.height as i32 - h - margin_y;
        let _ = win.set_position(PhysicalPosition::new(x.max(0), y.max(0)));
    }
}

fn start_countdown_internal(
    app: &AppHandle,
    shared: &AppState,
    total_seconds: u64,
    action: PowerAction,
) -> Result<WidgetStatus, String> {
    if total_seconds < 5 {
        return Err("Please set a countdown of at least 5 seconds.".to_string());
    }
    let target_ms = now_ms() + (total_seconds as i64) * 1000;
    let status = {
        let mut guard = shared.0.lock().map_err(|_| "State lock error".to_string())?;
        guard.job = Some(ActiveJob::Countdown {
            action,
            target_ms,
            total_seconds,
        });
        guard.warning_sent = false;
        guard.last_error = None;
        guard.settings.last_mode = TimerMode::Timer;
        guard.settings.last_action = action;
        if total_seconds >= 60 {
            guard.settings.last_countdown_minutes = total_seconds / 60;
        }
        let _ = config::save_settings(&guard.settings);
        compute_status(&guard)
    };
    emit_status(app, &status);
    update_tray(app, shared, &status);
    sync_overlay(app, shared, &status, false);
    Ok(status)
}

fn start_schedule_internal(
    app: &AppHandle,
    shared: &AppState,
    hour: u32,
    minute: u32,
    action: PowerAction,
) -> Result<WidgetStatus, String> {
    let time = NaiveTime::from_hms_opt(hour, minute, 0)
        .ok_or_else(|| "Invalid time specified.".to_string())?;
    let now_local = Local::now();
    let today_naive = now_local.date_naive().and_time(time);
    let mut is_tomorrow = false;
    let target_local = match Local.from_local_datetime(&today_naive).earliest() {
        Some(dt) if dt > now_local => dt,
        _ => {
            is_tomorrow = true;
            let next_date = now_local
                .date_naive()
                .succ_opt()
                .ok_or_else(|| "Date rollover error.".to_string())?;
            let next_naive = next_date.and_time(time);
            Local
                .from_local_datetime(&next_naive)
                .earliest()
                .ok_or_else(|| "Could not resolve local scheduled time.".to_string())?
        }
    };
    let target_ms = target_local.timestamp_millis();
    let total_seconds = ((target_ms - now_ms()).max(1000) / 1000) as u64;
    let day_word = if is_tomorrow { "Tomorrow" } else { "Today" };
    let label = format!("{day_word} at {}", target_local.format("%I:%M %p"));

    let status = {
        let mut guard = shared.0.lock().map_err(|_| "State lock error".to_string())?;
        guard.job = Some(ActiveJob::Schedule {
            action,
            target_ms,
            total_seconds,
            label,
        });
        guard.warning_sent = false;
        guard.last_error = None;
        guard.settings.last_mode = TimerMode::Schedule;
        guard.settings.last_action = action;
        guard.settings.last_schedule_hour = hour;
        guard.settings.last_schedule_minute = minute;
        let _ = config::save_settings(&guard.settings);
        compute_status(&guard)
    };
    emit_status(app, &status);
    update_tray(app, shared, &status);
    sync_overlay(app, shared, &status, false);
    Ok(status)
}

fn start_idle_internal(
    app: &AppHandle,
    shared: &AppState,
    minutes: u64,
    action: PowerAction,
) -> Result<WidgetStatus, String> {
    if minutes < 1 {
        return Err("Idle threshold must be at least 1 minute.".to_string());
    }
    let threshold_seconds = minutes * 60;
    let status = {
        let mut guard = shared.0.lock().map_err(|_| "State lock error".to_string())?;
        guard.job = Some(ActiveJob::Idle {
            action,
            threshold_seconds,
            grace_until_ms: None,
        });
        guard.warning_sent = false;
        guard.last_error = None;
        guard.settings.last_mode = TimerMode::Idle;
        guard.settings.last_action = action;
        guard.settings.last_idle_minutes = minutes;
        let _ = config::save_settings(&guard.settings);
        compute_status(&guard)
    };
    emit_status(app, &status);
    update_tray(app, shared, &status);
    sync_overlay(app, shared, &status, false);
    Ok(status)
}

fn cancel_internal(app: &AppHandle, shared: &AppState) -> WidgetStatus {
    win_power::abort_external_shutdown();
    let (status, restore_aot) = {
        let mut guard = shared.0.lock().unwrap();
        guard.job = None;
        guard.warning_sent = false;
        guard.last_error = None;
        (compute_status(&guard), guard.settings.always_on_top)
    };
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.set_always_on_top(restore_aot);
    }
    emit_status(app, &status);
    update_tray(app, shared, &status);
    sync_overlay(app, shared, &status, false);
    status
}

#[tauri::command]
fn get_status(shared: State<'_, AppState>) -> WidgetStatus {
    let guard = shared.0.lock().unwrap();
    compute_status(&guard)
}

#[tauri::command]
fn start_countdown(
    app: AppHandle,
    shared: State<'_, AppState>,
    minutes: u64,
    seconds: u64,
    action: PowerAction,
) -> Result<WidgetStatus, String> {
    start_countdown_internal(&app, &shared, minutes.saturating_mul(60).saturating_add(seconds), action)
}

#[tauri::command]
fn start_schedule(
    app: AppHandle,
    shared: State<'_, AppState>,
    hour: u32,
    minute: u32,
    action: PowerAction,
) -> Result<WidgetStatus, String> {
    start_schedule_internal(&app, &shared, hour, minute, action)
}

#[tauri::command]
fn start_idle(
    app: AppHandle,
    shared: State<'_, AppState>,
    minutes: u64,
    action: PowerAction,
) -> Result<WidgetStatus, String> {
    start_idle_internal(&app, &shared, minutes, action)
}

#[tauri::command]
fn cancel_timer(app: AppHandle, shared: State<'_, AppState>) -> WidgetStatus {
    cancel_internal(&app, &shared)
}

#[tauri::command]
fn snooze_timer(
    app: AppHandle,
    shared: State<'_, AppState>,
    minutes: u64,
) -> Result<WidgetStatus, String> {
    let add_ms = (minutes.max(1) * 60 * 1000) as i64;
    let status = {
        let mut guard = shared.0.lock().map_err(|_| "State lock error".to_string())?;
        let warn_sec = guard.settings.warning_seconds;
        let current = now_ms();
        match &mut guard.job {
            Some(ActiveJob::Countdown {
                target_ms,
                total_seconds,
                ..
            }) => {
                *target_ms = (*target_ms).max(current) + add_ms;
                let rem = ((*target_ms - current) / 1000) as u64;
                *total_seconds = (*total_seconds).max(rem);
                if rem > warn_sec {
                    guard.warning_sent = false;
                }
            }
            Some(ActiveJob::Schedule {
                target_ms,
                total_seconds,
                label,
                ..
            }) => {
                *target_ms = (*target_ms).max(current) + add_ms;
                let rem = ((*target_ms - current) / 1000) as u64;
                *total_seconds = (*total_seconds).max(rem);
                if let Some(dt) = chrono::Utc.timestamp_millis_opt(*target_ms).single() {
                    let loc = dt.with_timezone(&Local);
                    let day_word = if loc.date_naive() > Local::now().date_naive() {
                        "Tomorrow"
                    } else {
                        "Today"
                    };
                    *label = format!("{day_word} at {}", loc.format("%I:%M %p"));
                }
                if rem > warn_sec {
                    guard.warning_sent = false;
                }
            }
            Some(ActiveJob::Idle { grace_until_ms, .. }) => {
                *grace_until_ms = Some(current + add_ms);
                guard.warning_sent = false;
            }
            None => return Err("No active timer to snooze.".to_string()),
        }
        compute_status(&guard)
    };
    emit_status(&app, &status);
    update_tray(&app, &shared, &status);
    sync_overlay(&app, &shared, &status, false);
    Ok(status)
}

#[tauri::command]
fn execute_now(
    app: AppHandle,
    shared: State<'_, AppState>,
    action: PowerAction,
) -> Result<(), String> {
    let force = {
        let mut guard = shared.0.lock().unwrap();
        if action != PowerAction::Lock {
            guard.job = None;
            guard.warning_sent = false;
        }
        guard.last_error = None;
        guard.settings.force_close_apps
    };
    let status = {
        let guard = shared.0.lock().unwrap();
        compute_status(&guard)
    };
    emit_status(&app, &status);
    update_tray(&app, &shared, &status);
    sync_overlay(&app, &shared, &status, false);
    win_power::execute_action(action, force)
}

#[tauri::command]
fn get_settings(shared: State<'_, AppState>) -> AppSettings {
    let mut guard = shared.0.lock().unwrap();
    guard.settings.autostart = win_power::is_autostart_enabled();
    guard.settings.clone()
}

#[tauri::command]
fn save_settings(
    app: AppHandle,
    shared: State<'_, AppState>,
    mut settings: AppSettings,
) -> Result<AppSettings, String> {
    settings.opacity = settings.opacity.clamp(70, 100);
    let current_autostart = win_power::is_autostart_enabled();
    let prev_start_in_bg = {
        let guard = shared.0.lock().unwrap();
        guard.settings.start_in_background
    };
    if settings.autostart != current_autostart
        || (settings.autostart && settings.start_in_background != prev_start_in_bg)
    {
        win_power::set_autostart(settings.autostart, settings.start_in_background)?;
    }

    let (aot, show_in_taskbar, overlay_corner, status, saved) = {
        let mut guard = shared.0.lock().unwrap();
        // Preserve live geometry managed by backend
        settings.window_pos = guard.settings.window_pos.clone();
        settings.collapsed = guard.settings.collapsed;
        guard.settings = settings.clone();
        config::save_settings(&guard.settings)?;
        (
            guard.settings.always_on_top,
            guard.settings.show_in_taskbar,
            guard.settings.overlay_corner,
            compute_status(&guard),
            guard.settings.clone(),
        )
    };
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.set_always_on_top(aot);
        let _ = win.set_skip_taskbar(!show_in_taskbar);
    }
    let _ = app.emit("overlay-config", overlay_corner);
    sync_overlay(&app, &shared, &status, true);
    Ok(saved)
}

#[tauri::command]
fn set_always_on_top(
    app: AppHandle,
    shared: State<'_, AppState>,
    enabled: bool,
) -> Result<(), String> {
    {
        let mut guard = shared.0.lock().unwrap();
        guard.settings.always_on_top = enabled;
        let _ = config::save_settings(&guard.settings);
    }
    if let Some(win) = app.get_webview_window("main") {
        win.set_always_on_top(enabled).map_err(|e| e.to_string())?;
    }
    let _ = app.emit("settings-changed", enabled);
    Ok(())
}

#[tauri::command]
fn set_collapsed(
    app: AppHandle,
    shared: State<'_, AppState>,
    collapsed: bool,
) -> Result<(), String> {
    {
        let mut guard = shared.0.lock().unwrap();
        guard.settings.collapsed = collapsed;
        let _ = config::save_settings(&guard.settings);
    }
    if let Some(win) = app.get_webview_window("main") {
        // Keep top-right corner anchored when collapsing/expanding
        let scale = win.scale_factor().unwrap_or(1.0);
        let old_pos = win.outer_position().ok();
        let old_size = win.outer_size().ok();
        let (nw, nh) = if collapsed {
            (COLLAPSED_W, COLLAPSED_H)
        } else {
            (EXPANDED_W, EXPANDED_H)
        };
        let _ = win.set_size(LogicalSize::new(nw, nh));
        if let (Some(pos), Some(sz)) = (old_pos, old_size) {
            let new_pw = (nw * scale) as i32;
            let dx = sz.width as i32 - new_pw;
            let nx = (pos.x + dx).max(0);
            let _ = win.set_position(PhysicalPosition::new(nx, pos.y.max(0)));
        }
    }
    Ok(())
}

#[tauri::command]
fn reset_window_position(app: AppHandle, shared: State<'_, AppState>) {
    {
        let mut guard = shared.0.lock().unwrap();
        guard.settings.window_pos = None;
        guard.settings.collapsed = false;
        let _ = config::save_settings(&guard.settings);
    }
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.set_size(LogicalSize::new(EXPANDED_W, EXPANDED_H));
    }
    position_default_bottom_right(&app);
}

#[tauri::command]
fn hide_to_tray(app: AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.hide();
    }
}

#[tauri::command]
fn quit_app(app: AppHandle, shared: State<'_, AppState>) {
    if let Ok(mut guard) = shared.0.lock() {
        guard.quitting = true;
    }
    app.exit(0);
}

fn spawn_ticker(app: AppHandle, shared: AppState) {
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_millis(500));

        let mut fire_action: Option<(PowerAction, bool)> = None;
        let mut send_warning: Option<(PowerAction, u64, bool, bool)> = None;
        let status: WidgetStatus;

        {
            let Ok(mut guard) = shared.0.lock() else {
                continue;
            };
            if guard.quitting {
                break;
            }
            let current_ms = now_ms();
            let idle_secs = win_power::get_idle_seconds();
            let warn_sec = guard.settings.warning_seconds;

            if let Some(job) = guard.job.clone() {
                match job {
                    ActiveJob::Countdown {
                        action, target_ms, ..
                    }
                    | ActiveJob::Schedule {
                        action, target_ms, ..
                    } => {
                        let rem_ms = target_ms - current_ms;
                        if rem_ms <= 0 {
                            fire_action = Some((action, guard.settings.force_close_apps));
                            guard.job = None;
                            guard.warning_sent = false;
                        } else {
                            let rem = ((rem_ms + 999) / 1000) as u64;
                            if warn_sec > 0 && rem <= warn_sec && !guard.warning_sent {
                                guard.warning_sent = true;
                                send_warning = Some((
                                    action,
                                    rem,
                                    guard.settings.sound_on_warning,
                                    guard.settings.reveal_on_warning,
                                ));
                            }
                        }
                    }
                    ActiveJob::Idle {
                        action,
                        threshold_seconds,
                        grace_until_ms,
                    } => {
                        let in_grace = grace_until_ms.map(|g| current_ms < g).unwrap_or(false);
                        if !in_grace {
                            if idle_secs >= threshold_seconds {
                                fire_action = Some((action, guard.settings.force_close_apps));
                                guard.job = None;
                                guard.warning_sent = false;
                            } else {
                                let rem = threshold_seconds - idle_secs;
                                if warn_sec > 0 && rem <= warn_sec && !guard.warning_sent {
                                    guard.warning_sent = true;
                                    send_warning = Some((
                                        action,
                                        rem,
                                        guard.settings.sound_on_warning,
                                        guard.settings.reveal_on_warning,
                                    ));
                                } else if rem > warn_sec + 5 && guard.warning_sent {
                                    // User moved mouse/keyboard — clear warning state
                                    guard.warning_sent = false;
                                }
                            }
                        }
                    }
                }
            }

            if let Some((action, force)) = fire_action {
                let res = win_power::execute_action(action, force);
                if let Err(err) = res {
                    guard.last_error = Some(err);
                }
            }

            status = compute_status(&guard);
        }

        if let Some((action, rem, sound, reveal)) = send_warning {
            if sound {
                win_power::play_warning_beep();
            }
            if reveal {
                reveal_window(&app, true);
            }
            let _ = app
                .notification()
                .builder()
                .title(format!("Dusk — {} soon", action.label()))
                .body(format!(
                    "PC is {} in {}. Open Dusk to cancel or snooze.",
                    action.verb(),
                    format_hms(rem)
                ))
                .show();
        }

        emit_status(&app, &status);
        update_tray(&app, &shared, &status);
        sync_overlay(&app, &shared, &status, false);
    });
}

fn setup_tray(app: &AppHandle, shared: AppState) -> tauri::Result<()> {
    let show_item = MenuItem::with_id(app, "show", "Show / Hide Widget", true, None::<&str>)?;
    let (aot_enabled, overlay_enabled) = {
        let guard = shared.0.lock().unwrap();
        (guard.settings.always_on_top, guard.settings.overlay_enabled)
    };
    let aot_item = CheckMenuItem::with_id(app, "aot", "Always on Top", true, aot_enabled, None::<&str>)?;
    let overlay_item = CheckMenuItem::with_id(
        app,
        "overlay",
        "Corner Timer Overlay",
        true,
        overlay_enabled,
        None::<&str>,
    )?;
    let sep1 = PredefinedMenuItem::separator(app)?;
    let p15 = MenuItem::with_id(app, "p15", "Shutdown in 15 min", true, None::<&str>)?;
    let p30 = MenuItem::with_id(app, "p30", "Shutdown in 30 min", true, None::<&str>)?;
    let p60 = MenuItem::with_id(app, "p60", "Shutdown in 1 hour", true, None::<&str>)?;
    let cancel_item = MenuItem::with_id(app, "cancel", "Cancel Active Timer", true, None::<&str>)?;
    let sep2 = PredefinedMenuItem::separator(app)?;
    let sleep_item = MenuItem::with_id(app, "sleep", "Sleep Now", true, None::<&str>)?;
    let lock_item = MenuItem::with_id(app, "lock", "Lock PC", true, None::<&str>)?;
    let sep3 = PredefinedMenuItem::separator(app)?;
    let quit_item = MenuItem::with_id(app, "quit", "Quit Dusk", true, None::<&str>)?;

    let menu = Menu::with_items(
        app,
        &[
            &show_item,
            &aot_item,
            &overlay_item,
            &sep1,
            &p15,
            &p30,
            &p60,
            &cancel_item,
            &sep2,
            &sleep_item,
            &lock_item,
            &sep3,
            &quit_item,
        ],
    )?;

    let aot_item_clone = aot_item.clone();
    let overlay_item_clone = overlay_item.clone();
    let shared_menu = shared.clone();

    TrayIconBuilder::with_id(TRAY_ID)
        .icon(build_tray_icon(TrayVisualState::Idle))
        .tooltip("Dusk — Power Timer")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(move |app, event| match event.id.as_ref() {
            "show" => {
                if let Some(win) = app.get_webview_window("main") {
                    if win.is_visible().unwrap_or(false) {
                        let _ = win.hide();
                    } else {
                        reveal_window(app, false);
                    }
                }
            }
            "aot" => {
                let next = {
                    let mut guard = shared_menu.0.lock().unwrap();
                    guard.settings.always_on_top = !guard.settings.always_on_top;
                    let _ = config::save_settings(&guard.settings);
                    guard.settings.always_on_top
                };
                let _ = aot_item_clone.set_checked(next);
                if let Some(win) = app.get_webview_window("main") {
                    let _ = win.set_always_on_top(next);
                }
                let _ = app.emit("aot-changed", next);
            }
            "overlay" => {
                let (next, status) = {
                    let mut guard = shared_menu.0.lock().unwrap();
                    guard.settings.overlay_enabled = !guard.settings.overlay_enabled;
                    let _ = config::save_settings(&guard.settings);
                    (guard.settings.overlay_enabled, compute_status(&guard))
                };
                let _ = overlay_item_clone.set_checked(next);
                sync_overlay(app, &shared_menu, &status, true);
                let _ = app.emit("overlay-changed", next);
            }
            "p15" => {
                let _ = start_countdown_internal(app, &shared_menu, 15 * 60, PowerAction::Shutdown);
            }
            "p30" => {
                let _ = start_countdown_internal(app, &shared_menu, 30 * 60, PowerAction::Shutdown);
            }
            "p60" => {
                let _ = start_countdown_internal(app, &shared_menu, 60 * 60, PowerAction::Shutdown);
            }
            "cancel" => {
                let _ = cancel_internal(app, &shared_menu);
            }
            "sleep" => {
                let _ = win_power::execute_action(PowerAction::Sleep, false);
            }
            "lock" => {
                let _ = win_power::execute_action(PowerAction::Lock, false);
            }
            "quit" => {
                if let Ok(mut guard) = shared_menu.0.lock() {
                    guard.quitting = true;
                }
                app.exit(0);
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                let app = tray.app_handle();
                if let Some(win) = app.get_webview_window("main") {
                    if win.is_visible().unwrap_or(false) {
                        let _ = win.hide();
                    } else {
                        reveal_window(app, false);
                    }
                }
            }
        })
        .build(app)?;

    Ok(())
}

pub fn run() {
    let instance_guard = match win_power::acquire_single_instance() {
        win_power::SingleInstanceResult::Primary(guard) => guard,
        win_power::SingleInstanceResult::AlreadyRunning => return,
    };
    let show_event_raw = instance_guard.show_event_raw();
    let launched_in_background = std::env::args().any(|a| a == "--background" || a == "--minimized");

    let mut settings = config::load_settings();
    settings.autostart = win_power::is_autostart_enabled();
    let initial_overlay_corner = settings.overlay_corner;

    let shared = AppState(Arc::new(Mutex::new(SharedState {
        settings,
        job: None,
        warning_sent: false,
        last_error: None,
        last_saved_move: Instant::now(),
        last_tray_visual: TrayVisualState::Idle,
        last_tray_tooltip: String::new(),
        last_overlay_visible: false,
        last_overlay_corner: initial_overlay_corner,
        quitting: false,
    })));

    let shared_for_setup = shared.clone();
    let shared_for_event = shared.clone();

    tauri::Builder::default()
        .plugin(tauri_plugin_notification::init())
        .manage(shared)
        .setup(move |app| {
            let handle = app.handle().clone();

            // Apply saved window state
            let (aot, show_in_taskbar, collapsed, pos) = {
                let guard = shared_for_setup.0.lock().unwrap();
                (
                    guard.settings.always_on_top,
                    guard.settings.show_in_taskbar,
                    guard.settings.collapsed,
                    guard.settings.window_pos.clone(),
                )
            };

            if let Some(win) = app.get_webview_window("main") {
                let _ = win.set_skip_taskbar(!show_in_taskbar);
                let _ = win.set_always_on_top(aot);
                if collapsed {
                    let _ = win.set_size(LogicalSize::new(COLLAPSED_W, COLLAPSED_H));
                } else {
                    let _ = win.set_size(LogicalSize::new(EXPANDED_W, EXPANDED_H));
                }
                if let Some(p) = pos {
                    if p.x > -10000 && p.y > -10000 {
                        let _ = win.set_position(PhysicalPosition::new(p.x, p.y));
                    } else {
                        position_default_bottom_right(&handle);
                    }
                } else {
                    position_default_bottom_right(&handle);
                }

                if launched_in_background {
                    let _ = win.hide();
                } else {
                    let _ = win.show();
                    let _ = win.set_focus();
                }
            }

            if let Some(overlay) = app.get_webview_window("overlay") {
                let _ = overlay.set_ignore_cursor_events(true);
                let _ = overlay.set_always_on_top(true);
                position_overlay(&handle, initial_overlay_corner);
            }
            let init_status = {
                let guard = shared_for_setup.0.lock().unwrap();
                compute_status(&guard)
            };
            sync_overlay(&handle, &shared_for_setup, &init_status, true);

            setup_tray(&handle, shared_for_setup.clone())?;
            let handle_for_show = handle.clone();
            win_power::spawn_show_listener(show_event_raw, move || {
                reveal_window(&handle_for_show, false);
            });
            spawn_ticker(handle, shared_for_setup);
            Ok(())
        })
        .on_window_event(move |window, event| match event {
            WindowEvent::CloseRequested { api, .. } => {
                let quitting = shared_for_event
                    .0
                    .lock()
                    .map(|g| g.quitting)
                    .unwrap_or(false);
                if !quitting {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
            WindowEvent::Moved(pos) => {
                if window.label() == "main" && pos.x > -10000 && pos.y > -10000 {
                    if let Ok(mut guard) = shared_for_event.0.lock() {
                        guard.settings.window_pos = Some(WindowPos { x: pos.x, y: pos.y });
                        if guard.last_saved_move.elapsed() > Duration::from_millis(600) {
                            let _ = config::save_settings(&guard.settings);
                            guard.last_saved_move = Instant::now();
                        }
                    }
                }
            }
            _ => {}
        })
        .invoke_handler(tauri::generate_handler![
            get_status,
            start_countdown,
            start_schedule,
            start_idle,
            cancel_timer,
            snooze_timer,
            execute_now,
            get_settings,
            save_settings,
            set_always_on_top,
            set_collapsed,
            reset_window_position,
            hide_to_tray,
            quit_app,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Dusk");
}
