import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { icons } from "./icons";
import "./styles.css";
import { ACTION_META, type AppSettings, type OverlayCorner, type PowerAction, type TimerMode, type WidgetStatus } from "./types";

const IS_OVERLAY = new URLSearchParams(window.location.search).get("view") === "overlay";

const DEFAULT_SETTINGS: AppSettings = {
  alwaysOnTop: true,
  warningSeconds: 60,
  forceCloseApps: false,
  soundOnWarning: true,
  revealOnWarning: true,
  autostart: false,
  startInBackground: true,
  showInTaskbar: true,
  overlayEnabled: true,
  overlayCorner: "top-right",
  overlayAlwaysVisible: false,
  opacity: 90,
  lastMode: "timer",
  lastAction: "shutdown",
  lastCountdownMinutes: 30,
  lastScheduleHour: 23,
  lastScheduleMinute: 30,
  lastIdleMinutes: 30,
  collapsed: false,
  windowPos: null,
};

const DEFAULT_STATUS: WidgetStatus = {
  active: false,
  mode: null,
  action: null,
  remainingSeconds: 0,
  totalSeconds: 0,
  idleSeconds: 0,
  idleThresholdSeconds: 0,
  targetTimestampMs: null,
  targetLabel: null,
  warning: false,
  lastError: null,
};

interface UiState {
  settings: AppSettings;
  status: WidgetStatus;
  view: "main" | "settings";
  mode: TimerMode;
  action: PowerAction;
  countdownHours: number;
  countdownMinutes: number;
  scheduleHour: number;
  scheduleMinute: number;
  idleMinutes: number;
  confirmQuick: PowerAction | null;
  confirmTimerId: number | null;
  uiError: string | null;
}

const ui: UiState = {
  settings: { ...DEFAULT_SETTINGS },
  status: { ...DEFAULT_STATUS },
  view: "main",
  mode: "timer",
  action: "shutdown",
  countdownHours: 0,
  countdownMinutes: 30,
  scheduleHour: 23,
  scheduleMinute: 30,
  idleMinutes: 30,
  confirmQuick: null,
  confirmTimerId: null,
  uiError: null,
};

const root = document.getElementById("app")!;

function pad2(n: number): string {
  return String(Math.max(0, Math.floor(n))).padStart(2, "0");
}

function formatHms(secs: number): string {
  const s = Math.max(0, Math.floor(secs));
  const h = Math.floor(s / 3600);
  const m = Math.floor((s % 3600) / 60);
  const r = s % 60;
  return h > 0 ? `${pad2(h)}:${pad2(m)}:${pad2(r)}` : `${pad2(m)}:${pad2(r)}`;
}

function formatLocalClock(): string {
  return new Date().toLocaleTimeString([], { hour: "numeric", minute: "2-digit" });
}

function computeSchedulePreview(hour: number, minute: number): string {
  const now = new Date();
  const target = new Date(now);
  target.setHours(hour, minute, 0, 0);
  let day = "Today";
  if (target.getTime() <= now.getTime()) {
    target.setDate(target.getDate() + 1);
    day = "Tomorrow";
  }
  const diffMin = Math.max(1, Math.round((target.getTime() - now.getTime()) / 60000));
  const dh = Math.floor(diffMin / 60);
  const dm = diffMin % 60;
  const rel = dh > 0 ? (dm > 0 ? `${dh}h ${dm}m` : `${dh}h`) : `${dm}m`;
  const formatted = target.toLocaleTimeString([], { hour: "numeric", minute: "2-digit" });
  return `${day} at ${formatted} · in ${rel}`;
}

function formatDurationShort(totalMin: number): string {
  if (totalMin < 60) return `${totalMin}m`;
  const h = Math.floor(totalMin / 60);
  const m = totalMin % 60;
  return m > 0 ? `${h}h ${m}m` : `${h}h`;
}

function escapeHtml(raw: string): string {
  return raw
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;");
}

function applyOpacity() {
  const alpha = Math.max(0.7, Math.min(1, ui.settings.opacity / 100));
  document.documentElement.style.setProperty("--surface-alpha", String(alpha));
}

function clearQuickConfirm() {
  if (ui.confirmTimerId !== null) {
    window.clearTimeout(ui.confirmTimerId);
    ui.confirmTimerId = null;
  }
  ui.confirmQuick = null;
}

function renderPill(): string {
  const s = ui.status;
  const warnCls = s.warning ? "is-warning" : "";
  const dotCls = s.warning ? "warning" : s.active ? "armed" : "idle";
  let primaryText = "Dusk";
  let subText = `Idle ${formatHms(s.idleSeconds)}`;

  if (s.active) {
    const act = s.action ? ACTION_META[s.action].label : "Power";
    if (s.mode === "idle") {
      primaryText = formatHms(s.remainingSeconds);
      subText = s.warning ? `${act} soon` : `Idle · ${act}`;
    } else {
      primaryText = formatHms(s.remainingSeconds);
      subText = act;
    }
  }

  return `
    <div class="frame is-pill">
      <div class="pill ${warnCls}" data-tauri-drag-region>
        <div class="pill-info" data-tauri-drag-region>
          <span class="status-dot ${dotCls}"></span>
          <span class="pill-time">${primaryText}</span>
          <span class="pill-sub">${subText}</span>
        </div>
        <div class="pill-actions">
          ${
            s.active
              ? `<button class="pill-cancel" data-action="cancel" title="Cancel active timer">Cancel</button>`
              : ""
          }
          <button class="icon-btn" data-action="expand" title="Expand widget" aria-label="Expand widget">
            ${icons.expand(14)}
          </button>
        </div>
      </div>
    </div>
  `;
}

function renderReadout(): string {
  const s = ui.status;
  if (!s.active) {
    return `
      <div class="readout">
        <div class="readout-top">
          <div class="readout-time is-idle">Ready</div>
          <div class="readout-badge" id="live-clock">${formatLocalClock()}</div>
        </div>
        <div class="readout-sub">
          <span class="readout-sub-left">No timer scheduled</span>
          <span id="live-idle">Idle ${formatHms(s.idleSeconds)}</span>
        </div>
      </div>
    `;
  }

  const actLabel = s.action ? ACTION_META[s.action].label : "Power";
  const pct =
    s.totalSeconds > 0
      ? Math.max(0, Math.min(100, (s.remainingSeconds / s.totalSeconds) * 100))
      : 0;
  const subLeft =
    s.mode === "idle"
      ? `${actLabel} · Idle ${formatHms(s.idleSeconds)} / ${formatHms(s.idleThresholdSeconds)}`
      : `${actLabel} · ${s.targetLabel ?? ""}`;

  return `
    <div class="readout">
      <div class="readout-top">
        <div class="readout-time" id="live-remaining">${formatHms(s.remainingSeconds)}</div>
        <div class="readout-badge">${s.warning ? "Almost due" : actLabel}</div>
      </div>
      <div class="readout-sub">
        <span class="readout-sub-left" id="live-sub">
          ${s.warning ? icons.alert(13) : ""}
          <span>${subLeft}</span>
        </span>
      </div>
      <div class="readout-controls">
        <button class="btn-secondary" data-action="snooze" title="Add 5 minutes">+5 min</button>
        <button class="btn-cancel" data-action="cancel">Cancel ${actLabel}</button>
      </div>
      <div class="progress-track">
        <div class="progress-fill" id="live-progress" style="transform: scaleX(${(pct / 100).toFixed(4)})"></div>
      </div>
    </div>
  `;
}

function renderModeBody(): string {
  const totalCountdownMin = ui.countdownHours * 60 + ui.countdownMinutes;
  const timerPresets = [
    { label: "15m", min: 15 },
    { label: "30m", min: 30 },
    { label: "1h", min: 60 },
    { label: "2h", min: 120 },
  ];
  const idlePresets = [15, 30, 60, 120];
  const actionList: PowerAction[] = ["shutdown", "restart", "sleep", "hibernate", "lock"];

  let modeContent = "";
  if (ui.mode === "timer") {
    modeContent = `
      <div class="preset-row">
        ${timerPresets
          .map(
            (p) =>
              `<button class="chip ${totalCountdownMin === p.min ? "is-active" : ""}" data-preset-min="${p.min}">${p.label}</button>`
          )
          .join("")}
      </div>
      <div class="input-row">
        <div class="num-field">
          <button class="step-btn" data-step="ch:-1" aria-label="Decrease hours">${icons.minus(13)}</button>
          <div class="num-center">
            <input class="num-input" id="input-ch" type="number" min="0" max="23" value="${ui.countdownHours}" aria-label="Hours" />
            <span class="num-unit">h</span>
          </div>
          <button class="step-btn" data-step="ch:1" aria-label="Increase hours">${icons.plus(13)}</button>
        </div>
        <div class="num-field">
          <button class="step-btn" data-step="cm:-5" aria-label="Decrease minutes">${icons.minus(13)}</button>
          <div class="num-center">
            <input class="num-input" id="input-cm" type="number" min="0" max="59" value="${ui.countdownMinutes}" aria-label="Minutes" />
            <span class="num-unit">m</span>
          </div>
          <button class="step-btn" data-step="cm:5" aria-label="Increase minutes">${icons.plus(13)}</button>
        </div>
      </div>
    `;
  } else if (ui.mode === "schedule") {
    modeContent = `
      <div class="input-row">
        <div class="num-field">
          <button class="step-btn" data-step="sh:-1" aria-label="Decrease hour">${icons.minus(13)}</button>
          <div class="num-center">
            <input class="num-input" id="input-sh" type="number" min="0" max="23" value="${pad2(ui.scheduleHour)}" aria-label="Hour (24h)" />
            <span class="num-unit">hr</span>
          </div>
          <button class="step-btn" data-step="sh:1" aria-label="Increase hour">${icons.plus(13)}</button>
        </div>
        <span class="time-sep">:</span>
        <div class="num-field">
          <button class="step-btn" data-step="sm:-5" aria-label="Decrease minute">${icons.minus(13)}</button>
          <div class="num-center">
            <input class="num-input" id="input-sm" type="number" min="0" max="59" value="${pad2(ui.scheduleMinute)}" aria-label="Minute" />
            <span class="num-unit">min</span>
          </div>
          <button class="step-btn" data-step="sm:5" aria-label="Increase minute">${icons.plus(13)}</button>
        </div>
      </div>
      <div class="mode-hint">
        <span id="schedule-preview">${computeSchedulePreview(ui.scheduleHour, ui.scheduleMinute)}</span>
        <span class="mode-hint-dim">24h</span>
      </div>
    `;
  } else {
    modeContent = `
      <div class="preset-row">
        ${idlePresets
          .map(
            (m) =>
              `<button class="chip ${ui.idleMinutes === m ? "is-active" : ""}" data-idle-min="${m}">${formatDurationShort(m)}</button>`
          )
          .join("")}
      </div>
      <div class="input-row">
        <div class="num-field">
          <button class="step-btn" data-step="im:-5" aria-label="Decrease idle minutes">${icons.minus(13)}</button>
          <div class="num-center">
            <input class="num-input" id="input-im" type="number" min="1" max="480" value="${ui.idleMinutes}" style="width: 42px" aria-label="Idle minutes" />
            <span class="num-unit">min without input</span>
          </div>
          <button class="step-btn" data-step="im:5" aria-label="Increase idle minutes">${icons.plus(13)}</button>
        </div>
      </div>
      <div class="mode-hint">
        <span>Tracks mouse &amp; keyboard</span>
        <span class="mode-hint-dim" id="idle-hint">Now ${formatHms(ui.status.idleSeconds)}</span>
      </div>
    `;
  }

  const meta = ACTION_META[ui.action];
  let ctaText = "";
  if (ui.mode === "timer") {
    const dur = Math.max(1, totalCountdownMin);
    ctaText = `Start ${formatDurationShort(dur)} ${meta.label}`;
  } else if (ui.mode === "schedule") {
    ctaText = `Schedule ${meta.label} at ${pad2(ui.scheduleHour)}:${pad2(ui.scheduleMinute)}`;
  } else {
    ctaText = `Auto-${meta.label} after ${formatDurationShort(ui.idleMinutes)} idle`;
  }

  return `
    <div class="body">
      <div class="segmented" role="tablist" aria-label="Trigger mode">
        <button class="seg-btn ${ui.mode === "timer" ? "is-active" : ""}" data-mode="timer" role="tab" aria-selected="${ui.mode === "timer"}">
          ${icons.timer(13)}<span>Timer</span>
        </button>
        <button class="seg-btn ${ui.mode === "schedule" ? "is-active" : ""}" data-mode="schedule" role="tab" aria-selected="${ui.mode === "schedule"}">
          ${icons.clock(13)}<span>Schedule</span>
        </button>
        <button class="seg-btn ${ui.mode === "idle" ? "is-active" : ""}" data-mode="idle" role="tab" aria-selected="${ui.mode === "idle"}">
          ${icons.idle(13)}<span>Idle</span>
        </button>
      </div>

      ${modeContent}

      <div class="field-block">
        <div class="field-label">Action when triggered</div>
        <div class="action-strip">
          ${actionList
            .map(
              (a) =>
                `<button class="action-pill ${ui.action === a ? "is-active" : ""}" data-pick-action="${a}">${
                  a === "hibernate" ? "Hib." : ACTION_META[a].label
                }</button>`
            )
            .join("")}
        </div>
      </div>

      <button class="btn-primary" data-action="arm">${ctaText}</button>
    </div>
  `;
}

function renderSettingsBody(): string {
  const s = ui.settings;
  const warnOpts = [
    { label: "Off", val: 0 },
    { label: "30s", val: 30 },
    { label: "1m", val: 60 },
    { label: "2m", val: 120 },
    { label: "5m", val: 300 },
  ];

  const toggle = (key: keyof AppSettings, label: string) => `
    <div class="setting-row">
      <span>${label}</span>
      <button class="switch" role="switch" aria-checked="${Boolean(s[key])}" data-toggle="${key}" aria-label="${label}"></button>
    </div>
  `;

  return `
    <div class="body">
      <div class="settings-head">
        <button class="icon-btn" data-action="close-settings" title="Back" aria-label="Back">${icons.back(14)}</button>
        <span>Preferences</span>
      </div>

      <div class="field-block">
        <div class="field-label">Warning before action</div>
        <div class="warn-chips">
          ${warnOpts
            .map(
              (o) =>
                `<button class="chip ${s.warningSeconds === o.val ? "is-active" : ""}" data-warn="${o.val}">${o.label}</button>`
            )
            .join("")}
        </div>
      </div>

      <div class="settings-group">
        ${toggle("forceCloseApps", "Force close apps (/f)")}
        ${toggle("soundOnWarning", "Sound alert on warning")}
        ${toggle("revealOnWarning", "Pop widget on warning")}
        ${toggle("autostart", "Launch with Windows")}
        ${toggle("startInBackground", "Start in background (tray)")}
        ${toggle("showInTaskbar", "Show on taskbar")}
      </div>

      <div class="field-block">
        <div class="setting-row">
          <span>Corner timer HUD</span>
          <button class="switch" role="switch" aria-checked="${s.overlayEnabled}" data-toggle="overlayEnabled" aria-label="Corner timer HUD"></button>
        </div>
        <div class="corner-grid ${s.overlayEnabled ? "" : "is-disabled"}" role="group" aria-label="Overlay corner position">
          ${(
            [
              { id: "top-left", label: "Top Left" },
              { id: "top-right", label: "Top Right" },
              { id: "bottom-left", label: "Bottom Left" },
              { id: "bottom-right", label: "Bottom Right" },
            ] as { id: OverlayCorner; label: string }[]
          )
            .map(
              (c) =>
                `<button class="chip corner-btn ${s.overlayCorner === c.id ? "is-active" : ""}" data-corner="${c.id}" aria-pressed="${s.overlayCorner === c.id}">
                  <span class="corner-dot corner-dot-${c.id}" aria-hidden="true"></span>
                  <span>${c.label}</span>
                </button>`
            )
            .join("")}
        </div>
        <div class="setting-row">
          <span>Show HUD when idle</span>
          <button class="switch" role="switch" aria-checked="${s.overlayAlwaysVisible}" data-toggle="overlayAlwaysVisible" aria-label="Show HUD when idle"></button>
        </div>
      </div>

      <div class="slider-row">
        <div class="slider-top">
          <span>Glass opacity</span>
          <span id="opacity-val">${s.opacity}%</span>
        </div>
        <input class="slider" id="opacity-slider" type="range" min="72" max="100" step="1" value="${s.opacity}" aria-label="Glass opacity" />
      </div>

      <div class="settings-footer">
        <button class="btn-secondary" data-action="reset-pos">Reset position</button>
        <button class="btn-quit" data-action="quit">Quit Dusk</button>
      </div>
    </div>
  `;
}

function renderFooter(): string {
  const quick: { action: PowerAction; label: string; icon: string }[] = [
    { action: "sleep", label: "Sleep", icon: icons.sleep(15) },
    { action: "lock", label: "Lock", icon: icons.lock(15) },
    { action: "restart", label: "Restart", icon: icons.restart(15) },
    { action: "shutdown", label: "Shutdown", icon: icons.power(15) },
  ];

  return `
    <div class="footer">
      <div class="quick-grid">
        ${quick
          .map((q) => {
            const armed = ui.confirmQuick === q.action;
            return `
              <button class="quick-btn ${armed ? "is-armed" : ""}" data-quick="${q.action}" title="${
              armed ? `Click again to ${q.label}` : q.label
            }">
                ${q.icon}
                <span>${armed ? "Confirm?" : q.label}</span>
              </button>
            `;
          })
          .join("")}
      </div>
    </div>
  `;
}

function render() {
  applyOpacity();
  if (ui.settings.collapsed) {
    root.innerHTML = renderPill();
    return;
  }

  const s = ui.status;
  const warnCls = s.warning ? "is-warning" : "";
  const dotCls = s.warning ? "warning" : s.active ? "armed" : "idle";
  const err = ui.uiError || s.lastError;

  root.innerHTML = `
    <div class="frame">
      <div class="widget ${warnCls}">
        <header class="header" data-tauri-drag-region>
          <div class="brand" data-tauri-drag-region>
            <span class="brand-mark">${icons.power(15)}</span>
            <span class="brand-name">Dusk</span>
            <span class="status-dot ${dotCls}" title="${s.warning ? "Warning" : s.active ? "Timer armed" : "Ready"}"></span>
          </div>
          <div class="header-actions">
            <button class="icon-btn ${ui.settings.alwaysOnTop ? "is-active" : ""}" data-action="pin" title="Always on top" aria-label="Toggle always on top">
              ${icons.pin(14)}
            </button>
            <button class="icon-btn" data-action="collapse" title="Collapse to pill" aria-label="Collapse to pill">
              ${icons.minimize(14)}
            </button>
            <button class="icon-btn ${ui.view === "settings" ? "is-active" : ""}" data-action="settings" title="Settings" aria-label="Toggle settings">
              ${icons.settings(14)}
            </button>
            <button class="icon-btn close" data-action="hide" title="Hide to system tray" aria-label="Hide to tray">
              ${icons.close(14)}
            </button>
          </div>
        </header>

        ${renderReadout()}

        ${
          err
            ? `<div class="error-banner" role="alert">
                 <span>${escapeHtml(err)}</span>
                 <button data-action="dismiss-error" aria-label="Dismiss error">${icons.close(12)}</button>
               </div>`
            : ""
        }

        ${ui.view === "settings" ? renderSettingsBody() : renderModeBody()}

        ${ui.view === "main" ? renderFooter() : ""}
      </div>
    </div>
  `;
}

// Fast surgical update for ticking clock/countdown without rebuilding inputs
function patchLiveReadout() {
  const s = ui.status;
  if (ui.settings.collapsed) {
    render();
    return;
  }

  const clockEl = document.getElementById("live-clock");
  if (clockEl) clockEl.textContent = formatLocalClock();

  const idleEl = document.getElementById("live-idle");
  if (idleEl) idleEl.textContent = `Idle ${formatHms(s.idleSeconds)}`;

  const idleHint = document.getElementById("idle-hint");
  if (idleHint) idleHint.textContent = `Now ${formatHms(s.idleSeconds)}`;

  const schedPrev = document.getElementById("schedule-preview");
  if (schedPrev) {
    schedPrev.textContent = computeSchedulePreview(ui.scheduleHour, ui.scheduleMinute);
  }

  const remEl = document.getElementById("live-remaining");
  if (remEl && s.active) {
    remEl.textContent = formatHms(s.remainingSeconds);
    const prog = document.getElementById("live-progress");
    if (prog && s.totalSeconds > 0) {
      const ratio = Math.max(0, Math.min(1, s.remainingSeconds / s.totalSeconds));
      prog.style.transform = `scaleX(${ratio.toFixed(4)})`;
    }
    const subEl = document.getElementById("live-sub");
    if (subEl && s.action) {
      const actLabel = ACTION_META[s.action].label;
      const text =
        s.mode === "idle"
          ? `${actLabel} · Idle ${formatHms(s.idleSeconds)} / ${formatHms(s.idleThresholdSeconds)}`
          : `${actLabel} · ${s.targetLabel ?? ""}`;
      const span = subEl.querySelector("span");
      if (span) span.textContent = text;
    }
  }
}

async function persistSettings() {
  try {
    const saved = await invoke<AppSettings>("save_settings", { settings: ui.settings });
    ui.settings = saved;
    ui.uiError = null;
  } catch (e) {
    ui.uiError = String(e);
    render();
  }
}

async function handleArm() {
  ui.uiError = null;
  try {
    if (ui.mode === "timer") {
      const totalMin = ui.countdownHours * 60 + ui.countdownMinutes;
      if (totalMin < 1) {
        ui.uiError = "Choose at least 1 minute for the countdown.";
        render();
        return;
      }
      ui.status = await invoke<WidgetStatus>("start_countdown", {
        minutes: totalMin,
        seconds: 0,
        action: ui.action,
      });
    } else if (ui.mode === "schedule") {
      ui.status = await invoke<WidgetStatus>("start_schedule", {
        hour: ui.scheduleHour,
        minute: ui.scheduleMinute,
        action: ui.action,
      });
    } else {
      const mins = Math.max(1, ui.idleMinutes);
      ui.status = await invoke<WidgetStatus>("start_idle", {
        minutes: mins,
        action: ui.action,
      });
    }
    render();
  } catch (e) {
    ui.uiError = String(e);
    render();
  }
}

async function handleQuick(action: PowerAction) {
  const meta = ACTION_META[action];
  if (meta.danger && ui.confirmQuick !== action) {
    clearQuickConfirm();
    ui.confirmQuick = action;
    ui.confirmTimerId = window.setTimeout(() => {
      ui.confirmQuick = null;
      ui.confirmTimerId = null;
      render();
    }, 3200);
    render();
    return;
  }

  clearQuickConfirm();
  ui.uiError = null;
  try {
    await invoke("execute_now", { action });
  } catch (e) {
    ui.uiError = String(e);
    render();
  }
}

function handleStep(spec: string) {
  const [key, rawDelta] = spec.split(":");
  const delta = Number(rawDelta);
  if (key === "ch") {
    ui.countdownHours = Math.max(0, Math.min(23, ui.countdownHours + delta));
  } else if (key === "cm") {
    let total = ui.countdownHours * 60 + ui.countdownMinutes + delta;
    total = Math.max(0, Math.min(23 * 60 + 59, total));
    ui.countdownHours = Math.floor(total / 60);
    ui.countdownMinutes = total % 60;
  } else if (key === "sh") {
    ui.scheduleHour = (ui.scheduleHour + delta + 24) % 24;
  } else if (key === "sm") {
    let total = ui.scheduleHour * 60 + ui.scheduleMinute + delta;
    total = (total + 1440) % 1440;
    ui.scheduleHour = Math.floor(total / 60);
    ui.scheduleMinute = total % 60;
  } else if (key === "im") {
    ui.idleMinutes = Math.max(1, Math.min(480, ui.idleMinutes + delta));
  }
  render();
}

// Delegated click handler
root.addEventListener("click", async (ev) => {
  const target = (ev.target as HTMLElement).closest("button");
  if (!target) return;

  const action = target.dataset.action;
  if (action === "pin") {
    ui.settings.alwaysOnTop = !ui.settings.alwaysOnTop;
    render();
    await invoke("set_always_on_top", { enabled: ui.settings.alwaysOnTop });
    return;
  }
  if (action === "collapse") {
    ui.settings.collapsed = true;
    render();
    await invoke("set_collapsed", { collapsed: true });
    return;
  }
  if (action === "expand") {
    ui.settings.collapsed = false;
    render();
    await invoke("set_collapsed", { collapsed: false });
    return;
  }
  if (action === "settings") {
    ui.view = ui.view === "settings" ? "main" : "settings";
    clearQuickConfirm();
    render();
    return;
  }
  if (action === "close-settings") {
    ui.view = "main";
    render();
    return;
  }
  if (action === "hide") {
    await invoke("hide_to_tray");
    return;
  }
  if (action === "arm") {
    await handleArm();
    return;
  }
  if (action === "cancel") {
    ui.status = await invoke<WidgetStatus>("cancel_timer");
    ui.uiError = null;
    render();
    return;
  }
  if (action === "snooze") {
    try {
      ui.status = await invoke<WidgetStatus>("snooze_timer", { minutes: 5 });
      render();
    } catch (e) {
      ui.uiError = String(e);
      render();
    }
    return;
  }
  if (action === "dismiss-error") {
    ui.uiError = null;
    ui.status.lastError = null;
    render();
    return;
  }
  if (action === "reset-pos") {
    ui.settings.collapsed = false;
    ui.view = "main";
    render();
    await invoke("reset_window_position");
    return;
  }
  if (action === "quit") {
    await invoke("quit_app");
    return;
  }

  if (target.dataset.mode) {
    ui.mode = target.dataset.mode as TimerMode;
    render();
    return;
  }
  if (target.dataset.presetMin) {
    const m = Number(target.dataset.presetMin);
    ui.countdownHours = Math.floor(m / 60);
    ui.countdownMinutes = m % 60;
    render();
    return;
  }
  if (target.dataset.idleMin) {
    ui.idleMinutes = Number(target.dataset.idleMin);
    render();
    return;
  }
  if (target.dataset.pickAction) {
    ui.action = target.dataset.pickAction as PowerAction;
    render();
    return;
  }
  if (target.dataset.step) {
    handleStep(target.dataset.step);
    return;
  }
  if (target.dataset.quick) {
    await handleQuick(target.dataset.quick as PowerAction);
    return;
  }
  if (target.dataset.warn !== undefined) {
    ui.settings.warningSeconds = Number(target.dataset.warn);
    render();
    await persistSettings();
    return;
  }
  if (target.dataset.corner) {
    ui.settings.overlayCorner = target.dataset.corner as OverlayCorner;
    render();
    await persistSettings();
    return;
  }
  if (target.dataset.toggle) {
    const k = target.dataset.toggle as keyof AppSettings;
    if (typeof ui.settings[k] === "boolean") {
      (ui.settings as unknown as Record<string, boolean>)[k] = !ui.settings[k];
      render();
      await persistSettings();
    }
  }
});

// Input & slider handling
root.addEventListener("input", (ev) => {
  const el = ev.target as HTMLInputElement;
  if (el.id === "opacity-slider") {
    ui.settings.opacity = Number(el.value);
    const label = document.getElementById("opacity-val");
    if (label) label.textContent = `${ui.settings.opacity}%`;
    applyOpacity();
    return;
  }
  if (el.id === "input-ch") {
    ui.countdownHours = Math.max(0, Math.min(23, Number(el.value) || 0));
  } else if (el.id === "input-cm") {
    ui.countdownMinutes = Math.max(0, Math.min(59, Number(el.value) || 0));
  } else if (el.id === "input-sh") {
    ui.scheduleHour = Math.max(0, Math.min(23, Number(el.value) || 0));
    const prev = document.getElementById("schedule-preview");
    if (prev) prev.textContent = computeSchedulePreview(ui.scheduleHour, ui.scheduleMinute);
  } else if (el.id === "input-sm") {
    ui.scheduleMinute = Math.max(0, Math.min(59, Number(el.value) || 0));
    const prev = document.getElementById("schedule-preview");
    if (prev) prev.textContent = computeSchedulePreview(ui.scheduleHour, ui.scheduleMinute);
  } else if (el.id === "input-im") {
    ui.idleMinutes = Math.max(1, Math.min(480, Number(el.value) || 1));
  }
});

root.addEventListener("change", async (ev) => {
  const el = ev.target as HTMLInputElement;
  if (el.id === "opacity-slider") {
    await persistSettings();
  } else if (
    el.id === "input-ch" ||
    el.id === "input-cm" ||
    el.id === "input-sh" ||
    el.id === "input-sm" ||
    el.id === "input-im"
  ) {
    render();
  }
});

// Keyboard shortcut: Escape cancels pending quick-action confirm or closes settings
window.addEventListener("keydown", (ev) => {
  if (ev.key === "Escape") {
    if (ui.confirmQuick) {
      clearQuickConfirm();
      render();
    } else if (ui.view === "settings") {
      ui.view = "main";
      render();
    }
  }
});

function renderOverlay() {
  const s = ui.status;
  const corner = ui.settings.overlayCorner;
  const isRight = corner === "top-right" || corner === "bottom-right";
  const warnCls = s.warning ? "is-warning" : "";
  const dotCls = s.warning ? "warning" : s.active ? "armed" : "idle";
  const timeText = s.active ? formatHms(s.remainingSeconds) : "Ready";
  const labelText = s.active
    ? s.action
      ? ACTION_META[s.action].label
      : "Power"
    : `Idle ${formatHms(s.idleSeconds)}`;

  root.innerHTML = `
    <div class="overlay-stage ${isRight ? "is-right" : "is-left"}">
      <div class="hud-pill ${warnCls}">
        <span class="status-dot ${dotCls}"></span>
        <span class="hud-time">${timeText}</span>
        <span class="hud-label">${labelText}</span>
      </div>
    </div>
  `;
}

async function initOverlay() {
  document.documentElement.classList.add("is-overlay");
  renderOverlay();
  try {
    const [settings, status] = await Promise.all([
      invoke<AppSettings>("get_settings"),
      invoke<WidgetStatus>("get_status"),
    ]);
    ui.settings = settings;
    ui.status = status;
    renderOverlay();
  } catch (e) {
    console.warn("Tauri backend unavailable:", e);
  }

  try {
    await listen<WidgetStatus>("status-update", (event) => {
      ui.status = event.payload;
      renderOverlay();
    });
    await listen<OverlayCorner>("overlay-config", (event) => {
      ui.settings.overlayCorner = event.payload;
      renderOverlay();
    });
  } catch {
    // Browser preview fallback
  }
}

async function init() {
  if (IS_OVERLAY) {
    await initOverlay();
    return;
  }

  render();
  try {
    const [settings, status] = await Promise.all([
      invoke<AppSettings>("get_settings"),
      invoke<WidgetStatus>("get_status"),
    ]);
    ui.settings = settings;
    ui.status = status;
    ui.mode = settings.lastMode;
    ui.action = settings.lastAction;
    ui.countdownHours = Math.floor(settings.lastCountdownMinutes / 60);
    ui.countdownMinutes = settings.lastCountdownMinutes % 60;
    ui.scheduleHour = settings.lastScheduleHour;
    ui.scheduleMinute = settings.lastScheduleMinute;
    ui.idleMinutes = settings.lastIdleMinutes;
    render();
  } catch (e) {
    // Running outside Tauri (e.g., plain browser preview) keeps UI interactive
    console.warn("Tauri backend unavailable:", e);
  }

  try {
    await listen<WidgetStatus>("status-update", (event) => {
      const prev = ui.status;
      const next = event.payload;
      const structuralChange =
        prev.active !== next.active ||
        prev.warning !== next.warning ||
        prev.mode !== next.mode ||
        prev.action !== next.action ||
        prev.lastError !== next.lastError;
      ui.status = next;
      if (structuralChange || ui.settings.collapsed) {
        render();
      } else {
        patchLiveReadout();
      }
    });

    await listen<boolean>("aot-changed", (event) => {
      ui.settings.alwaysOnTop = event.payload;
      render();
    });

    await listen<boolean>("overlay-changed", (event) => {
      ui.settings.overlayEnabled = event.payload;
      render();
    });
  } catch {
    // Browser preview fallback
  }
}

init();
