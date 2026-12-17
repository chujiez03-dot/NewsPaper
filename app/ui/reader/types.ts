// 按 crates/contracts 和 src-tauri/src/commands.rs 手写；字段名与 JSON 一致。

export type PageKind = "news" | "data" | "ad" | "other";

export interface IssueView {
  id: number;
  paper: string;
  date: string;
  weekend: boolean;
  volume: string | null;
  number: string | null;
  article_count: number;
  finished_count: number;
  cover_path: string | null;
}

export interface PageSummary {
  label: string;
  kind: PageKind;
  thumbnail_path: string;
  image_path: string;
}

export interface ArticleEntry {
  id: number;
  issue_id: number;
  title: string;
  subtitle: string | null;
  page_label: string;
  section: string;
  word_count: number;
  confidence: number;
  finished: boolean;
  fraction: number;
}

export interface TocSection {
  name: string;
  articles: ArticleEntry[];
}

export interface TocView {
  toc: {
    issue: IssueView;
    whats_news: string[];
    sections: TocSection[];
    pages: PageSummary[];
  };
  issue_dir: string;
}

/** 原版页面上的一块区域；坐标单位 pt，原点在页面左上角。 */
export interface SourceRegion {
  page_label: string;
  rect: { x: number; y: number; width: number; height: number };
}

export interface ArticleRegions {
  article_id: number;
  regions: SourceRegion[];
  paragraphs: { pid: string; regions: SourceRegion[] }[];
}

export interface Paragraph {
  id: string;
  kind: "body" | "subhead" | "pull_quote" | "list_item";
  text: string;
  /** 在原版上的位置 */
  regions?: SourceRegion[];
}

export interface Figure {
  id: string;
  is_lead: boolean;
  after_paragraph: string | null;
  path: string;
  width_px: number;
  height_px: number;
  caption: string | null;
  credit: string | null;
  source: SourceRegion;
}

export interface BookmarkView {
  id: number;
  article_id: number | null;
  issue_id: number | null;
  pid: string;
  name: string | null;
  date: string;
  page_label: string | null;
  title: string | null;
  excerpt: string;
}

export interface Article {
  slug: string;
  issue_date: string;
  page_label: string;
  section: string;
  title: string;
  subtitle: string | null;
  authors: string[];
  paragraphs: Paragraph[];
  figures: Figure[];
  word_count: number;
  confidence: number;
}

export interface Progress {
  pid: string | null;
  fraction: number;
  finished: boolean;
  total_seconds?: number;
}

export interface ArticleView {
  record: { id: number; issue_id: number; article: Article };
  issue_dir: string;
  progress: Progress | null;
}

export interface LastRead {
  article_id: number;
  issue_id: number;
  title: string;
  date: string;
}

export interface ImportProgress {
  file: string;
  index: number;
  count: number;
  phase: "reading" | "layout" | "saving";
  done?: number;
  total?: number;
}

export interface ImportOutcome {
  file: string;
  status: "imported" | "duplicate" | "failed";
  issue_id: number | null;
  message: string | null;
}

/** 框选取字的结果。`kind` 不是 "text" 时 `text` 为空，界面只显示提示。`source` 为 "ocr" 时可能有错字。 */
export interface RegionText {
  text: string;
  kind: RegionKind;
  source: "layer" | "ocr";
}

export type RegionKind = "text" | "empty" | "garbled" | "ocr_unavailable";

/** 删除一期前给对话框看的统计（src-tauri/src/delete.rs） */
export interface DeleteInfo {
  read: number;
  total: number;
  highlights: number;
  notes: number;
  bookmarks: number;
  words: number;
  /** 有划线或笔记 */
  has_marks: boolean;
  /** 这一期的划线和笔记自上次导出后没有改动 */
  exported: boolean;
  /** 已设置导出文件夹，且文件夹存在 */
  export_ready: boolean;
  export_folder: string | null;
}

export interface DeleteResult {
  /** trashed 移进回收站；erased 已彻底删除；kept_in_trash 想彻底删除但没删掉，留在回收站 */
  removal: "trashed" | "erased" | "kept_in_trash";
  exported: unknown | null;
}
