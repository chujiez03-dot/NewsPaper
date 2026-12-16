// 段落复制。

export interface CopySource {
  paper: string;
  date: string;
  page: string;
  title: string;
}

/** `source` 为 null 时只复制原文。 */
export function copyText(text: string, source: CopySource | null): string {
  if (!source) return text;
  return `${text}\n\n—— ${source.paper}, ${source.date}, ${source.page}, "${source.title}"`;
}
