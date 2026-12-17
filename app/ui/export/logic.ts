import type { ExportReport } from "./types.ts";

/** 导出完成后给读者看的一句话。 */
export function summary(r: ExportReport): string {
  const parts: string[] = [];
  if (r.created) parts.push(`新建 ${r.created} 个文件`);
  if (r.updated) parts.push(`更新 ${r.updated} 个`);
  if (r.words) parts.push(`生词本 ${r.words} 个词`);
  if (r.collections) parts.push(`${r.collections} 个主题本`);
  if (r.emptied) parts.push(`${r.emptied} 个文件的标注已全部删除，已清空自动生成的部分`);
  if (r.unchanged) parts.push(`${r.unchanged} 个没有变化`);
  const head = parts.length ? parts.join("，") : "没有可导出的标注";
  const skipped = r.skipped.length ? `；有 ${r.skipped.length} 个文件没有写入，见下面` : "";
  return `${head}（共 ${r.annotations} 条标注）${skipped}`;
}

/** 路径太长时界面里只显示末尾，完整的放在 title 里。 */
export function shortPath(path: string, max = 48): string {
  return path.length <= max ? path : `…${path.slice(path.length - max + 1)}`;
}

import type { AutoResult } from "./types.ts";

/** 「上次自动导出」那一行。 */
export function autoLine(r: AutoResult): string {
  const when = new Date(r.at);
  const time = Number.isNaN(when.getTime())
    ? r.at
    : when.toLocaleString("zh-CN", { hour12: false, month: "numeric", day: "numeric", hour: "2-digit", minute: "2-digit" });
  if (r.error) return `上次自动导出（${time}）失败：${r.error}`;
  return `上次自动导出（${time}）：${r.report ? summary(r.report) : "完成"}`;
}
