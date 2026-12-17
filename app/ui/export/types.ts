export type AutoResult = {
  /** RFC 3339 UTC */
  at: string;
  report: ExportReport | null;
  error: string | null;
};

export type ExportStatus = {
  folder: string | null;
  /** 标注变化 10 秒后自动导出，默认 false */
  auto: boolean;
  last_auto: AutoResult | null;
  /** 用 Callout 语法显示划线，默认 false */
  callout: boolean;
  ready: boolean;
  /** 不能导出时的原因 */
  hint: string | null;
};

export type Skipped = { path: string; reason: string };

export type ExportReport = {
  created: number;
  updated: number;
  unchanged: number;
  emptied: number;
  annotations: number;
  words: number;
  collections: number;
  skipped: Skipped[];
};
