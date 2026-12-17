// 拆句卡片的收起状态：关掉再开也记得，只在本次打开应用期间。
export const splitUi = $state({ collapsed: false });

// AI 有没有配置。M8 接好之前一直是 false。
export const ai = $state({ configured: false });

import { aiStatus } from "./api.ts";

export async function loadAi() {
  try {
    ai.configured = (await aiStatus()).configured;
  } catch {
    ai.configured = false;
  }
}

let serial = 0;
/** 取消要认编号 */
export const nextAiId = () => ++serial;
