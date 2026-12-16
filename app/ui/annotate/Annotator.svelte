<!--
  M5：一篇文章的划线。挂在阅读页旁边，只读正文 DOM，不改它。
  文章换了就整个重建（父组件按文章 {#key}）。
-->
<script lang="ts">
  import { onMount } from "svelte";
  import type { ArticleView, IssueView } from "../reader/types.ts";
  import AnnotationList from "./AnnotationList.svelte";
  import * as api from "./api.ts";
  import { paragraphElements, pointAt, selectionPoints, type Anchor } from "./dom.ts";
  import MarkMenu from "./MarkMenu.svelte";
  import { highlightCss, highlightName, rangesFor } from "./paint.ts";
  import { offerUndo, panel, takeUndo } from "./panel.svelte.ts";
  import {
    colorForKey,
    hits,
    makeTarget,
    regionsOf,
    resolve,
    sameSpan,
    segments,
    type Segment,
    type Span,
  } from "./range.ts";
  import Toolbar from "./Toolbar.svelte";
  import type { Color, Mark, RangeTarget } from "./types.ts";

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
  let orphans = $state.raw<Mark[]>([]);
  let error = $state("");
  let tool = $state.raw<{ target: RangeTarget; anchor: Anchor } | null>(null);
  let menu = $state.raw<{ ids: string[]; anchor: Anchor } | null>(null);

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
      }),
    );
  }

  async function apply(color: Color) {
    if (!tool) return;
    const { target } = tool;
    tool = null;
    window.getSelection()?.removeAllRanges();
    const span = resolve(target, paragraphs)!;
    // 同一段文字再上色 = 改色，不叠两条
    const same = live.find((p) => sameSpan(p.span, span));
    if (same) return recolor(same.mark, color);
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
    if (await guard(api.saveAnnotation(mark))) own = [...own, mark];
  }

  async function recolor(mark: Mark, color: Color) {
    if (mark.color.id === color.id) return;
    const next = { ...mark, color, updated_at: new Date().toISOString() };
    if (await guard(api.saveAnnotation(next))) {
      own = own.map((m) => (m.id === next.id ? next : m));
    }
  }

  async function remove(mark: Mark) {
    menu = null;
    if (!(await guard(api.deleteAnnotation(mark.id)))) return;
    own = own.filter((m) => m.id !== mark.id);
    orphans = orphans.filter((m) => m.id !== mark.id);
    offerUndo(mark.id);
  }

  async function undo() {
    const id = takeUndo();
    if (id && (await guard(api.restoreAnnotation(id)))) await reload();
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
  }
  function onpointerup(e: PointerEvent) {
    pressing = false;
    if (!inPopup(e)) readSoon(0);
  }
  const onselectionchange = () => !pressing && readSoon(120);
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
    if (e.key === "Escape") {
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
    } else return;
    e.preventDefault();
  }

  onMount(() => {
    document.head.append(style);
    void reload();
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
    {jump}
    remove={(mark) => void remove(mark)}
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
  />
{/if}

{#if menu && menuMarks.length}
  <MarkMenu
    marks={menuMarks}
    {colors}
    anchor={menu.anchor}
    recolor={(mark, color) => void recolor(mark, color)}
    remove={(mark) => void remove(mark)}
    close={() => (menu = null)}
  />
{/if}

{#if error || panel.undo.length}
  <div class="toast" role="status" data-annotate-popup>
    {#if error}
      <span>{error}</span>
      <button onclick={() => (error = "")}>关闭</button>
    {:else}
      <span>已删除标注{panel.undo.length > 1 ? `（${panel.undo.length} 条）` : ""}</span>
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
