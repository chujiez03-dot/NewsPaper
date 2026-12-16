// 标注抽屉和撤销队列。放在模块里：顶栏按钮要读，换文章时也不能丢。

export const UNDO_MS = 10_000;

export const panel = $state({
  open: false,
  /** 本篇对得上号的标注数 */
  live: 0,
  /** 已失效的（含归不到任何文章的） */
  stale: 0,
  /** 刚删掉、还能撤销的，最近的在最后 */
  undo: [] as { key: number; id: string }[],
});

let serial = 0;

export function offerUndo(id: string) {
  const key = ++serial;
  panel.undo.push({ key, id });
  setTimeout(() => (panel.undo = panel.undo.filter((u) => u.key !== key)), UNDO_MS);
}

export const takeUndo = (): string | undefined => panel.undo.pop()?.id;
