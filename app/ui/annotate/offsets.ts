// DOM 用 UTF-16 下标，标注按 Unicode 码点存。两边只在这里换算。

export function codePointLength(text: string): number {
  let n = 0;
  for (const _ of text) n++;
  return n;
}

/** 落在代理对中间时：`up` 为 false 算到字符前面，为 true 算到后面。 */
export function toCodePoint(text: string, utf16: number, up = false): number {
  let at = 0;
  let n = 0;
  for (const c of text) {
    if (at >= utf16) break;
    if (at + c.length > utf16 && !up) break;
    at += c.length;
    n++;
  }
  return n;
}

export function toUtf16(text: string, codePoint: number): number {
  let at = 0;
  let n = 0;
  for (const c of text) {
    if (n >= codePoint) break;
    at += c.length;
    n++;
  }
  return at;
}

/** 按码点截取。 */
export const slice = (text: string, from: number, to?: number): string =>
  text.slice(toUtf16(text, from), to === undefined ? text.length : toUtf16(text, to));
