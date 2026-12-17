// 和 src-tauri/src/about.rs 的接线。开发时在普通浏览器里打开（没有 Tauri）则用假数据。

import { invoke, isTauri } from "@tauri-apps/api/core";
import type { AboutInfo, LicenseText } from "./types.ts";

// 发布版里 DEV 为 false，假数据整段被去掉
const mock = import.meta.env.DEV && !isTauri() ? await import("./mock.ts") : null;

function call<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  return mock ? (mock.call(command, args ?? {}) as Promise<T>) : invoke<T>(command, args);
}

export const aboutInfo = () => call<AboutInfo>("about_info");
export const readLicense = (file: string, from: number) =>
  call<LicenseText>("read_license", { file, from });
