// 和 src-tauri 的接线。开发时在普通浏览器里打开（没有 Tauri）则用假数据。

import { convertFileSrc, invoke, isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { open } from "@tauri-apps/plugin-dialog";
import type {
  ArticleRegions,
  ArticleView,
  BookmarkView,
  DeleteInfo,
  DeleteResult,
  ImportOutcome,
  ImportProgress,
  IssueView,
  LastRead,
  RegionText,
  TocView,
} from "./types.ts";

// 发布版里 DEV 为 false，假数据整段被去掉
const mock = import.meta.env.DEV && !isTauri() ? await import("./mock.ts") : null;

function call<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  return mock ? (mock.call(command, args ?? {}) as Promise<T>) : invoke<T>(command, args);
}

export const getSettings = () => call<Record<string, unknown>>("get_settings");
export const setSetting = (key: string, value: unknown) =>
  call<void>("set_setting", { key, value });
export const listIssues = () => call<IssueView[]>("list_issues");
export const getToc = (issueId: number) => call<TocView>("get_toc", { issueId });
export const getArticle = (articleId: number) => call<ArticleView>("get_article", { articleId });
export const pageRegions = (issueId: number) =>
  call<ArticleRegions[]>("page_regions", { issueId });
export const extractRegionText = (
  issueId: number,
  pageIndex: number,
  rect: { x: number; y: number; width: number; height: number },
) => call<RegionText>("extract_region_text", { issueId, pageIndex, rect });
export const listBookmarks = () => call<BookmarkView[]>("list_bookmarks");
export const addBookmark = (articleId: number, pid: string, name: string) =>
  call<number>("add_bookmark", { articleId, pid, name });
export const deleteBookmark = (id: number) => call<void>("delete_bookmark", { id });
export const restoreBookmark = (id: number) => call<void>("restore_bookmark", { id });
export const getIssueSettings = (issueId: number) =>
  call<Record<string, unknown>>("get_issue_settings", { issueId });
export const setIssueSetting = (issueId: number, key: string, value: unknown) =>
  call<void>("set_issue_setting", { issueId, key, value });
export const saveProgress = (
  articleId: number,
  pid: string | null,
  fraction: number,
  finished: boolean,
) => call<void>("save_progress", { articleId, pid, fraction, finished });
export const lastRead = (issueId: number | null) =>
  call<LastRead | null>("last_read", { issueId });
export const issueDeleteInfo = (issueId: number) =>
  call<DeleteInfo>("issue_delete_info", { issueId });
/** `erase`：彻底删除资料库里的副本；`exportFirst`：先导出笔记，导出失败就不删。 */
export const deleteIssue = (issueId: number, erase: boolean, exportFirst: boolean) =>
  call<DeleteResult>("delete_issue", { issueId, erase, exportFirst });
export const importPdfs = (paths: string[]) => call<ImportOutcome[]>("import_pdfs", { paths });

/** 资料库里的文件 → img 能用的地址。`dir` 为 null 时 `path` 是绝对路径。 */
export function fileSrc(dir: string | null, path: string): string {
  if (mock) return mock.fileSrc(path);
  return convertFileSrc(dir ? `${dir}/${path}` : path);
}

export async function setZoom(zoom: number): Promise<void> {
  // 浏览器里不模拟缩放（CSS zoom 的坐标换算和 WebView 缩放不同）；要看效果就按比例缩小窗口
  if (!mock) await getCurrentWebview().setZoom(zoom);
}

/** 弹出文件选择框；取消返回空数组。 */
export async function pickPdfs(): Promise<string[]> {
  if (mock) return ["示例.pdf"];
  const picked = await open({ multiple: true, filters: [{ name: "PDF", extensions: ["pdf"] }] });
  return picked ?? [];
}

export function onImportProgress(handler: (p: ImportProgress) => void): Promise<() => void> {
  if (mock) return Promise.resolve(() => {});
  return listen<ImportProgress>("import_progress", (e) => handler(e.payload));
}

/** 拖进窗口的 PDF。 */
export function onPdfDrop(handler: (paths: string[]) => void): Promise<() => void> {
  if (mock) return Promise.resolve(() => {});
  return getCurrentWebview().onDragDropEvent((e) => {
    if (e.payload.type !== "drop") return;
    const pdfs = e.payload.paths.filter((p) => p.toLowerCase().endsWith(".pdf"));
    if (pdfs.length) handler(pdfs);
  });
}
