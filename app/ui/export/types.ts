export type ExportStatus = {
  folder: string | null;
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
