// 开发专用假数据：内容全部是编造的，不取自任何报纸。只在普通浏览器里用。

import { call as exportCall } from "../export/mock.ts";
import type { ArticleEntry, BookmarkView, Figure, IssueView, Paragraph, TocSection } from "./types.ts";

const SENTENCES = [
  "The ferry company said it would add two morning sailings once the new pier opens.",
  "Residents near the harbor had asked for quieter engines and earlier notice of delays.",
  "A small bakery by the ticket office now opens before dawn to serve the first riders.",
  "Town officials expect the trial to run through the spring and will count passengers weekly.",
  "Some shop owners worry that parking will be harder to find on market days.",
  "Others argue that visitors who arrive on foot tend to stay longer and look around.",
];

const TITLES = [
  "Harbor Town Tries a Car-Free Weekend",
  "Library Lends Out Telescopes, and the Waiting List Grows",
  "Why the Village Clock Now Runs on Sunlight",
  "A School Garden Feeds Its Own Lunchroom",
  "Night Buses Return to the Hillside Routes",
];

const SECTIONS = ["Local News", "Science Corner", "Weekend"];

const settings: Record<string, unknown> = {};
const issueValues = new Map<number, Record<string, unknown>>();
const progress = new Map<number, { pid: string | null; fraction: number; finished: boolean }>();
/** 读过的文章，最近的在前 */
const recent: number[] = [];
let bookmarks: (BookmarkView & { deleted?: boolean })[] = [];

function image(label: string, width: number, height: number): string {
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${height}"><rect width="100%" height="100%" fill="#d8d2c4"/><text x="50%" y="50%" font-size="${width / 10}" text-anchor="middle" fill="#444">${label}</text></svg>`;
  return `data:image/svg+xml,${encodeURIComponent(svg)}`;
}

export function fileSrc(path: string): string {
  if (path.startsWith("页面/")) return image(path.slice(3).split(".")[0], 900, 1600);
  return image("示意图", 900, 560);
}

// 从 2030-01-12 往前 400 天，周日不出报，周六是周末版
const issues: IssueView[] = Array.from(
  { length: 400 },
  (_, i) => new Date(Date.UTC(2030, 0, 12) - i * 86_400_000),
)
  .filter((d) => d.getUTCDay() !== 0)
  .map((d, i) => ({
    id: i + 1,
    paper: "示例日报",
    date: d.toISOString().slice(0, 10),
    weekend: d.getUTCDay() === 6,
    volume: "III",
    number: String(400 - i),
    article_count: 42,
    finished_count: i % 4 === 1 ? 2 : 0,
    cover_path: "页面/封面.thumb.webp",
  }));

// 有已读篇数的期补上对应的进度
for (const issue of issues) {
  for (let n = 0; n < issue.finished_count; n++) {
    progress.set(issue.id * 1000 + n, { pid: null, fraction: 1, finished: true });
  }
}

function entry(issueId: number, n: number): ArticleEntry {
  const id = issueId * 1000 + n;
  const p = progress.get(id);
  return {
    id,
    issue_id: issueId,
    title: `${TITLES[n % TITLES.length]} (${n + 1})`,
    subtitle: n % 3 ? SENTENCES[n % SENTENCES.length] : null,
    page_label: `A${1 + (n % 8)}`,
    section: SECTIONS[Math.floor(n / 14)],
    word_count: 300 + n * 17,
    confidence: n % 9 === 4 ? 0.5 : 0.95,
    finished: p?.finished ?? false,
    fraction: p?.fraction ?? 0,
  };
}

function sections(issueId: number): TocSection[] {
  return SECTIONS.map((name, s) => ({
    name,
    articles: Array.from({ length: 14 }, (_, i) => entry(issueId, s * 14 + i)),
  }));
}

// 编造的版面区域：页面图 900×1600 px，即 432×768 pt
function region(n: number, i: number) {
  const jumped = n % 8 === 0 && i >= 8;
  return {
    page_label: jumped ? "A6" : `A${1 + (n % 8)}`,
    rect: { x: 40 + (i % 2) * 190, y: 80 + (Math.floor(i / 2) % 4) * 160, width: 170, height: 140 },
  };
}

function article(id: number) {
  const issueId = Math.floor(id / 1000);
  const e = entry(issueId, id % 1000);
  const paragraphs: (Paragraph & { regions?: ReturnType<typeof region>[] })[] = Array.from({ length: 16 }, (_, i) => ({
    id: `p${i + 1}`,
    kind: i === 6 ? "subhead" : i === 10 ? "list_item" : "body",
    text:
      i === 6
        ? "What Happens Next"
        : Array.from({ length: 4 }, (_, j) => SENTENCES[(i + j) % SENTENCES.length]).join(" "),
  }));
  // 表情、组合表情和数学字母在 UTF-16 里占多个单元，用来查标注偏移
  paragraphs[1].text = `Tide 🌊 tables went up at the pier: the crew 👩‍🔬 measured 𝔸 and 𠮷 before seven. ${paragraphs[1].text}`;
  paragraphs.forEach((p, i) => (p.regions = [region(id % 1000, i)]));
  const figure = (fid: string, after: string | null): Figure => ({
    id: fid,
    is_lead: after === null,
    after_paragraph: after,
    path: `图片/${fid}.webp`,
    width_px: 900,
    height_px: 560,
    caption: "An illustration made for testing.",
    credit: "Mock",
    source: region(id % 1000, 0),
  });
  return {
    record: {
      id,
      issue_id: issueId,
      article: {
        slug: `A1-mock-${id}`,
        issue_date: issues[issueId - 1].date,
        page_label: e.page_label,
        section: e.section,
        title: e.title,
        subtitle: e.subtitle,
        authors: ["Sample Writer"],
        paragraphs,
        figures: [figure("f1", null), figure("f2", "p8")],
        word_count: e.word_count,
        confidence: e.confidence,
      },
    },
    issue_dir: "",
    progress: progress.get(id) ?? null,
  };
}

function toc(issueId: number) {
  const kinds = ["news", "news", "news", "ad", "data", "news", "ad", "news"] as const;
  return {
    toc: {
      issue: issues[issueId - 1],
      whats_news: SENTENCES.slice(0, 3),
      sections: sections(issueId),
      pages: kinds.map((kind, i) => ({
        label: `A${i + 1}`,
        kind,
        thumbnail_path: `页面/A${i + 1}.thumb.webp`,
        image_path: `页面/A${i + 1}.webp`,
      })),
    },
    issue_dir: "",
  };
}

export async function call(command: string, args: Record<string, unknown>): Promise<unknown> {
  switch (command) {
    case "get_settings":
      return { ...settings };
    case "set_setting":
      settings[args.key as string] = args.value;
      return;
    case "list_issues":
      // 地址加 ?empty 看首次启动的引导
      return location.search.includes("empty") ? [] : [...issues];
    case "issue_delete_info": {
      // 按编号分三种：有笔记没导出 / 没有笔记 / 有笔记已导出。地址加 ?failexport 模拟导出失败
      const id = args.issueId as number;
      const has = id % 3 !== 1;
      const folder = (await exportCall("export_status", {})) as { ready: boolean; folder: string | null };
      const issue = issues.find((i) => i.id === id);
      return {
        read: issue?.finished_count ?? 0,
        total: issue?.article_count ?? 0,
        highlights: has ? 5 : 0,
        notes: has ? 2 : 0,
        bookmarks: id % 3 === 2 ? 1 : 0,
        words: has ? 3 : 0,
        has_marks: has,
        exported: id % 3 === 2,
        export_ready: folder.ready,
        export_folder: folder.folder,
      };
    }
    case "delete_issue": {
      if (args.exportFirst && location.search.includes("failexport")) {
        throw new Error("导出失败，没有删除任何内容：导出文件夹不存在，或不是文件夹：D:/不存在");
      }
      const at = issues.findIndex((i) => i.id === args.issueId);
      if (at < 0) throw new Error("找不到记录");
      issues.splice(at, 1);
      const removal = !args.erase ? "trashed" : location.search.includes("keptintrash") ? "kept_in_trash" : "erased";
      return { removal, exported: args.exportFirst ? { created: 1 } : null };
    }
    case "extract_region_text":
      // 假数据：左半页当作有文字，右半页当作图片
      return (args.rect as { x: number }).x < 200
        ? { kind: "text", source: "layer", text: "Shares rose on Tuesday after an international trade deal.\n\nAnalysts were cautious." }
        : (args.rect as { y: number }).y > 400
          ? { kind: "ocr_unavailable", source: "ocr", text: "" }
          : { kind: "empty", source: "layer", text: "" };
    case "get_toc":
      return toc(args.issueId as number);
    case "get_article":
      return article(args.articleId as number);
    case "list_bookmarks":
      return bookmarks.filter((b) => !b.deleted).reverse();
    case "add_bookmark": {
      const a = article(args.articleId as number).record;
      const id = bookmarks.length + 1;
      bookmarks.push({
        id,
        article_id: a.id,
        issue_id: a.issue_id,
        pid: args.pid as string,
        name: (args.name as string) || null,
        date: a.article.issue_date,
        page_label: a.article.page_label,
        title: a.article.title,
        excerpt: a.article.paragraphs.find((p) => p.id === args.pid)?.text.slice(0, 90) ?? "",
      });
      return id;
    }
    case "delete_bookmark":
    case "restore_bookmark":
      bookmarks = bookmarks.map((b) =>
        b.id === args.id ? { ...b, deleted: command === "delete_bookmark" } : b,
      );
      return;
    case "get_issue_settings":
      return { ...issueValues.get(args.issueId as number) };
    case "set_issue_setting": {
      const values = { ...issueValues.get(args.issueId as number) };
      if (args.value === null) delete values[args.key as string];
      else values[args.key as string] = args.value;
      issueValues.set(args.issueId as number, values);
      return;
    }
    case "page_regions":
      return Array.from({ length: 8 }, (_, n) => {
        const a = article((args.issueId as number) * 1000 + n).record.article;
        const paragraphs = a.paragraphs.map((p, i) => ({ pid: p.id, regions: [region(n, i)] }));
        return {
          article_id: (args.issueId as number) * 1000 + n,
          regions: paragraphs.flatMap((p) => p.regions),
          paragraphs,
        };
      });
    case "save_progress": {
      const { articleId, pid, fraction, finished } = args as {
        articleId: number;
        pid: string | null;
        fraction: number;
        finished: boolean;
      };
      progress.set(articleId, { pid, fraction, finished });
      recent.unshift(articleId);
      return;
    }
    case "last_read": {
      const inIssue = (id: number) =>
        args.issueId == null || Math.floor(id / 1000) === args.issueId;
      // 预置的已读文章算作更早读的
      const id = recent.find(inIssue) ?? [...progress.keys()].find(inIssue);
      if (id === undefined) return null;
      const a = article(id);
      return {
        article_id: id,
        issue_id: a.record.issue_id,
        title: a.record.article.title,
        date: a.record.article.issue_date,
      };
    }
    case "import_pdfs":
      return [
        {
          file: "示例.pdf",
          status: "failed",
          issue_id: null,
          message: "缺少 pdfium.dll，请先运行 fetch-pdfium.ps1",
        },
      ];
    default:
      throw new Error(`假数据没有这个命令：${command}`);
  }
}
