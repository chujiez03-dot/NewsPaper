// 开发专用假数据，只在普通浏览器里用。文件夹和结果都是编造的。
// 地址加 ?skip 会在结果里带一条「被跳过」。

import type { ExportReport, ExportStatus } from "./types.ts";

let folder: string | null = null;
let callout = false;
let auto = false;

function status(): ExportStatus {
  return folder
    ? { folder, callout, auto, last_auto: null, ready: true, hint: null }
    : { folder: null, callout, auto, last_auto: null, ready: false, hint: "请先在设置里选择导出文件夹" };
}

export async function call(command: string, args: Record<string, unknown>): Promise<unknown> {
  await new Promise((r) => setTimeout(r, 120));
  if (command === "export_status") return status();
  if (command === "set_export_auto") {
    auto = Boolean(args.on);
    return auto;
  }
  if (command === "set_export_callout") {
    callout = Boolean(args.on);
    return status();
  }
  if (command === "set_export_folder") {
    folder = (args.path as string | null) || null;
    return status();
  }
  if (command === "export_summary") {
    return { created: 1, updated: 0, unchanged: 0, emptied: 0, annotations: 7, words: 0, collections: 0, skipped: [] } satisfies ExportReport;
  }
  if (command === "export_obsidian") {
    const report: ExportReport = {
      created: 2,
      updated: 1,
      unchanged: 4,
      emptied: 0,
      annotations: 23,
      words: 12,
      collections: 2,
      skipped: location.search.includes("skip")
        ? [{ path: "2030-01-01 示例日报/A1 Harbor Lights.md", reason: "导出过程中这个文件被改动了，没有覆盖；下次导出会再处理" }]
        : [],
    };
    return report;
  }
  throw new Error(`假数据里没有命令：${command}`);
}

/** 假的「选择文件夹」 */
export const pickedFolder = "D:\\示例\\笔记库\\读报笔记";
