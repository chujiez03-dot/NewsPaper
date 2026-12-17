<!--
  M5：一篇文章的划线和笔记。挂在阅读页旁边，只读正文 DOM，不改它。
  文章换了就整个重建（父组件按文章 {#key}）。
-->
<script lang="ts">
  import { onMount } from "svelte";
  import type { ArticleView, IssueView } from "../reader/types.ts";
  import AnnotationList from "./AnnotationList.svelte";
  import * as api from "./api.ts";
  import ColorSettings from "./ColorSettings.svelte";
  import { paragraphElements, pointAt, selectionPoints, type Anchor } from "./dom.ts";
  import MarkMenu from "./MarkMenu.svelte";
  import NoteBox from "./NoteBox.svelte";
  import { cleanTags, newNote, NOTE_COLOR, noteColor, noteSession, type NoteSession } from "./notes.ts";
  import { highlightCss, highlightName, rangesFor } from "./paint.ts";
  import { offerUndo, panel, takeUndo } from "./panel.svelte.ts";
  import PenBar from "./PenBar.svelte";
  import {
    absorb,
    colorForKey,
    hits,
    makeTarget,
    regionsOf,
    resolve,
    sameSpan,
    segments,
    targetOf,
    type Segment,
    type Span,
  } from "./range.ts";
  import Toolbar from "./Toolbar.svelte";
  import WordCard from "../learn/WordCard.svelte";
  import AiCard from "../learn/AiCard.svelte";
  import SplitCard from "../learn/SplitCard.svelte";
  import { ai, loadAi } from "../learn/state.svelte.ts";
  import { canSplit, singleWord } from "../learn/words.ts";
  import { isMark, type Annotation, type Color, type Mark, type Note, type RangeTarget } from "./types.ts";

  let {
    body,
    record,
    issue,
    seconds,
    copy,
    reveal,
  }: {
    /** 正文的 article 元素；它的父元素是滚动区 */
    body: HTMLElement | undefined;
    record: ArticleView["record"];
    issue: Pick<IssueView, "paper" | "volume" | "number">;
    /** 本篇已累计的阅读时长 */
    seconds: number;
    copy: (text: string) => void;
    /** 滚动或翻页到这个范围 */
    reveal: (range: Range) => void;
  } = $props();

  // 组件按文章重建，这里只取初值
  // svelte-ignore state_referenced_locally
  const article = record.article;
  const paragraphs = article.paragraphs;

  let colors = $state.raw<Color[]>([]);
  let own = $state.raw<Mark[]>([]);
  let orphans = $state.raw<(Mark | Note)[]>([]);
  let articleNotes = $state.raw<Note[]>([]);
  let issueNotes = $state.raw<Note[]>([]);
  let editing = $state.raw<{ title: string; quote?: string; session: NoteSession } | null>(null);
  let settingColors = $state(false);
  const penColor = $derived(
    panel.pen === null ? undefined : (colors.find((c) => c.id === panel.pen) ?? colors[0]),
  );
  let error = $state("");
  let tool = $state.raw<{ target: RangeTarget; anchor: Anchor } | null>(null);
  let menu = $state.raw<{ ids: string[]; anchor: Anchor } | null>(null);
  /** 查词卡（M6） */
  let card = $state.raw<{ word: string; offset: number; pid: string; anchor: Anchor } | null>(null);
  /** 拆句卡片（M6）：只用选中的这段文字 */
  let splitting = $state.raw<{ text: string; anchor: Anchor } | null>(null);
  /** 翻译卡片（M6）：只把选中的文字交给 AI */
  let translating = $state.raw<{ text: string; anchor: Anchor } | null>(null);

  function startTranslate() {
    if (!tool) return;
    translating = { text: tool.target.quote.replace(/\s+/g, " ").trim(), anchor: tool.anchor };
    tool = null;
    window.getSelection()?.removeAllRanges();
  }
  const toolWord = $derived(tool ? singleWord(tool.target.quote, tool.target.start.offset) : null);

  function startSplit() {
    if (!tool || !canSplit(tool.target.quote)) return;
    splitting = { text: tool.target.quote.replace(/\s+/g, " ").trim(), anchor: tool.anchor };
    tool = null;
    window.getSelection()?.removeAllRanges();
  }

  function lookup() {
    if (!tool || !toolWord) return;
    card = { word: toolWord.word, offset: toolWord.offset, pid: tool.target.start.paragraph_id, anchor: tool.anchor };
    tool = null;
    window.getSelection()?.removeAllRanges();
  }

  const placed = $derived(
    own.map((mark) => ({ mark, span: resolve(mark.target, paragraphs) })),
  );
  const live = $derived(
    placed
      .filter((p): p is { mark: Mark; span: Span } => p.span !== null)
      .sort((a, b) => a.span.start - b.span.start || a.span.startOffset - b.span.startOffset),
  );
  const stale = $derived(placed.filter((p) => !p.span).map((p) => p.mark));
  const menuMarks = $derived(
    (menu?.ids ?? []).flatMap((id) => own.filter((m) => m.id === id)),
  );

  $effect(() => {
    panel.live = live.length;
    panel.stale = stale.length + orphans.length;
  });

  // ---- 画高亮 ----

  const FLASH = "dub-flash";
  let drawn: { mark: Mark; segments: Segment[]; ranges: Range[] }[] = [];
  let names: string[] = [];
  let flashTimer: ReturnType<typeof setTimeout> | undefined;

  function rangesOf(parts: Segment[], found: Map<string, HTMLElement>): Range[] {
    return rangesFor(parts, (pid) => found.get(pid), () => document.createRange());
  }

  function clearPaint() {
    for (const name of names) CSS.highlights.delete(name);
    names = [];
  }

  function paint() {
    clearPaint();
    drawn = [];
    if (!body) return;
    const found = paragraphElements(body);
    const groups = new Map<number, Range[]>();
    for (const { mark, span } of live) {
      const parts = segments(span, paragraphs);
      const ranges = rangesOf(parts, found);
      drawn.push({ mark, segments: parts, ranges });
      let group = groups.get(mark.color.id);
      if (!group) groups.set(mark.color.id, (group = []));
      group.push(...ranges);
    }
    for (const [id, ranges] of groups) {
      names.push(highlightName(id));
      CSS.highlights.set(highlightName(id), new Highlight(...ranges));
    }
  }

  $effect(paint);

  // 段落节点被换掉（卸载后重新出现）时，原来的 Range 就失效了，要重画
  $effect(() => {
    const target = body;
    if (!target) return;
    const observer = new MutationObserver(paint);
    observer.observe(target, { childList: true, subtree: true, characterData: true });
    target.addEventListener("click", onclick);
    return () => {
      observer.disconnect();
      target.removeEventListener("click", onclick);
    };
  });

  const style = document.createElement("style");
  $effect(() => {
    // 删掉的颜色仍可能被旧标注用着
    style.textContent = `${highlightCss([...colors, ...own.map((m) => m.color)])}
*::highlight(${FLASH}) { background-color: rgb(255 140 0 / 0.7) }`;
  });

  function jump(mark: Mark) {
    const item = drawn.find((d) => d.mark.id === mark.id);
    if (!item?.ranges.length) return;
    reveal(item.ranges[0]);
    const flash = new Highlight(...item.ranges);
    flash.priority = 1;
    CSS.highlights.set(FLASH, flash);
    clearTimeout(flashTimer);
    flashTimer = setTimeout(() => CSS.highlights.delete(FLASH), 1500);
  }

  // ---- 读写 ----

  async function guard(work: Promise<unknown>): Promise<boolean> {
    try {
      await work;
      return true;
    } catch (e) {
      error = `标注出错了：${e}`;
      return false;
    }
  }

  let loads = 0;
  async function reload() {
    const mine = ++loads;
    await guard(
      api.articleAnnotations(record.id).then((result) => {
        if (mine !== loads) return;
        own = result.own;
        orphans = result.orphans;
        articleNotes = result.article_notes;
        issueNotes = result.issue_notes;
      }),
    );
  }

  /** 给选中的文字上色，返回这条划线。 */
  async function apply(color: Color): Promise<Mark | undefined> {
    if (!tool) return;
    let { target } = tool;
    tool = null;
    window.getSelection()?.removeAllRanges();
    // 写笔记用的类型不顶掉「上次用的颜色」
    if (color.name !== NOTE_COLOR) panel.lastColor = color.id;
    const span = resolve(target, paragraphs)!;
    // 同一类型（颜色）划到已经标过的地方 = 合进原来那条；不同类型各记各的
    const merged = absorb(span, ofColor(color.id));
    if (merged.hit.length) {
      target = targetOf(paragraphs, merged.span)!;
      return merge(merged.hit.map((p) => p.mark), target, color);
    }
    const now = new Date().toISOString();
    const mark: Mark = {
      schema_version: 1,
      id: crypto.randomUUID(),
      target,
      color,
      tags: [],
      note_markdown: null,
      source: {
        paper: issue.paper,
        date: article.issue_date,
        volume: issue.volume,
        number: issue.number,
        page_label: article.page_label,
        section: article.section,
        article_slug: article.slug,
        title: article.title,
        subtitle: article.subtitle,
        authors: article.authors,
        regions: regionsOf(paragraphs, target),
      },
      reading_seconds: seconds,
      created_at: now,
      updated_at: now,
      deleted_at: null,
      permalink: "",
    };
    if (!(await guard(api.saveAnnotation(mark)))) return;
    own = [...own, mark];
    return mark;
  }

  const ofColor = (id: number) => live.filter((p) => p.mark.color.id === id);

  /** 几条合成一条：笔记和标签都留下，其余的删掉。 */
  async function merge(marks: Mark[], target: RangeTarget, color: Color) {
    const keep = marks.find((m) => m.note_markdown) ?? marks[0];
    // 就一条、范围和颜色都没变：不用存
    const same = (a: RangeTarget) =>
      sameSpan(resolve(a, paragraphs)!, resolve(target, paragraphs)!);
    if (marks.length === 1 && keep.color.id === color.id && same(keep.target)) return keep;
    const next: Mark = {
      ...keep,
      target,
      color,
      tags: cleanTags(marks.flatMap((m) => m.tags)),
      note_markdown: marks.flatMap((m) => m.note_markdown ?? []).join("\n\n") || null,
      source: { ...keep.source, regions: regionsOf(paragraphs, target) },
      updated_at: new Date().toISOString(),
    };
    if (!(await guard(api.saveAnnotation(next)))) return;
    own = own.map((m) => (m.id === next.id ? next : m));
    for (const other of marks) {
      if (other.id !== next.id && (await guard(api.deleteAnnotation(other.id)))) drop(other.id);
    }
    return next;
  }

  async function recolor(mark: Mark, color: Color): Promise<Mark | undefined> {
    if (mark.color.id === color.id) return mark;
    // 改成的类型在这里已经有了：合在一起
    const span = live.find((p) => p.mark.id === mark.id)?.span;
    const others = span ? absorb(span, ofColor(color.id)) : undefined;
    if (span && others?.hit.length) {
      const union = absorb(others.span, [{ span }, ...others.hit]).span;
      const marks = [mark, ...others.hit.map((p) => p.mark)];
      return merge(marks, targetOf(paragraphs, union)!, color);
    }
    const next = { ...mark, color, updated_at: new Date().toISOString() };
    if (!(await guard(api.saveAnnotation(next)))) return;
    own = own.map((m) => (m.id === next.id ? next : m));
    return next;
  }

  function drop(id: string) {
    own = own.filter((m) => m.id !== id);
    orphans = orphans.filter((m) => m.id !== id);
    articleNotes = articleNotes.filter((m) => m.id !== id);
    issueNotes = issueNotes.filter((m) => m.id !== id);
  }

  /** 删划线时，和它叠在一起的同类型划线一起删（以前重复划出来的）。 */
  async function remove(item: Annotation) {
    menu = null;
    const found = live.find((p) => p.mark.id === item.id);
    const ids = found
      ? absorb(found.span, ofColor(found.mark.color.id)).hit.map((p) => p.mark.id)
      : [item.id];
    const done: string[] = [];
    for (const id of ids) {
      if (!(await guard(api.deleteAnnotation(id)))) continue;
      drop(id);
      done.push(id);
    }
    if (done.length) offerUndo(done);
  }

  // ---- 笔记 ----

  /** 存过的笔记放回对应的列表。 */
  function put(a: Annotation) {
    const into = <T extends Annotation>(list: T[]) =>
      list.some((m) => m.id === a.id)
        ? list.map((m) => (m.id === a.id ? (a as T) : m))
        : [...list, a as T];
    if (orphans.some((m) => m.id === a.id)) orphans = into(orphans);
    else if (isMark(a)) own = into(own);
    else if (a.target.scope === "article") articleNotes = into(articleNotes);
    else issueNotes = into(issueNotes);
  }

  function openNote(item: Annotation, stored = true) {
    menu = null;
    tool = null;
    window.getSelection()?.removeAllRanges();
    const titles = { range: "划线笔记", article: "本篇笔记", issue: "本期笔记" };
    editing = {
      title: titles[item.target.scope],
      quote: item.target.scope === "range" ? item.target.quote : undefined,
      session: noteSession(
        item,
        stored,
        { save: api.saveAnnotation, remove: api.deleteAnnotation },
        put,
        drop,
      ),
    };
  }

  const write = (scope: "article" | "issue") =>
    openNote(newNote(scope, article, issue, seconds), false);

  const defaultColor = () => colors.find((c) => c.id === panel.lastColor) ?? colors[0];

  /** 选中后点「写笔记」：已有划线就写在它上面，没有就先用上次的颜色划一条。 */
  async function noteSelection() {
    if (!tool) return;
    const span = resolve(tool.target, paragraphs)!;
    // 选在某条划线里面：直接写在它上面，不另划一条
    const color = noteColor(colors, defaultColor());
    const around = live.filter((p) => {
      const { span: union, hit } = absorb(span, [p]);
      return hit.length && sameSpan(union, p.span);
    });
    const inside = (around.find((p) => p.mark.color.id === color?.id) ?? around[0])?.mark;
    const mark = inside ?? (color && (await apply(color)));
    if (mark) openNote(mark);
  }

  // ---- 荧光笔和颜色 ----

  function startPen() {
    const color = defaultColor();
    if (!color) return;
    panel.pen = color.id;
    if (tool) void apply(color);
  }

  function pickPen(color: Color) {
    panel.pen = panel.lastColor = color.id;
  }

  /** 改颜色后重读：标注里带着颜色。 */
  async function changeColors(work: Promise<unknown>): Promise<string> {
    try {
      await work;
      colors = await api.listColors();
    } catch (e) {
      return `${e}`;
    }
    await reload();
    return "";
  }

  async function undo() {
    const ids = takeUndo();
    if (!ids.length) return;
    for (const id of ids) await guard(api.restoreAnnotation(id));
    await reload();
  }

  // ---- 选区和点击 ----

  /** 工具条摆在选区最后一行下面；选区翻出屏幕就不显示。 */
  function anchorFor(target: RangeTarget): Anchor | null {
    const span = resolve(target, paragraphs);
    if (!span || !body) return null;
    const view = body.parentElement!.getBoundingClientRect();
    const visible = rangesOf(segments(span, paragraphs), paragraphElements(body))
      .flatMap((range) => [...range.getClientRects()])
      .filter(
        (r) =>
          r.bottom > view.top && r.top < view.bottom && r.right > view.left && r.left < view.right,
      );
    const last = visible[visible.length - 1];
    return last ? { left: last.left, top: visible[0].top, bottom: last.bottom } : null;
  }

  function readSelection() {
    tool = null;
    const selection = window.getSelection();
    if (!body || !selection || selection.isCollapsed || !selection.rangeCount) return;
    const points = selectionPoints(body, selection.getRangeAt(0));
    const target = points && makeTarget(paragraphs, points.from, points.to);
    const anchor = target && anchorFor(target);
    if (!target || !anchor) return;
    tool = { target, anchor };
    menu = null;
  }

  /** 荧光笔模式下松开鼠标就涂上。 */
  function paintSelection() {
    readSelection();
    if (tool && penColor) void apply(penColor);
  }

  let pressing = false;
  let timer: ReturnType<typeof setTimeout> | undefined;
  function readSoon(ms: number) {
    clearTimeout(timer);
    timer = setTimeout(readSelection, ms);
  }

  const inPopup = (e: Event) =>
    e.target instanceof Element && e.target.closest("[data-annotate-popup]") !== null;

  function onpointerdown(e: PointerEvent) {
    if (inPopup(e)) return;
    pressing = true;
    tool = null;
    menu = null;
    card = null;
    splitting = null;
    translating = null;
  }
  function onpointerup(e: PointerEvent) {
    pressing = false;
    if (inPopup(e)) return;
    if (penColor && e.button === 0) {
      clearTimeout(timer);
      timer = setTimeout(paintSelection);
    } else readSoon(0);
  }
  // 荧光笔模式下不弹工具条
  const onselectionchange = () => !pressing && !penColor && readSoon(120);
  function onscroll(e: Event) {
    if (inPopup(e)) return;
    menu = null;
    if (tool) readSoon(60);
  }

  function onclick(e: MouseEvent) {
    if (!body || !window.getSelection()?.isCollapsed) return;
    if ((e.target as Element).closest("button")) return;
    const at = pointAt(body, e.clientX, e.clientY);
    if (!at) return;
    const { clientX: x, clientY: y } = e;
    const inside = (r: DOMRect) =>
      x >= r.left - 2 && x <= r.right + 2 && y >= r.top - 2 && y <= r.bottom + 2;
    // 插入点会吸到最近的字上，点在行尾空白处不能算点中
    const found = hits(drawn, at).filter((d) =>
      d.ranges.some((range) => [...range.getClientRects()].some(inside)),
    );
    if (found.length) {
      menu = { ids: found.map((d) => d.mark.id), anchor: { left: x, top: y - 14, bottom: y + 14 } };
    }
  }

  function onkeydown(e: KeyboardEvent) {
    if (e.ctrlKey || e.altKey || e.metaKey) return;
    // 笔记框和颜色设置开着时按键归它们
    if (editing || settingColors) return;
    if (e.key === "Escape") {
      if (!menu && !tool) panel.pen = null;
      menu = null;
      if (tool) window.getSelection()?.removeAllRanges();
      tool = null;
      return;
    }
    if ((e.target as Element).closest?.("input, select, textarea")) return;
    if (document.querySelector('[role="dialog"]:not([data-annotate-popup])')) return;
    const color = colorForKey(colors, e.key);
    if (!color) return;
    readSelection();
    if (tool) void apply(color);
    else if (menuMarks[0]) {
      void recolor(menuMarks[0], color);
      menu = null;
    } else if (penColor) pickPen(color);
    else return;
    e.preventDefault();
  }

  onMount(() => {
    document.head.append(style);
    void reload();
    void loadAi();
    void guard(api.listColors().then((list) => (colors = list)));
    return () => {
      clearTimeout(timer);
      clearTimeout(flashTimer);
      clearPaint();
      CSS.highlights.delete(FLASH);
      style.remove();
      panel.live = 0;
      panel.stale = 0;
    };
  });
</script>

<svelte:window
  {onkeydown}
  onscrollcapture={onscroll}
  onresize={() => tool && readSoon(60)}
  onpointerdowncapture={onpointerdown}
  onpointerupcapture={onpointerup}
  onpointercancelcapture={() => (pressing = false)}
/>
<svelte:document {onselectionchange} />

{#if panel.open}
  <AnnotationList
    live={live.map((p) => p.mark)}
    {stale}
    {orphans}
    {articleNotes}
    {issueNotes}
    {jump}
    remove={(item) => void remove(item)}
    edit={(item) => openNote(item)}
    {write}
    pen={startPen}
    settings={() => (settingColors = true)}
    {copy}
    close={() => (panel.open = false)}
  />
{/if}

{#if tool}
  {@const quote = tool.target.quote}
  <Toolbar
    {colors}
    anchor={tool.anchor}
    pick={(color) => void apply(color)}
    copy={() => {
      copy(quote);
      tool = null;
      window.getSelection()?.removeAllRanges();
    }}
    note={() => void noteSelection()}
    pen={startPen}
    lookup={toolWord ? lookup : null}
    split={canSplit(tool.target.quote) ? startSplit : null}
    translate={startTranslate}
    aiOn={ai.configured}
  />
{/if}

{#if card}
  {#key card}
    <WordCard
      word={card.word}
      spot={{ articleId: record.id, pid: card.pid, offset: card.offset }}
      anchor={card.anchor}
      close={() => (card = null)}
    />
  {/key}
{/if}

{#if splitting}
  {#key splitting}
    <SplitCard
      text={splitting.text}
      articleId={record.id}
      anchor={splitting.anchor}
      close={() => (splitting = null)}
    />
  {/key}
{/if}

{#if translating}
  {#key translating}
    <AiCard
      text={translating.text}
      articleId={record.id}
      anchor={translating.anchor}
      close={() => (translating = null)}
    />
  {/key}
{/if}

{#if menu && menuMarks.length}
  <MarkMenu
    marks={menuMarks}
    {colors}
    anchor={menu.anchor}
    recolor={(mark, color) => void recolor(mark, color)}
    remove={(mark) => void remove(mark)}
    note={(mark) => openNote(mark)}
    close={() => (menu = null)}
  />
{/if}

{#if penColor}
  <PenBar {colors} current={penColor.id} pick={pickPen} exit={() => (panel.pen = null)} />
{/if}

{#if editing}
  {#key editing}
    <NoteBox
      title={editing.title}
      quote={editing.quote}
      session={editing.session}
      close={() => (editing = null)}
    />
  {/key}
{/if}

{#if settingColors}
  <ColorSettings
    {colors}
    save={(color) => changeColors(api.saveColor(color))}
    remove={(id) => changeColors(api.deleteColor(id))}
    close={() => (settingColors = false)}
  />
{/if}

{#if error || panel.undo.length}
  <div class="toast" role="status" data-annotate-popup>
    {#if error}
      <span>{error}</span>
      <button onclick={() => (error = "")}>关闭</button>
    {:else}
      {@const count = panel.undo.reduce((n, u) => n + u.ids.length, 0)}
      <span>已删除标注{count > 1 ? `（${count} 条）` : ""}</span>
      <button class="primary" onclick={() => void undo()}>撤销</button>
    {/if}
  </div>
{/if}

<style>
  .toast {
    position: fixed;
    z-index: 16;
    left: 50%;
    bottom: 16px;
    transform: translateX(-50%);
    display: flex;
    align-items: center;
    gap: 12px;
    width: max-content;
    max-width: calc(100vw - 16px);
    padding: 8px 12px;
    background: var(--panel);
    border: 1px solid var(--line);
    border-radius: 10px;
    box-shadow: 0 4px 16px rgb(0 0 0 / 0.3);
  }
</style>
