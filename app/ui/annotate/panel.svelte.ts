// 标注抽屉和撤销队列。放在模块里：顶栏按钮要读，换文章时也不能丢。

export const UNDO_MS = 10_000;

export const panel = $state({
  open: false,
  /** 本篇对得上号的标注数 */
  live: 0,
  /** 已失效的（含归不到任何文章的） */
  stale: 0,
  /** 荧光笔模式的颜色，null = 没开。换文章时保持 */
  pen: null as number | null,
  /** 上次用的颜色，写笔记和开荧光笔时默认用它 */
  lastColor: null as number | null,
  /** 刚删掉、还能撤销的，最近的在最后 */
  undo: [] as { key: number; ids: string[] }[],
});

let serial = 0;

/** 一次删掉的几条一起撤销。 */
export function offerUndo(ids: string[]) {
  const key = ++serial;
  panel.undo.push({ key, ids });
  setTimeout(() => (panel.undo = panel.undo.filter((u) => u.key !== key)), UNDO_MS);
}

export const takeUndo = (): string[] => panel.undo.pop()?.ids ?? [];
