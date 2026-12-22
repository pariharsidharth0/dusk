// Uniform 1.65px stroke inline SVG icon system (Lucide-inspired, no emojis)
const base = (body: string, size = 16, cls = "") =>
  `<svg class="icon ${cls}" width="${size}" height="${size}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${body}</svg>`;

export const icons = {
  power: (size = 15) =>
    base(`<path d="M12 3v8"/><path d="M18.36 6.64a9 9 0 1 1-12.73 0"/>`, size),
  restart: (size = 15) =>
    base(
      `<path d="M21 12a9 9 0 1 1-2.64-6.36"/><path d="M21 3v6h-6"/>`,
      size
    ),
  sleep: (size = 15) =>
    base(`<path d="M21 12.79A9 9 0 1 1 11.21 3a7 7 0 0 0 9.79 9.79Z"/>`, size),
  hibernate: (size = 15) =>
    base(
      `<path d="M12 3v18"/><path d="M4.2 7.5 19.8 16.5"/><path d="M19.8 7.5 4.2 16.5"/>`,
      size
    ),
  lock: (size = 15) =>
    base(
      `<rect x="4" y="11" width="16" height="10" rx="2"/><path d="M8 11V7a4 4 0 0 1 8 0v4"/>`,
      size
    ),
  pin: (size = 14) =>
    base(
      `<path d="M12 17v5"/><path d="M9 10.76a2 2 0 0 1-1.11 1.79l-1.78.9A2 2 0 0 0 5 15.24V16a1 1 0 0 0 1 1h12a1 1 0 0 0 1-1v-.76a2 2 0 0 0-1.11-1.79l-1.78-.9A2 2 0 0 1 15 10.76V7a1 1 0 0 1 1-1 2 2 0 0 0 0-4H8a2 2 0 0 0 0 4 1 1 0 0 1 1 1z"/>`,
      size
    ),
  minimize: (size = 14) => base(`<path d="M5 12h14"/>`, size),
  expand: (size = 14) =>
    base(`<path d="M15 3h6v6"/><path d="M9 21H3v-6"/><path d="m21 3-7 7"/><path d="m3 21 7-7"/>`, size),
  settings: (size = 14) =>
    base(
      `<circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 0 1-4 0v-.09a1.65 1.65 0 0 0-1-1.51 1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 0 1 0-4h.09a1.65 1.65 0 0 0 1.51-1 1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33h.09a1.65 1.65 0 0 0 1-1.51V3a2 2 0 0 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82v.09a1.65 1.65 0 0 0 1.51 1H21a2 2 0 0 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1Z"/>`,
      size
    ),
  close: (size = 14) =>
    base(`<path d="M18 6 6 18"/><path d="m6 6 12 12"/>`, size),
  back: (size = 14) => base(`<path d="m15 18-6-6 6-6"/>`, size),
  timer: (size = 13) =>
    base(
      `<path d="M10 2h4"/><path d="M12 14l3-3"/><circle cx="12" cy="14" r="8"/>`,
      size
    ),
  clock: (size = 13) =>
    base(`<circle cx="12" cy="12" r="9"/><path d="M12 7v5l3 2"/>`, size),
  idle: (size = 13) =>
    base(
      `<rect x="6" y="3" width="12" height="18" rx="6"/><path d="M12 7v4"/>`,
      size
    ),
  plus: (size = 13) => base(`<path d="M12 5v14"/><path d="M5 12h14"/>`, size),
  minus: (size = 13) => base(`<path d="M5 12h14"/>`, size),
  alert: (size = 14) =>
    base(
      `<path d="m21.73 18-8-14a2 2 0 0 0-3.48 0l-8 14A2 2 0 0 0 4 21h16a2 2 0 0 0 1.73-3Z"/><path d="M12 9v4"/><path d="M12 17h.01"/>`,
      size
    ),
};
