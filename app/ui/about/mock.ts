// 开发专用假数据，只在普通浏览器里用。组件和许可证文字都是编造的。

import type { AboutInfo, LicenseText } from "./types.ts";

const info: AboutInfo = {
  name: "读报",
  version: "0.1.0",
  components: [
    { name: "示例 PDF 库", version: "1.0", license: "BSD-3-Clause", use: "读取 PDF", file: "a.txt" },
    { name: "示例词典", version: "2", license: "MIT", use: "英汉词典数据", file: "b.txt" },
    { name: "示例字体", version: "", license: "SIL OFL 1.1", use: "正文字体", file: "long.txt" },
  ],
};
const long = Array.from({ length: 4000 }, (_, i) => `第 ${i + 1} 行：这是编造的许可证文字。`).join("\n");

export async function call(command: string, args: Record<string, unknown>): Promise<unknown> {
  await new Promise((r) => setTimeout(r, 80));
  if (command === "about_info") return info;
  if (command === "read_license") {
    const text = args.file === "long.txt" ? long : `${args.file} 的许可证全文（编造）。`;
    const from = Number(args.from);
    const piece = text.slice(from, from + 6000);
    const next = from + piece.length < text.length ? from + piece.length : null;
    return { text: piece, next } satisfies LicenseText;
  }
  throw new Error(`假数据里没有命令 ${command}`);
}
