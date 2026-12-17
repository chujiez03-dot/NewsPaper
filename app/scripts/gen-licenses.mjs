// 生成第三方许可证清单（离线「关于」页和安装包用）。在 app/ 下运行：node scripts/gen-licenses.mjs
// 输出到 src-tauri/resources/licenses/：components.json、THIRD-PARTY-RUST.txt、THIRD-PARTY-NPM.txt
import { execFileSync } from "node:child_process";
import { readFileSync, readdirSync, writeFileSync, existsSync, statSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const app = resolve(here, "..");
const repo = resolve(app, "..");
const out = join(app, "src-tauri", "resources", "licenses");

const LICENSE_FILE = /^(licen[sc]e|copying|notice|unlicense)/i;
function licenseTexts(dir) {
  if (!dir || !existsSync(dir)) return [];
  const texts = [];
  for (const name of readdirSync(dir).sort()) {
    const p = join(dir, name);
    if (LICENSE_FILE.test(name) && statSync(p).isFile()) texts.push(readFileSync(p, "utf8").trim());
  }
  // 自带第三方源码的库（如 libwebp-sys）把许可证放在 vendor/ 下
  if (existsSync(join(dir, "vendor"))) texts.push(...licenseTexts(join(dir, "vendor")));
  return texts;
}

// 库没带许可证文件时的标准条款（版权人见「来源」）
const MIT_BODY = `Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the "Software"), to deal in the Software without restriction, including without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.`;
const BSD3_BODY = `Redistribution and use in source and binary forms, with or without modification, are permitted provided that the following conditions are met:

1. Redistributions of source code must retain the above copyright notice, this list of conditions and the following disclaimer.
2. Redistributions in binary form must reproduce the above copyright notice, this list of conditions and the following disclaimer in the documentation and/or other materials provided with the distribution.
3. Neither the name of the copyright holder nor the names of its contributors may be used to endorse or promote products derived from this software without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT HOLDER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.`;
let mplText = null; // 取自另一个带 MPL-2.0 全文的库
function fallback(license) {
  if (/^MIT$/.test(license)) return "（该库源码包未附许可证文件；按其声明的 MIT 许可证，版权归「来源」所列作者。）\n\n" + MIT_BODY;
  if (/BSD-3-Clause/.test(license)) return "（该库源码包未附许可证文件；按其声明的 BSD-3-Clause 许可证，版权归「来源」所列作者。）\n\n" + BSD3_BODY;
  if (/MPL-2.0/.test(license) && mplText) return "（该库源码包未附许可证文件；按其声明的 MPL-2.0 许可证，全文如下。）\n\n" + mplText;
  return null;
}
function section(title, meta, texts, license) {
  if (!texts.length && license) { const f = fallback(license); if (f) texts = [f]; }
  const body = texts.length ? texts.join("\n\n-----\n\n") : "（该组件未随源码附带许可证文件，许可证类型见上。）";
  return `==== ${title} ====\n${meta}\n\n${body}\n`;
}

// ---- Rust：只取 Windows 目标的正式依赖（不含测试、构建脚本用的） ----
const meta = JSON.parse(
  execFileSync("cargo", ["metadata", "--format-version", "1", "--locked", "--filter-platform", "x86_64-pc-windows-msvc"], {
    cwd: repo, maxBuffer: 1 << 28,
  }),
);
const byId = new Map(meta.packages.map((p) => [p.id, p]));
const nodes = new Map(meta.resolve.nodes.map((n) => [n.id, n]));
const seen = new Set();
const stack = [meta.workspace_members.find((id) => byId.get(id).name === "duibao")];
while (stack.length) {
  const id = stack.pop();
  if (seen.has(id)) continue;
  seen.add(id);
  for (const d of nodes.get(id).deps) {
    if (d.dep_kinds.some((k) => k.kind === null)) stack.push(d.pkg);
  }
}
const rust = [...seen].map((id) => byId.get(id)).filter((p) => p.source) // 有 source = 第三方
  .sort((a, b) => a.name.localeCompare(b.name) || a.version.localeCompare(b.version));

for (const p of rust) {
  if (!mplText && p.license === "MPL-2.0") {
    const t = licenseTexts(dirname(p.manifest_path)).find((x) => x.includes("Mozilla Public License"));
    if (t) mplText = t;
  }
}
// ---- npm：只取运行时依赖，加上被打进前端的 svelte ----
const lock = JSON.parse(readFileSync(join(app, "package-lock.json"), "utf8"));
const npm = Object.entries(lock.packages)
  .filter(([k, v]) => k.startsWith("node_modules/") && !v.dev && !v.optional)
  .map(([k, v]) => ({ name: k.replace(/^.*node_modules\//, ""), dir: join(app, k), version: v.version, license: v.license || "见许可证文本" }));
for (const extra of ["svelte"]) {
  if (!npm.some((p) => p.name === extra)) {
    const pj = JSON.parse(readFileSync(join(app, "node_modules", extra, "package.json"), "utf8"));
    npm.push({ name: extra, dir: join(app, "node_modules", extra), version: pj.version, license: pj.license });
  }
}
npm.sort((a, b) => a.name.localeCompare(b.name));

const components = [
  { name: "PDFium", version: "chromium/8179 (160.0.8179.0)", license: "BSD-3-Clause / Apache-2.0（含其自带组件）", use: "读取 PDF", file: "licenses/pdfium" },
  { name: "ECDICT", version: "39cfb96", license: "MIT", use: "英汉词典数据", file: "ECDICT-LICENSE.txt" },
  { name: "Source Serif 4", version: "latin 子集", license: "SIL OFL 1.1", use: "正文字体", file: "SourceSerif4-OFL.txt" },
  { name: "Rust 依赖（共 " + rust.length + " 个）", version: "", license: "多为 MIT / Apache-2.0", use: "应用后端", file: "THIRD-PARTY-RUST.txt" },
  { name: "前端依赖（共 " + npm.length + " 个）", version: "", license: "多为 MIT", use: "应用界面", file: "THIRD-PARTY-NPM.txt" },
  { name: "Microsoft Edge WebView2 运行时", version: "", license: "Microsoft 软件许可条款", use: "显示界面（安装包内置离线安装程序）", file: "WEBVIEW2.txt" },
];
writeFileSync(join(out, "components.json"), JSON.stringify(components, null, 2) + "\n");

writeFileSync(
  join(out, "THIRD-PARTY-RUST.txt"),
  "读报 使用的 Rust 第三方库及其许可证\n\n" +
    rust.map((p) => section(`${p.name} ${p.version}`, `许可证：${p.license ?? "未声明"}\n来源：${p.repository ?? p.homepage ?? "crates.io"}`, licenseTexts(dirname(p.manifest_path)), p.license)).join("\n"),
);
writeFileSync(
  join(out, "THIRD-PARTY-NPM.txt"),
  "读报 使用的前端第三方库及其许可证\n\n" +
    npm.map((p) => section(`${p.name} ${p.version}`, `许可证：${p.license}`, licenseTexts(p.dir), p.license)).join("\n"),
);
console.log(`Rust ${rust.length} 个，npm ${npm.length} 个`);
