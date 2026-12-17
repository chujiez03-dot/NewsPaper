export type ExportStatus = {
  folder: string | null;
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
