// 阅读器设置：默认值、范围、读写键名。

import type { OpenGroups } from "./shelf.ts";

export const THEMES = [
  { id: "light", name: "浅色" },
  { id: "sepia", name: "护眼" },
  { id: "dark", name: "深色" },
  { id: "black", name: "纯黑" },
] as const;

export type Theme = (typeof THEMES)[number]["id"];

export const ZOOM = { min: 0.8, max: 2.5, step: 0.1, default: 1.15 };
export const FONT = { min: 14, max: 40, step: 2, default: 22 };

export const LINE = { min: 1.3, max: 2.2, step: 0.1, default: 1.6 };
export const GAP = { min: 0.4, max: 2, step: 0.2, default: 1 };
export const MARGINS = [
  { id: "narrow", name: "窄", column: 40, gutter: 10 },
  { id: "normal", name: "中", column: 32, gutter: 20 },
  { id: "wide", name: "宽", column: 26, gutter: 48 },
] as const;
export const FONTS = [
  { id: "serif", name: "衬线体", css: '"Source Serif 4", Georgia, "Times New Roman", "Microsoft YaHei UI", "Microsoft YaHei", serif', scale: 1 },
  { id: "sans", name: "无衬线体", css: 'Arial, "Microsoft YaHei", sans-serif', scale: 1 },
  { id: "system", name: "系统大字体", css: 'system-ui, "Segoe UI", "Microsoft YaHei", sans-serif', scale: 1.15 },
] as const;
export const IMAGES = [
  { id: "all", name: "全部" },
  { id: "lead", name: "只显示主图" },
  { id: "none", name: "不显示" },
] as const;
export const THEME_MODES = [
  { id: "manual", name: "手动" },
  { id: "system", name: "跟随系统" },
  { id: "time", name: "按时间" },
] as const;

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
  lineHeight: number;
  paraGap: number;
  margin: (typeof MARGINS)[number]["id"];
  font: (typeof FONTS)[number]["id"];
  images: (typeof IMAGES)[number]["id"];
  themeMode: (typeof THEME_MODES)[number]["id"];
  nightTheme: "dark" | "black";
  /** 「按时间」时深色从几点到几点 */
  nightFrom: number;
  nightTo: number;
  /** null = 按内存大小自动决定 */
  animations: boolean | null;
  autoHideBar: boolean;
  /** 分页阅读，否则滚动 */
  paged: boolean;
  /** 左右分屏：文章和原版并排 */
  split: boolean;
  /** 阅读时左侧目录是否展开；null = 按窗口宽度 */
  tocOpen: boolean | null;
  /** 书架上手动展开或收起过的年和月 */
  shelfOpen: OpenGroups;
}

/** 可以只给某一期改的项。 */
export const ISSUE_FIELDS = ["fontSize", "lineHeight", "paraGap", "margin", "font", "images"] as const;

export const KEYS: Record<keyof Settings, string> = {
  zoom: "ui.zoom",
  fontSize: "reader.font_size",
  theme: "ui.theme",
  dayTheme: "ui.day_theme",
  lastReadMarker: "reader.last_read_marker",
  copySource: "reader.copy_source",
  copyAlways: "reader.copy_always",
  lineHeight: "reader.line_height",
  paraGap: "reader.para_gap",
  margin: "reader.margin",
  font: "reader.font",
  images: "reader.images",
  themeMode: "ui.theme_mode",
  nightTheme: "ui.night_theme",
  nightFrom: "ui.night_from",
  nightTo: "ui.night_to",
  animations: "ui.animations",
  autoHideBar: "ui.auto_hide_bar",
  paged: "reader.paged",
  split: "reader.split",
  tocOpen: "reader.toc_open",
  shelfOpen: "shelf.open",
};

export const DEFAULTS: Settings = {
  zoom: ZOOM.default,
  fontSize: FONT.default,
  theme: "light",
  dayTheme: "light",
  lastReadMarker: true,
  copySource: false,
  copyAlways: false,
  lineHeight: LINE.default,
  paraGap: GAP.default,
  margin: "normal",
  font: "serif",
  images: "all",
  themeMode: "manual",
  nightTheme: "dark",
  nightFrom: 19,
  nightTo: 7,
  animations: null,
  autoHideBar: true,
  paged: false,
  split: false,
  tocOpen: null,
  shelfOpen: {},
};

function clamp(value: number, range: { min: number; max: number }): number {
  return Math.min(range.max, Math.max(range.min, Math.round(value * 100) / 100));
}

export const clampZoom = (value: number) => clamp(value, ZOOM);
export const clampFont = (value: number) => clamp(value, FONT);
export const clampLine = (value: number) => clamp(value, LINE);
export const clampGap = (value: number) => clamp(value, GAP);

const oneOf = <T extends string>(list: readonly { id: T }[], value: unknown, fallback: T): T =>
  list.find((item) => item.id === value)?.id ?? fallback;

const hour = (value: unknown, fallback: number) =>
  Number.isInteger(value) && (value as number) >= 0 && (value as number) < 24
    ? (value as number)
    : fallback;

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
    lineHeight: number(stored[KEYS.lineHeight], clampLine, DEFAULTS.lineHeight),
    paraGap: number(stored[KEYS.paraGap], clampGap, DEFAULTS.paraGap),
    margin: oneOf(MARGINS, stored[KEYS.margin], DEFAULTS.margin),
    font: oneOf(FONTS, stored[KEYS.font], DEFAULTS.font),
    images: oneOf(IMAGES, stored[KEYS.images], DEFAULTS.images),
    themeMode: oneOf(THEME_MODES, stored[KEYS.themeMode], DEFAULTS.themeMode),
    nightTheme: stored[KEYS.nightTheme] === "black" ? "black" : "dark",
    nightFrom: hour(stored[KEYS.nightFrom], DEFAULTS.nightFrom),
    nightTo: hour(stored[KEYS.nightTo], DEFAULTS.nightTo),
    animations:
      typeof stored[KEYS.animations] === "boolean" ? (stored[KEYS.animations] as boolean) : null,
    autoHideBar: stored[KEYS.autoHideBar] !== false,
    paged: stored[KEYS.paged] === true,
    split: stored[KEYS.split] === true,
    tocOpen:
      typeof stored[KEYS.tocOpen] === "boolean" ? (stored[KEYS.tocOpen] as boolean) : null,
    shelfOpen: openGroups(stored[KEYS.shelfOpen]),
  };
}

const openGroups = (value: unknown): OpenGroups =>
  value && typeof value === "object"
    ? Object.fromEntries(Object.entries(value).filter(([, open]) => typeof open === "boolean"))
    : {};

const number = (value: unknown, limit: (n: number) => number, fallback: number) =>
  typeof value === "number" ? limit(value) : fallback;

/** 某一期自己改过的项。 */
export function issueOverride(stored: Record<string, unknown>): Partial<Settings> {
  const all = fromStored(stored);
  return Object.fromEntries(
    ISSUE_FIELDS.filter((f) => KEYS[f] in stored).map((f) => [f, all[f]]),
  ) as Partial<Settings>;
}

/** 时段可以跨午夜；起止相同表示没有深色时段。 */
export function isNight(now: number, from: number, to: number): boolean {
  return from <= to ? now >= from && now < to : now >= from || now < to;
}

/** 实际显示的主题。 */
export function shownTheme(s: Settings, now: number, systemDark: boolean): Theme {
  if (s.themeMode === "manual") return s.theme;
  const night = s.themeMode === "system" ? systemDark : isNight(now, s.nightFrom, s.nightTo);
  return night ? s.nightTheme : s.dayTheme;
}

export const isDark = (theme: Theme) => theme === "dark" || theme === "black";

/** 手动选主题会退出自动切换。 */
export function withTheme(s: Settings, theme: Theme): Settings {
  const day = theme === "light" || theme === "sepia" ? { dayTheme: theme } : {};
  const night = theme === "dark" || theme === "black" ? { nightTheme: theme } : {};
  return { ...s, ...day, ...night, theme, themeMode: "manual" };
}

/** 「夜间模式」按钮；`shown` 是当前实际显示的主题。 */
export function toggleNight(s: Settings, shown: Theme = s.theme): Settings {
  return withTheme(s, isDark(shown) ? s.dayTheme : s.nightTheme);
}
