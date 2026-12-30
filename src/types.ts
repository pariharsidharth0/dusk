export type PowerAction = "shutdown" | "restart" | "sleep" | "hibernate" | "lock";
export type TimerMode = "timer" | "schedule" | "idle";
export type OverlayCorner = "top-left" | "top-right" | "bottom-left" | "bottom-right";

export interface AppSettings {
  alwaysOnTop: boolean;
  warningSeconds: number;
  forceCloseApps: boolean;
  soundOnWarning: boolean;
  revealOnWarning: boolean;
  autostart: boolean;
  startInBackground: boolean;
  showInTaskbar: boolean;
  overlayEnabled: boolean;
  overlayCorner: OverlayCorner;
  overlayAlwaysVisible: boolean;
  opacity: number;
  lastMode: TimerMode;
  lastAction: PowerAction;
  lastCountdownMinutes: number;
  lastScheduleHour: number;
  lastScheduleMinute: number;
  lastIdleMinutes: number;
  collapsed: boolean;
  windowPos: { x: number; y: number } | null;
}

export interface WidgetStatus {
  active: boolean;
  mode: TimerMode | null;
  action: PowerAction | null;
  remainingSeconds: number;
  totalSeconds: number;
  idleSeconds: number;
  idleThresholdSeconds: number;
  targetTimestampMs: number | null;
  targetLabel: string | null;
  warning: boolean;
  lastError: string | null;
}

export const ACTION_META: Record<
  PowerAction,
  { label: string; shortLabel: string; danger: boolean }
> = {
  shutdown: { label: "Shutdown", shortLabel: "Shut down", danger: true },
  restart: { label: "Restart", shortLabel: "Restart", danger: true },
  sleep: { label: "Sleep", shortLabel: "Sleep", danger: false },
  hibernate: { label: "Hibernate", shortLabel: "Hibernate", danger: false },
  lock: { label: "Lock", shortLabel: "Lock", danger: false },
};
