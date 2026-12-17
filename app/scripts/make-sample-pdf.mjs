// 生成一份完全虚构的 PDF（手写最小 PDF），给安装包验证用：node app/scripts/make-sample-pdf.mjs <输出.pdf>
// 报纸、标题、人名、正文都是编造的随机词。
// 版面尺寸和字体名照着读报能识别的印刷版样式（见 crates/layout/tests/synthetic.rs），否则会被当成广告页。
// 日期取自文件名和报头：文件名请带 8 位日期（如 harbor_20301113.pdf），并与报头日期 2030-11-13 一致。
import { writeFileSync } from "node:fs";
const W = 753, H = 1508, COLW = 114, GAP = 9.5, LEFT = 10;
const words = "harbor council bridge ferry market lantern orchard river school library festival tram bakery garden museum tide vendor committee budget season weekend volunteer repair schedule station quay meadow clock village harvest mill canal".split(" ");
let a = 7; const rnd = (n) => { a |= 0; a = (a + 0x6d2b79f5) | 0; let t = Math.imul(a ^ (a >>> 15), 1 | a); t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t; return Math.floor((((t ^ (t >>> 14)) >>> 0) / 4294967296) * n); };
const sentence = () => { const n = 9 + rnd(9); const w = Array.from({ length: n }, () => words[rnd(words.length)]); w[0] = w[0][0].toUpperCase() + w[0].slice(1); return w.join(" ") + "."; };
const para = (s) => Array.from({ length: s }, sentence).join(" ");
const wrap = (text, max) => { const out = []; let line = ""; for (const w of text.split(" ")) { if ((line + " " + w).trim().length > max) { out.push(line); line = w; } else line = (line + " " + w).trim(); } if (line) out.push(line); return out; };
const esc = (s) => s.replace(/[()\\]/g, "");
function article(x0, top, cols, headline, byline, paras, bottom = 1380) {
  const items = [];
  // 标题按栏宽折行（大字一行放不下两栏宽时，真实报纸也是折成几行）
  const head = wrap(headline, 17);
  head.forEach((t, i) => items.push({ x: x0, top: top + (+process.env.STEP || 26) * i, size: 26, bold: true, text: t }));
  const below = top + (+process.env.STEP || 26) * (head.length - 1);
  items.push({ x: x0, top: below + 34, size: 8.4, text: byline });
  let col = 0, y = below + 60;
  for (const p of paras) {
    const lines = wrap(p, 25);
    lines.forEach((l, i) => {
      if (y > bottom) { col++; y = below + 60; }
      if (col >= cols) return;
      items.push({ x: x0 + col * (COLW + GAP) + (i === 0 ? 8 : 0), top: y, size: 8.4, text: l });
      y += 9.7;
    });
    y += 0;
  }
  return items;
}
const two = (top, bottom, h, by) => article(LEFT, top, 2, h, by, Array.from({ length: 12 }, () => para(4)), bottom);
const p1 = [
  { x: 250, top: 50, size: 40, bold: true, text: "THE HARBOR LEDGER" },
  { x: 300, top: 68, size: 8.4, text: process.env.MAST || "Thursday, November 14, 2030" },
  ...two(120, 700, "Harbor Town Tries a Car-Free Weekend", "By Imaginary Reporter"),
  ...two(820, 1400, "Lantern Festival Moves To The Quay", "By Fictional Writer"),
  { x: 30, top: 1480, size: 8, text: "A1" },
];
const p2 = [
  { x: 30, top: 60, size: 8, text: "A2 THE HARBOR LEDGER" },
  ...two(120, 700, "Orchard Mill Reopens After Repairs", "By Made-Up Correspondent"),
  ...two(820, 1400, "Tram Line Adds Evening Service", "By Invented Author"),
  { x: 30, top: 1480, size: 8, text: "A2" },
];
const pages = [p1, p2];
const objs = ["<< /Type /Catalog /Pages 2 0 R >>", "", "<< /Type /Font /Subtype /Type1 /BaseFont /ExchangeBook >>", "<< /Type /Font /Subtype /Type1 /BaseFont /EscrowBanner-Roman >>"];
const kids = [];
for (const items of pages) {
  let s = "";
  for (const it of items) s += `BT /${it.bold ? "F2" : "F1"} ${it.size} Tf 1 0 0 1 ${it.x} ${H - it.top} Tm (${esc(it.text)}) Tj ET\n`;
  const id = objs.length + 1; kids.push(`${id} 0 R`);
  objs.push(`<< /Type /Page /Parent 2 0 R /MediaBox [0 0 ${W} ${H}] /Resources << /Font << /F1 3 0 R /F2 4 0 R >> >> /Contents ${id + 1} 0 R >>`);
  objs.push(`<< /Length ${s.length} >>\nstream\n${s}endstream`);
}
objs[1] = `<< /Type /Pages /Kids [${kids.join(" ")}] /Count ${pages.length} >>`;
let out = "%PDF-1.4\n"; const offs = [];
objs.forEach((b, i) => { offs.push(out.length); out += `${i + 1} 0 obj\n${b}\nendobj\n`; });
const xref = out.length;
out += `xref\n0 ${objs.length + 1}\n0000000000 65535 f \n` + offs.map((o) => `${String(o).padStart(10, "0")} 00000 n \n`).join("");
out += `trailer\n<< /Size ${objs.length + 1} /Root 1 0 R >>\nstartxref\n${xref}\n%%EOF\n`;
writeFileSync(process.argv[2], out, "latin1");
console.log("written", out.length);
