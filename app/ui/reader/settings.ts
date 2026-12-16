// 阅读器设置：默认值、范围、读写键名。

export const THEMES = [
  { id: "light", name: "浅色" },
  { id: "sepia", name: "护眼" },
  { id: "dark", name: "深色" },
  { id: "black", name: "纯黑" },
] as const;

export type Theme = (typeof THEMES)[number]["id"];

export const ZOOM = { min: 0.8, max: 2.5, step: 0.1, default: 1.15 };
export const FONT = { min: 14, max: 40, step: 2, default: 22 };

export interface Settings {
  zoom: number;
  fontSize: number;
  theme: Theme;
  /** 从夜间模式切回来用哪个主题 */
  dayTheme: "light" | "sepia";
  lastReadMarker: boolean;
  /** 复制段落时附上出处 */
  copySource: boolean;
  /** 段落按钮一直显示 */
  copyAlways: boolean;
}

export const KEYS: Record<keyof Settings, string> = {
  zoom: "ui.zoom",
  fontSize: "reader.font_size",
  theme: "ui.theme",
  dayTheme: "ui.day_theme",
  lastReadMarker: "reader.last_read_marker",
  copySource: "reader.copy_source",
  copyAlways: "reader.copy_always",
};

export const DEFAULTS: Settings = {
  zoom: ZOOM.default,
  fontSize: FONT.default,
  theme: "light",
  dayTheme: "light",
  lastReadMarker: true,
  copySource: false,
  copyAlways: false,
};

function clamp(value: number, range: { min: number; max: number }): number {
  return Math.min(range.max, Math.max(range.min, Math.round(value * 100) / 100));
}

export const clampZoom = (value: number) => clamp(value, ZOOM);
export const clampFont = (value: number) => clamp(value, FONT);

/** 库里存的值可能缺项或不合法，逐项回落到默认值。 */
export function fromStored(stored: Record<string, unknown>): Settings {
  const zoom = stored[KEYS.zoom];
  const fontSize = stored[KEYS.fontSize];
  const theme = THEMES.find((t) => t.id === stored[KEYS.theme])?.id;
  return {
    zoom: typeof zoom === "number" ? clampZoom(zoom) : DEFAULTS.zoom,
    fontSize: typeof fontSize === "number" ? clampFont(fontSize) : DEFAULTS.fontSize,
    theme: theme ?? DEFAULTS.theme,
    dayTheme: stored[KEYS.dayTheme] === "sepia" ? "sepia" : "light",
    lastReadMarker: stored[KEYS.lastReadMarker] !== false,
    copySource: stored[KEYS.copySource] === true,
    copyAlways: stored[KEYS.copyAlways] === true,
  };
}

export function withTheme(s: Settings, theme: Theme): Settings {
  const dayTheme = theme === "light" || theme === "sepia" ? theme : s.dayTheme;
  return { ...s, theme, dayTheme };
}

/** 「夜间模式」按钮。 */
export function toggleNight(s: Settings): Settings {
  const night = s.theme === "dark" || s.theme === "black";
  return withTheme(s, night ? s.dayTheme : "dark");
}
