// 变高列表的虚拟滚动计算。

/** offsets[i] 是第 i 项的顶部，最后多一项是总高。 */
export function offsetsOf(heights: number[]): number[] {
  const out = new Array<number>(heights.length + 1);
  out[0] = 0;
  for (let i = 0; i < heights.length; i++) out[i + 1] = out[i] + heights[i];
  return out;
}

/** 需要渲染的区间 [start, end)，上下各多渲染 overscan 像素。 */
export function visibleRange(
  offsets: number[],
  top: number,
  viewport: number,
  overscan = 400,
): [number, number] {
  const count = offsets.length - 1;
  // 第一个底部超过 y 的项
  const find = (y: number) => {
    let lo = 0;
    let hi = count;
    while (lo < hi) {
      const mid = (lo + hi) >> 1;
      if (offsets[mid + 1] <= y) lo = mid + 1;
      else hi = mid;
    }
    return lo;
  };
  const start = find(Math.max(0, top - overscan));
  const end = Math.min(count, find(top + viewport + overscan) + 1);
  return [Math.min(start, Math.max(0, count - 1)), end];
}
