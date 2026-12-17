// 和 src-tauri/src/export.rs 的接线。

import { invoke, isTauri } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import { listen } from "@tauri-apps/api/event";
import type { AutoResult, ExportReport, ExportStatus } from "./types.ts";

// 发布版里 DEV 为 false，假数据整段被去掉
const mock = import.meta.env.DEV && !isTauri() ? await import("./mock.ts") : null;

function call<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  return mock ? (mock.call(command, args ?? {}) as Promise<T>) : invoke<T>(command, args);
}

export const exportStatus = () => call<ExportStatus>("export_status");
/** 传 null 清除设置 */
export const setExportFolder = (path: string | null) => call<ExportStatus>("set_export_folder", { path });
export const setExportCallout = (on: boolean) => call<ExportStatus>("set_export_callout", { on });
export const setExportAuto = (on: boolean) => call<boolean>("set_export_auto", { on });
/** 自动导出完成时通知；返回取消监听的函数 */
export function onAutoDone(handler: (r: AutoResult) => void): Promise<() => void> {
  if (mock) return Promise.resolve(() => {});
  return listen<AutoResult>("export_auto_done", (e) => handler(e.payload));
}
export const exportObsidian = () => call<ExportReport>("export_obsidian");
/** 把汇总页当前的筛选结果导出成一篇 Markdown；`query` 是汇总页的筛选条件 */
export const exportSummary = (name: string, query: Record<string, unknown>) =>
  call<ExportReport>("export_summary", { name, query });

/** 弹出「选择文件夹」；取消返回 null。 */
export async function pickFolder(): Promise<string | null> {
  if (mock) return mock.pickedFolder;
  const picked = await open({ directory: true, multiple: false, title: "选择导出文件夹" });
  return typeof picked === "string" ? picked : null;
}
