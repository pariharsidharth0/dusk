use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PowerAction {
    Shutdown,
    Restart,
    Sleep,
    Hibernate,
    Lock,
}

impl PowerAction {
    pub fn label(&self) -> &'static str {
        match self {
            PowerAction::Shutdown => "Shutdown",
            PowerAction::Restart => "Restart",
            PowerAction::Sleep => "Sleep",
            PowerAction::Hibernate => "Hibernate",
            PowerAction::Lock => "Lock",
        }
    }

    pub fn verb(&self) -> &'static str {
        match self {
            PowerAction::Shutdown => "shutting down",
            PowerAction::Restart => "restarting",
            PowerAction::Sleep => "sleeping",
            PowerAction::Hibernate => "hibernating",
            PowerAction::Lock => "locking",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TimerMode {
    Timer,
    Schedule,
    Idle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum OverlayCorner {
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

impl Default for OverlayCorner {
    fn default() -> Self {
        OverlayCorner::TopRight
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WindowPos {
    pub x: i32,
    pub y: i32,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub always_on_top: bool,
    pub warning_seconds: u64,
    pub force_close_apps: bool,
    pub sound_on_warning: bool,
    pub reveal_on_warning: bool,
    pub autostart: bool,
    #[serde(default = "default_true")]
    pub start_in_background: bool,
    #[serde(default = "default_true")]
    pub show_in_taskbar: bool,
    #[serde(default = "default_true")]
    pub overlay_enabled: bool,
    #[serde(default)]
    pub overlay_corner: OverlayCorner,
    #[serde(default)]
    pub overlay_always_visible: bool,
    pub opacity: u8,
    pub last_mode: TimerMode,
    pub last_action: PowerAction,
    pub last_countdown_minutes: u64,
    pub last_schedule_hour: u32,
    pub last_schedule_minute: u32,
    pub last_idle_minutes: u64,
    pub collapsed: bool,
    pub window_pos: Option<WindowPos>,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            always_on_top: true,
            warning_seconds: 60,
            force_close_apps: false,
            sound_on_warning: true,
            reveal_on_warning: true,
            autostart: false,
            start_in_background: true,
            show_in_taskbar: true,
            overlay_enabled: true,
            overlay_corner: OverlayCorner::TopRight,
            overlay_always_visible: false,
            opacity: 90,
            last_mode: TimerMode::Timer,
            last_action: PowerAction::Shutdown,
            last_countdown_minutes: 30,
            last_schedule_hour: 23,
            last_schedule_minute: 30,
            last_idle_minutes: 30,
            collapsed: false,
            window_pos: None,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WidgetStatus {
    pub active: bool,
    pub mode: Option<TimerMode>,
    pub action: Option<PowerAction>,
    pub remaining_seconds: u64,
    pub total_seconds: u64,
    pub idle_seconds: u64,
    pub idle_threshold_seconds: u64,
    pub target_timestamp_ms: Option<i64>,
    pub target_label: Option<String>,
    pub warning: bool,
    pub last_error: Option<String>,
}
