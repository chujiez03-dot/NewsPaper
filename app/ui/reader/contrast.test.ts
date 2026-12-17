// 读 theme.css 里的 4 个主题，检查文字对比度（WCAG）。只打印不合格项和统计。
import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

const css = readFileSync(new URL("./theme.css", import.meta.url), "utf8");

function vars(selectorRe: RegExp): Record<string, string> {
  const out: Record<string, string> = {};
  for (const m of css.matchAll(new RegExp(`${selectorRe.source}\\s*\\{([^}]*)\\}`, "g"))) {
    for (const d of m[1].matchAll(/--([a-z-]+):\s*(#[0-9a-fA-F]{6})/g)) out[d[1]] = d[2];
  }
  return out;
}

function lum(hex: string): number {
  const c = [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255);
  const [r, g, b] = c.map((v) => (v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4));
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}
export function ratio(a: string, b: string): number {
  const [x, y] = [lum(a), lum(b)].sort((p, q) => q - p);
  return (x + 0.05) / (y + 0.05);
}

// [前景, 背景, 至少]
const PAIRS: [string, string, number][] = [
  ["fg", "bg", 7],
  ["fg", "panel", 7],
  ["muted", "bg", 7],
  ["muted", "panel", 4.5],
  ["accent", "bg", 7],
  ["accent", "panel", 4.5],
  ["accent-fg", "accent", 7],
  ["warn", "bg", 4.5],
];

test("四个主题的对比度", () => {
  const base = vars(/:root,\s*:root\[data-theme="light"\]/);
  const themes: Record<string, Record<string, string>> = { light: base };
  for (const t of ["sepia", "dark", "black"]) {
    themes[t] = { ...base, ...vars(new RegExp(`:root\\[data-theme="${t}"\\]`)) };
  }
  const bad: string[] = [];
  let n = 0;
  for (const [name, v] of Object.entries(themes)) {
    for (const [f, b, min] of PAIRS) {
      n++;
      const r = ratio(v[f], v[b]);
      if (process.env.CONTRAST_LOG) console.log(`${name} ${f}/${b} ${r.toFixed(2)} (>=${min})`);
      if (r < min) bad.push(`${name}: ${f} ${v[f]} / ${b} ${v[b]} = ${r.toFixed(2)} < ${min}`);
    }
  }
  assert.deepEqual(bad, [], `${bad.length}/${n} 项不合格`);
});
