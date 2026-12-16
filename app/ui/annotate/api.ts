// 和 src-tauri 的接线。开发时在普通浏览器里打开（没有 Tauri）则用假数据。

import { invoke, isTauri } from "@tauri-apps/api/core";
import type { ArticleAnnotations, Color, Mark } from "./types.ts";

// 发布版里 DEV 为 false，假数据整段被去掉
const mock = import.meta.env.DEV && !isTauri() ? await import("./mock.ts") : null;

function call<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  return mock ? (mock.call(command, args ?? {}) as Promise<T>) : invoke<T>(command, args);
}

export const listColors = () => call<Color[]>("list_colors");
export const articleAnnotations = (articleId: number) =>
  call<ArticleAnnotations>("article_annotations", { articleId });
export const saveAnnotation = (annotation: Mark) => call<void>("save_annotation", { annotation });
export const deleteAnnotation = (id: string) => call<void>("delete_annotation", { id });
export const restoreAnnotation = (id: string) => call<void>("restore_annotation", { id });
