// 停止输入一会儿后自动保存；几次保存排队进行，不会交叉。

export const AUTOSAVE_MS = 3000;

export type SaveState = "dirty" | "saving" | "saved" | "error";

export function autosaver<T>(
  save: (value: T) => Promise<void>,
  report: (state: SaveState, error?: unknown) => void,
  delay = AUTOSAVE_MS,
) {
  let pending: { value: T } | null = null;
  let timer: ReturnType<typeof setTimeout> | undefined;
  let chain = Promise.resolve(true);

  /** 马上保存还没存的内容。返回 false 表示没存上，内容还留着。 */
  function flush(): Promise<boolean> {
    clearTimeout(timer);
    chain = chain.then(async () => {
      const job = pending;
      if (!job) return true;
      pending = null;
      report("saving");
      try {
        await save(job.value);
      } catch (e) {
        pending ??= job;
        report("error", e);
        return false;
      }
      if (!pending) report("saved");
      return true;
    });
    return chain;
  }

  return {
    flush,
    change(value: T) {
      pending = { value };
      report("dirty");
      clearTimeout(timer);
      timer = setTimeout(() => void flush(), delay);
    },
  };
}
