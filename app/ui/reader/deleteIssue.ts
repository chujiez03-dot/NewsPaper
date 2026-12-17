// 「删除此期」对话框里的判断，不碰界面，方便测试。

import type { DeleteInfo, DeleteResult } from "./types.ts";

/** 仅从书架移除（回收站）/ 彻底删除资料库里的副本 */
export type RemoveMode = "remove" | "erase";

export type ExportState = "none" | "done" | "todo";

/** 这一期没有划线和笔记 = none；有且上次导出后没改动 = done；其余 = todo */
export function exportState(info: DeleteInfo): ExportState {
  if (!info.has_marks) return "none";
  return info.exported ? "done" : "todo";
}

/** 默认勾选「先导出」：有划线或笔记，且上次导出后改动过。已导出的默认不勾选。 */
export function exportByDefault(info: DeleteInfo): boolean {
  return exportState(info) === "todo";
}

export function readLine(info: DeleteInfo): string {
  const left = info.total - info.read;
  const base = `已读 ${info.read} / ${info.total} 篇`;
  return left > 0 ? `${base}。还有 ${left} 篇没读。` : `${base}。`;
}

export function mineLine(info: DeleteInfo): string {
  return `你在这一期留下的：划线 ${info.highlights} 条，笔记 ${info.notes} 条，书签 ${info.bookmarks} 个，生词 ${info.words} 个。`;
}

/** 不能点「删除」的原因；能点返回 null。要导出但还没有可用的导出文件夹时不能删。 */
export function blocker(info: DeleteInfo, wantExport: boolean, busy: boolean): string | null {
  if (busy) return "正在处理…";
  if (wantExport && info.has_marks && !info.export_ready) return "要先导出笔记，请先选择导出文件夹。";
  return null;
}

/** 实际传给后端的「先导出」：没有划线和笔记时没有可导出的，不传。 */
export function shouldExport(info: DeleteInfo, wantExport: boolean): boolean {
  return wantExport && info.has_marks;
}

export function actionLabel(mode: RemoveMode): string {
  return mode === "erase" ? "彻底删除" : "移出书架";
}

/** 删除后给用户的一句话；只有出了岔子才需要说。 */
export function afterNote(result: DeleteResult, mode: RemoveMode): string | null {
  if (result.removal === "kept_in_trash") {
    return "已从书架移除，但资料库里的副本没能彻底删除（可能被占用），仍在回收站，30 天后自动清除。";
  }
  return mode === "erase" && result.removal !== "erased" ? "资料库里的副本没有彻底删除。" : null;
}

/** 后端的错误原样给用户看；导出失败的提示里已经写明「没有删除」。 */
export function failureText(error: unknown): string {
  return String(error).replace(/^Error:\s*/, "");
}

/** 「仅从书架移除」的说明。收藏、标签、阅读进度立即删除，恢复文件夹也找不回。 */
export const REMOVE_NOTE =
  "笔记、划线、书签、生词保留。资料库里的副本（PDF、页面图、配图）移到回收站，30 天内可恢复文件夹；但这一期的收藏、标签、阅读进度会立即删除，恢复文件夹也找不回。";
