// 开发专用假数据，只在普通浏览器里用，词条和句子全部编造。

import { call as reader } from "../reader/mock.ts";
import type { ArticleView } from "../reader/types.ts";
import type { Entry, Segment, LookupView, VocabContext, VocabItem, VocabWord } from "./types.ts";

const entry = (word: string, translation: string, frequency: Entry["frequency"], collins = 0): Entry => ({
  word,
  phonetic: "ˈfeɪki",
  translation,
  definition: `made-up definition of ${word}`,
  collins,
  exams: collins ? ["高考", "四级"] : [],
  frequency,
});

const WORDS: Record<string, Entry> = Object.fromEntries(
  [
    entry("tide", "n. 潮汐；趋势\nv. 随潮漂流", "medium", 3),
    entry("harbor", "n. 港口；避难所\nv. 怀有", "common", 4),
    entry("ferry", "n. 渡船；渡口\nv. 摆渡", "medium", 2),
    entry("pier", "n. 码头；桥墩", "rare", 1),
    entry("hire", "vt. 雇用；租用\nn. 租金", "common", 3),
    entry("lantern", "n. 灯笼；提灯", "rare"),
  ].map((e) => [e.word, e]),
);
const FORMS: Record<string, string> = { hired: "hire", hiring: "hire", ferries: "ferry", piers: "pier" };

let words: VocabWord[] = [];
const contexts = new Map<number, VocabContext[]>();
let serial = 0;

const now = () => new Date().toISOString();

function record(lemma: string, meaning: string | null, count: boolean): VocabWord {
  let w = words.find((x) => x.lemma === lemma);
  if (!w) {
    w = {
      id: ++serial, lemma, meaning, lookup_count: 0, in_book: false, ease: 2.5,
      interval_days: 0, repetitions: 0, due_at: null, created_at: now(),
    };
    words.push(w);
  }
  if (count) w.lookup_count += 1;
  return w;
}

function sentence(text: string, offset: number): string {
  const parts = text.match(/[^.?!]+[.?!]?/g) ?? [text];
  let at = 0;
  for (const p of parts) {
    at += p.length;
    if (offset < at) return p.trim();
  }
  return text;
}

const item = (w: VocabWord): VocabItem => ({ word: w, context: contexts.get(w.id)?.[0] ?? null });

/** 假的拆句：只认 which / but / once / 分号，只为看界面；真实规则在 crates/learn */
function fakeSplit(text: string): Segment[] {
  const parts = text.split(/(?<=,|;)(?= (?:which|but)\b)|(?<=;)|(?= once )/);
  if (parts.length < 2) return [{ text, level: 0, kind: "main" }];
  return parts.map((t, i) => ({
    text: t,
    level: /^ ?(which|once)\b/.test(t) ? 1 : 0,
    kind: i === 0 ? "main" : /^ ?(which|once)\b/.test(t) ? "clause" : "coordinate",
  }));
}

// 地址后加 ?ai 当作已配置 AI，?ai&aifail 让请求失败；只为看界面
const flags = new URLSearchParams(location.search);
const cancelled = new Set<number>();

async function fakeAi(id: number, text: string, what: string): Promise<unknown> {
  await new Promise((r) => setTimeout(r, 1500));
  if (cancelled.delete(id)) return { status: "cancelled" };
  if (flags.has("aifail")) return { status: "failed", message: "没有网络，请检查网络后重试" };
  return { status: "ok", text: `（假数据的${what}）${text.slice(0, 40)}……\n第二行：这里是编造的内容。` };
}

export async function call(command: string, args: Record<string, unknown>): Promise<unknown> {
  switch (command) {
    case "ai_status":
      return { configured: flags.has("ai") };
    case "translate_selection":
      return fakeAi(args.id as number, args.text as string, "译文");
    case "explain_sentence":
      return fakeAi(args.id as number, args.text as string, "讲解");
    case "cancel_ai":
      cancelled.add(args.id as number);
      return;
    case "split_text":
      return [fakeSplit(args.text as string)];
    case "lookup_word": {
      const raw = (args.word as string).toLowerCase();
      const lemma = FORMS[raw] ?? raw;
      const found = WORDS[lemma];
      const view: LookupView = { installed: true, lookup: null, word: null };
      if (!found) return view;
      view.lookup = { entry: found, surface: lemma === raw ? null : entry(raw, "（原词的过去式）", "rare") };
      view.word = { ...record(lemma, found.translation, true) };
      return view;
    }
    case "add_word": {
      const n = args.word as { article_id: number; pid: string; offset: number; surface: string; lemma: string; meaning: string | null };
      const view = (await reader("get_article", { articleId: n.article_id })) as ArticleView;
      const p = view.record.article.paragraphs.find((x) => x.id === n.pid)!;
      const w = record(n.lemma, n.meaning, false);
      w.in_book = true;
      w.due_at ??= now();
      const list = contexts.get(w.id) ?? [];
      const text = sentence(p.text, n.offset);
      if (!list.some((c) => c.sentence === text)) {
        const a = view.record.article;
        list.unshift({
          surface: n.surface, sentence: text, article_id: view.record.id, issue_id: view.record.issue_id,
          pid: n.pid, created_at: now(),
          source: {
            paper: "示例日报", date: a.issue_date, volume: null, number: null, page_label: a.page_label,
            section: a.section, article_slug: a.slug, title: a.title, subtitle: null, authors: [], regions: [],
          },
        });
        contexts.set(w.id, list);
      }
      return w.id;
    }
    case "remove_word":
    case "restore_word":
      words.find((w) => w.id === args.id)!.in_book = command === "restore_word";
      return;
    case "vocab_page": {
      const q = args.query as { keyword: string; offset: number; limit: number };
      const k = q.keyword.trim().toLowerCase();
      const book = words.filter((w) => w.in_book).reverse();
      const hit = book.filter((w) => !k || w.lemma.includes(k) || (w.meaning ?? "").includes(k));
      return {
        total: hit.length,
        due: book.filter((w) => w.due_at && Date.parse(w.due_at) <= Date.now()).length,
        items: hit.slice(q.offset, q.offset + q.limit).map(item),
      };
    }
    case "vocab_contexts":
      return contexts.get(args.id as number) ?? [];
    case "due_words":
      return words
        .filter((w) => w.in_book && w.due_at && Date.parse(w.due_at) <= Date.now())
        .slice(0, args.limit as number)
        .map(item);
    case "review_word": {
      const w = words.find((x) => x.id === args.id)!;
      const days = args.grade === "again" ? 0 : args.grade === "hard" ? 1 : 3;
      w.repetitions = args.grade === "again" ? 0 : w.repetitions + 1;
      w.interval_days = days;
      w.due_at = new Date(Date.now() + (days ? days * 86_400_000 : 600_000)).toISOString();
      return;
    }
  }
  throw new Error(`假数据里没有命令 ${command}`);
}

// 地址后加 ?seed 预放几个生词（没有原句）
if (new URLSearchParams(location.search).has("seed")) {
  for (const lemma of Object.keys(WORDS)) {
    const w = record(lemma, WORDS[lemma].translation, false);
    w.in_book = true;
    w.due_at = now();
    w.lookup_count = 2;
  }
}
