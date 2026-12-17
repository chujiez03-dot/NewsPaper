// 书架的分组和折叠规则。

import type { IssueView } from "./types.ts";

/** 手动展开或收起过的年（"2030"）和月（"2030-01"）。 */
export type OpenGroups = Record<string, boolean>;

export type ShelfRow =
  | { id: string; type: "year" | "month"; key: string; name: string; count: number; open: boolean }
  | { id: string; type: "day"; name: string }
  | { id: string; type: "issue"; issue: IssueView };

/** 日期最近的排前面。周末版只有一个主日期（周六），按它归组。 */
export function splitShelf(issues: IssueView[]): { latest: IssueView | null; rest: IssueView[] } {
  const [latest, ...rest] = [...issues].sort((a, b) => b.date.localeCompare(a.date) || b.id - a.id);
  return { latest: latest ?? null, rest };
}

export function dayName(date: string): string {
  const d = new Date(`${date}T00:00:00Z`);
  return `${d.getUTCMonth() + 1}月${d.getUTCDate()}日 周${"日一二三四五六"[d.getUTCDay()]}`;
}

function counts(issues: IssueView[], length: number): Map<string, number> {
  const out = new Map<string, number>();
  for (const { date } of issues) {
    const key = date.slice(0, length);
    out.set(key, (out.get(key) ?? 0) + 1);
  }
  return out;
}

/** `rest` 已按日期倒序。没手动动过的组里，只有最近一个月（和它所在的年）展开。收起的组不产生行。 */
export function shelfRows(rest: IssueView[], chosen: OpenGroups): ShelfRow[] {
  const newest = rest[0]?.date ?? "";
  const isOpen = (key: string) => chosen[key] ?? newest.startsWith(key);
  const years = counts(rest, 4);
  const months = counts(rest, 7);
  const out: ShelfRow[] = [];
  let year = "";
  let month = "";
  let day = "";
  for (const issue of rest) {
    const y = issue.date.slice(0, 4);
    const m = issue.date.slice(0, 7);
    if (y !== year) {
      year = y;
      out.push({ id: y, type: "year", key: y, name: `${y}年`, count: years.get(y)!, open: isOpen(y) });
    }
    if (!isOpen(y)) continue;
    if (m !== month) {
      month = m;
      const name = `${Number(m.slice(5))}月`;
      out.push({ id: m, type: "month", key: m, name, count: months.get(m)!, open: isOpen(m) });
    }
    if (!isOpen(m)) continue;
    if (issue.date !== day) {
      day = issue.date;
      out.push({ id: day, type: "day", name: dayName(day) });
    }
    out.push({ id: `i${issue.id}`, type: "issue", issue });
  }
  return out;
}
