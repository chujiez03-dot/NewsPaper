// 选中的文字能不能当一个单词查；界面上的小文案。

import type { Frequency } from "./types.ts";

const WORD = /^[A-Za-z][A-Za-z'’-]*$/;

/** 选中的是单个英文词时返回词和它在段内的偏移（码点）；选区带空白也行。 */
export function singleWord(quote: string, startOffset: number): { word: string; offset: number } | null {
  const word = quote.trim();
  if (word.length > 40 || !WORD.test(word)) return null;
  const lead = [...quote.slice(0, quote.indexOf(word))].length;
  return { word, offset: startOffset + lead };
}

export const FREQUENCY: Record<Frequency, string> = {
  common: "常用",
  medium: "较常用",
  rare: "少见",
};

/** 查过 3 次以上建议加入生词本 */
export const SUGGEST_AFTER = 3;

/** 释义太长时只取前几行 */
export function brief(translation: string, lines = 3): string {
  return translation.split("\n").slice(0, lines).join("\n");
}

/** 到期时间 → 复习页上的说明 */
export function dueText(dueAt: string | null, now = Date.now()): string {
  if (!dueAt) return "还没复习过";
  const days = Math.ceil((Date.parse(dueAt) - now) / 86_400_000);
  if (days <= 0) return "现在该复习";
  return days === 1 ? "明天复习" : `${days} 天后复习`;
}
