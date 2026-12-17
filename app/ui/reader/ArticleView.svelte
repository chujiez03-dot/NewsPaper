<script lang="ts">
  import Icon from "../icons/Icon.svelte";
  import { onMount, tick } from "svelte";
  import Annotator from "../annotate/Annotator.svelte";
  import { fileSrc, saveProgress } from "./api.ts";
  import { copyText } from "./copy.ts";
  import ImageZoom from "./ImageZoom.svelte";
  import {
    covers,
    PAGE_GAP,
    pagedFraction,
    pageCount,
    pageOf,
    pidOnPage,
    type Span,
  } from "./paged.ts";
  import {
    anchorOf,
    currentPid,
    fractionOf,
    isFinished,
    resumePid,
    type Box,
    type Place,
  } from "./progress.ts";
  import type { ArticleEntry, ArticleView, Figure, IssueView } from "./types.ts";

  let {
    view,
    next,
    marker,
    openNext,
    openOriginal,
    at,
    issue,
    copySource,
    alwaysTools,
    bookmarked,
    toggleBookmark,
    images,
    paged,
    onPlace,
    onFinished,
  }: {
    view: ArticleView;
    next: ArticleEntry | null;
    marker: boolean;
    openNext: (article: ArticleEntry) => void;
    /** 给了插图就翻到它那一版 */
    openOriginal: (figure?: Figure) => void;
    issue: IssueView;
    copySource: boolean;
    alwaysTools: boolean;
    /** 已加书签的段落 */
    bookmarked: Set<string>;
    toggleBookmark: (pid: string) => void;
    images: "all" | "lead" | "none";
    paged: boolean;
    /** 当前段落变了（分屏里的原版跟着走） */
    onPlace: (pid: string | null) => void;
    onFinished: (articleId: number) => void;
    /** 从原版回来或点原版进来时要停的位置；不给就按阅读进度 */
    at?: Place;
  } = $props();

  // 组件按文章重建（父级 {#key}），这里只取初值
  // svelte-ignore state_referenced_locally
  const { record, progress, issue_dir } = view;
  const article = record.article;
  // svelte-ignore state_referenced_locally
  const start = at;
  const resume = start === undefined ? resumePid(progress) : null;
  const figuresAfter = $derived.by(() => {
    const map = new Map<string | null, Figure[]>();
    for (const f of article.figures) {
      if (images === "none" || (images === "lead" && !f.is_lead)) continue;
      map.set(f.after_paragraph, [...(map.get(f.after_paragraph) ?? []), f]);
    }
    return map;
  });

  /** 点过的段落：显示它的按钮，Ctrl+D 也加在它上面 */
  let selected = $state<string | null>(null);
  let copied = $state<string | null>(null);
  let zoomed = $state<Figure | null>(null);

  function clip(text: string): Promise<void> {
    const source = copySource
      ? { paper: issue.paper, date: article.issue_date, page: article.page_label, title: article.title }
      : null;
    return navigator.clipboard.writeText(copyText(text, source));
  }

  async function copy(pid: string, text: string) {
    await clip(text);
    copied = pid;
    setTimeout(() => copied === pid && (copied = null), 1500);
  }

  function select(pid: string) {
    // 拖选文字不算点段落
    if (window.getSelection()?.toString()) return;
    selected = pid;
    onPlace(pid);
  }

  /** 分页时的页号和总页数 */
  let page = $state(0);
  let pages = $state(1);
  const step = () => scroller.clientWidth + PAGE_GAP;
  const currentPage = () => Math.round(scroller.scrollLeft / step());

  /** 元素的第一块和最后一块在第几页。跨页的段落有多块。 */
  function pagesOf(el: HTMLElement): { first: number; last: number } {
    const base = scroller.getBoundingClientRect().left - scroller.scrollLeft;
    const rects = el.getClientRects();
    const at = (r: DOMRect) => pageOf(r.left - base, scroller.clientWidth);
    return { first: at(rects[0]), last: at(rects[rects.length - 1]) };
  }

  const spans = (): Span[] =>
    [...body.querySelectorAll<HTMLElement>("[data-pid]")].map((el) => ({
      pid: el.dataset.pid!,
      ...pagesOf(el),
    }));

  function goPage(n: number) {
    const total = pageCount(scroller.scrollWidth, scroller.clientWidth);
    scroller.scrollLeft = Math.min(total - 1, Math.max(0, n)) * step();
  }

  const turn = (by: number) => goPage(currentPage() + by);

  function onkeydown(e: KeyboardEvent) {
    if (!paged || e.ctrlKey || e.altKey || e.metaKey) return;
    if (document.querySelector('[role="dialog"]')) return;
    const target = e.target as HTMLElement;
    if (target.closest("input, select, textarea")) return;
    if (e.key === "ArrowRight" || e.key === "PageDown") turn(1);
    else if (e.key === "ArrowLeft" || e.key === "PageUp") turn(-1);
    // 焦点在按钮上时空格是按按钮
    else if (e.key === " " && !target.closest("button")) turn(e.shiftKey ? -1 : 1);
    else if (e.key === "Home") goPage(0);
    else if (e.key === "End") goPage(Infinity);
    else return;
    e.preventDefault();
  }

  let turned = 0;
  function onwheel(e: WheelEvent) {
    if (!paged || e.ctrlKey || !e.deltaY || Date.now() - turned < 250) return;
    turned = Date.now();
    turn(Math.sign(e.deltaY));
  }

  /** 分页时底栏按钮作用的段落：点过且在本页的，否则本页的段落。 */
  let barPid = $state<string | null>(null);
  const barText = $derived(article.paragraphs.find((p) => p.id === barPid)?.text);

  /** Ctrl+D 加书签的段落：点过且还在屏幕上的那段，否则当前段。 */
  export function bookmarkTarget(): string | null {
    if (paged) {
      const list = spans();
      const at = currentPage();
      const chosen = list.find((s) => s.pid === selected && covers(s, at));
      return chosen?.pid ?? pidOnPage(list, at) ?? list[0]?.pid ?? null;
    }
    const all = boxes();
    const chosen = all.find(
      (b) => b.pid === selected && b.bottom > 0 && b.top < scroller.clientHeight,
    );
    return chosen?.pid ?? currentPid(all, scroller.scrollTop) ?? all[0]?.pid ?? null;
  }

  let scroller: HTMLDivElement;
  let body = $state.raw() as HTMLElement;
  let anchor: { pid: string; offset: number } | null = null;
  let timer: ReturnType<typeof setTimeout> | undefined;
  let pending: (() => void) | null = null;
  /** 上次记位置时的版面尺寸，用来区分重排和滚动 */
  let shape = "";
  const shapeNow = () =>
    `${paged},${scroller.scrollWidth},${body.offsetHeight},${scroller.clientWidth},${scroller.clientHeight}`;

  const element = (pid: string) => body.querySelector<HTMLElement>(`[data-pid="${pid}"]`);

  function boxes(): Box[] {
    const base = scroller.getBoundingClientRect().top;
    return [...body.querySelectorAll<HTMLElement>("[data-pid]")].map((el) => {
      const r = el.getBoundingClientRect();
      return { pid: el.dataset.pid!, top: r.top - base, bottom: r.bottom - base };
    });
  }

  /** 当前位置（回来时用）和当前段落（原版里高亮）。 */
  export function position(): { place: Place; pid: string | null } {
    if (paged) {
      const pid = currentPage() > 0 ? bookmarkTarget() : null;
      return { place: pid ? { pid, offset: 0 } : null, pid };
    }
    const all = boxes();
    return {
      place: anchorOf(all, scroller.scrollTop),
      pid: currentPid(all, scroller.scrollTop),
    };
  }

  /** 标注列表里点「定位」：翻到或滚到那个范围。 */
  function reveal(range: Range) {
    const rect = range.getClientRects()[0];
    if (!rect) return;
    const box = scroller.getBoundingClientRect();
    if (paged) goPage(pageOf(rect.left - box.left + scroller.scrollLeft, scroller.clientWidth));
    else scroller.scrollTop += rect.top - box.top - scroller.clientHeight / 3;
  }

  function flush() {
    clearTimeout(timer);
    pending?.();
    pending = null;
  }

  /** 记下当前位置，稍后写库（离开页面时立即写）。 */
  function remember() {
    // 重排后迟到的滚动事件：先回到原段落，别拿偏掉的位置当锚点
    if (shape && shape !== shapeNow()) keepPlace();
    shape = shapeNow();
    let fraction: number;
    if (paged) {
      // 焦点、拖选可能让横向停在两页中间
      const at = currentPage();
      if (Math.abs(scroller.scrollLeft - at * step()) > 1) goPage(at);
      page = at;
      pages = pageCount(scroller.scrollWidth, scroller.clientWidth);
      const pid = at > 0 ? pidOnPage(spans(), at) : null;
      anchor = pid ? { pid, offset: 0 } : null;
      fraction = pagedFraction(at, pages);
    } else {
      anchor = anchorOf(boxes(), scroller.scrollTop);
      fraction = fractionOf(scroller.scrollTop, scroller.scrollHeight, scroller.clientHeight);
    }
    barPid = bookmarkTarget();
    onPlace(barPid);
    const pid = anchor?.pid ?? null;
    if (isFinished(fraction)) onFinished(record.id);
    pending = () => void saveProgress(record.id, pid, fraction, isFinished(fraction));
    clearTimeout(timer);
    timer = setTimeout(flush, 600);
  }

  /** 字号、缩放、窗口宽度变化后回到原来那一段。 */
  function keepPlace() {
    shape = shapeNow();
    const el = anchor && element(anchor.pid);
    if (paged) {
      scroller.scrollTop = 0;
      const at = currentPage();
      // 本页还看得到这一段就不动
      if (el && !covers({ pid: "", ...pagesOf(el) }, at)) goPage(pagesOf(el).first);
      else goPage(at);
      page = currentPage();
      pages = pageCount(scroller.scrollWidth, scroller.clientWidth);
      return;
    }
    scroller.scrollLeft = 0;
    if (!anchor || !el) return;
    const top = el.getBoundingClientRect().top - scroller.getBoundingClientRect().top;
    scroller.scrollTop += top - anchor.offset;
  }

  // 改排版、图片、翻页方式后正文重排，但外框大小可能没变，要自己回到原处
  const reflow = () => void tick().then(() => scroller && keepPlace());
  $effect(() => {
    void [paged, images, alwaysTools];
    reflow();
  });

  onMount(() => {
    let observer: ResizeObserver | undefined;
    let alive = true;
    void tick().then(() => {
      if (!alive) return;
      scroller.focus({ preventScroll: true });
      const mark = resume && (body.querySelector<HTMLElement>(".marker") ?? element(resume));
      const target = start && element(start.pid);
      if (paged) {
        const goal = target || mark;
        if (goal) goPage(pagesOf(goal).first);
      } else {
        if (mark) mark.scrollIntoView();
        if (start && target) {
          target.scrollIntoView();
          scroller.scrollTop -= start.offset;
        }
      }
      remember();
      observer = new ResizeObserver(keepPlace);
      observer.observe(body);
      observer.observe(scroller);
      // 字号、行距等写在根元素的样式上
      styles.observe(document.documentElement, { attributes: true, attributeFilter: ["style"] });
    });
    const styles = new MutationObserver(reflow);
    return () => {
      alive = false;
      observer?.disconnect();
      styles.disconnect();
      flush();
    };
  });
</script>

<svelte:window onpagehide={flush} {onkeydown} />

{#snippet figures(after: string | null)}
  {#each figuresAfter.get(after) ?? [] as f (f.id)}
    <figure>
      <button class="zoom" aria-label="放大图片" onclick={() => (zoomed = f)}>
        <img
          src={fileSrc(issue_dir, f.path)}
          width={f.width_px}
          height={f.height_px}
          alt=""
          loading={paged ? "eager" : "lazy"}
          decoding="async"
          onload={() => paged && keepPlace()}
        />
      </button>
      {#if f.caption || f.credit}
        <figcaption>{f.caption ?? ""} <small>{f.credit ?? ""}</small></figcaption>
      {/if}
    </figure>
  {/each}
{/snippet}

<div class="outer">
<div class="view" class:paged {onwheel}>
<div class="frame">
{#if paged}
  <button class="edge" aria-label="上一页" onclick={() => turn(-1)} disabled={page <= 0}><Icon name="left" size="1em" /></button>
{/if}
<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
<div class="scroller" tabindex="0" bind:this={scroller} onscroll={remember}>
  <article lang="en" bind:this={body}>
    <h1>{article.title}</h1>
    {#if article.subtitle}<p class="subtitle">{article.subtitle}</p>{/if}
    <p class="meta">
      {article.authors.length ? `By ${article.authors.join(", ")} · ` : ""}{article.issue_date} ·
      {article.page_label} · {article.section}
    </p>
    {#if article.confidence < 0.7}
      <p class="warning" lang="zh-CN">
        <Icon name="dot" size="0.7em" /> 排版可能有误，可对照原版。
        <button onclick={() => openOriginal()}>看原版</button>
      </p>
    {/if}
    {@render figures(null)}
    {#each article.paragraphs as p (p.id)}
      {#if marker && p.id === resume}
        <div class="marker" lang="zh-CN">— 上次读到这里 —</div>
      {/if}
      <!-- 段落元素里只能有 Paragraph.text，不能加空白或按钮（标注按偏移定位） -->
      <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
      <div
        class="block"
        class:active={selected === p.id}
        class:always={alwaysTools}
        class:bookmarked={bookmarked.has(p.id)}
        onclick={() => select(p.id)}
      >
        {#if p.kind === "subhead"}
          <h2 data-pid={p.id}>{p.text}</h2>
        {:else if p.kind === "pull_quote"}
          <blockquote data-pid={p.id}>{p.text}</blockquote>
        {:else if p.kind === "list_item"}
          <ul><li data-pid={p.id}>{p.text}</li></ul>
        {:else}
          <p data-pid={p.id}>{p.text}</p>
        {/if}
        <div class="tools" lang="zh-CN">
          <button onclick={() => void copy(p.id, p.text)}>
            <Icon name={copied === p.id ? "check" : "copy"} />
            {copied === p.id ? "已复制" : "复制"}
          </button>
          <button onclick={() => toggleBookmark(p.id)}>
            <Icon name="bookmark" filled={bookmarked.has(p.id)} />
            {bookmarked.has(p.id) ? "删书签" : "加书签"}
          </button>
        </div>
      </div>
      {@render figures(p.id)}
    {/each}
    {#if next}
      <button class="primary next" onclick={() => openNext(next)}>下一篇：{next.title}</button>
    {/if}
  </article>
</div>
{#if paged}
  <button class="edge" aria-label="下一页" onclick={() => turn(1)} disabled={page >= pages - 1}><Icon name="right" size="1em" /></button>
{/if}
</div>
{#if paged}
  <div class="bar">
    <span>第 {page + 1} / {pages} 页</span>
    {#if barPid && barText && (alwaysTools || selected === barPid)}
      <button onclick={() => void copy(barPid!, barText)}>
        {copied === barPid ? "已复制" : "复制本段"}
      </button>
      <button onclick={() => toggleBookmark(barPid!)}>
        {bookmarked.has(barPid) ? "删书签" : "加书签"}
      </button>
    {/if}
  </div>
{/if}
</div>
<Annotator
  {body}
  record={view.record}
  {issue}
  seconds={progress?.total_seconds ?? 0}
  copy={(text) => void clip(text)}
  {reveal}
/>
</div>

{#if zoomed}
  <ImageZoom
    src={fileSrc(issue_dir, zoomed.path)}
    width={zoomed.width_px}
    caption={zoomed.caption}
    close={() => (zoomed = null)}
    original={() => openOriginal(zoomed!)}
  />
{/if}

<style>
  .view,
  .frame {
    display: flex;
    min-height: 0;
    min-width: 0;
  }
  .outer {
    display: flex;
    height: 100%;
    min-height: 0;
    min-width: 0;
  }
  .view {
    flex: 1;
    height: 100%;
    flex-direction: column;
  }
  .frame {
    flex: 1;
    justify-content: center;
    gap: 12px;
  }
  .scroller {
    flex: 1;
    min-width: 0;
    /* 整个阅读区拿焦点是为了键盘滚动和翻页，不画框 */
    outline: none;
    container-type: inline-size;
    height: 100%;
    overflow-y: auto;
    overflow-anchor: none;
  }
  article {
    max-width: var(--reader-column, 32em);
    margin: 0 auto;
    padding: 12px var(--reader-gutter, 20px) 40vh;
    font-family: var(--reader-font, serif);
    font-size: var(--reader-font-size, 22px);
    line-height: var(--reader-line-height, 1.6);
    overflow-wrap: break-word;
  }
  article :global(:is(p, h2, blockquote, ul)) {
    margin-block: var(--reader-para-gap, 1em);
  }
  /* 中文夹在英文正文里时行高不低于 1.8 */
  article :global(:lang(zh)) {
    line-height: max(1.8, var(--reader-line-height, 1.6));
  }
  article :global(p) {
    text-wrap: pretty;
  }
  h1 {
    margin-block: 0.4em 0.3em;
    line-height: 1.25;
    font-size: 1.6em;
    font-weight: 600;
    text-wrap: balance;
  }
  h2 {
    font-size: 1.15em;
    font-weight: 600;
    line-height: 1.35;
    text-wrap: balance;
  }
  .subtitle {
    font-size: 1.1em;
    font-style: italic;
    color: var(--muted);
  }
  /* 作者行：小字、略加字距，下面一条细线与正文隔开 */
  .meta {
    margin-block: 0.4em 1.2em;
    padding-bottom: 0.7em;
    border-bottom: 1px solid var(--line);
    font-family: var(--font-ui);
    font-size: 0.7em;
    letter-spacing: 0.04em;
    line-height: 1.5;
    color: var(--muted);
  }
  figcaption {
    margin-top: 0.4em;
    color: var(--muted);
    font-size: 0.8em;
    font-style: italic;
    line-height: 1.5;
  }
  blockquote {
    margin-inline: 0;
    padding-left: 1em;
    border-left: 2px solid var(--line);
    font-style: italic;
  }
  figure {
    margin: 1em 0;
  }
  img {
    display: block;
    max-width: 100%;
    height: auto;
    margin: 0 auto;
  }
  .warning {
    color: var(--warn);
  }
  .marker {
    text-align: center;
    color: var(--accent);
    border-block: 2px solid var(--accent);
    font-family: var(--font-ui);
    font-size: 0.7em;
    letter-spacing: 0.04em;
    font-weight: 600;
    animation: fade 1s 5s forwards;
  }
  @keyframes fade {
    to {
      opacity: 0.35;
    }
  }
  .zoom {
    display: block;
    width: 100%;
    padding: 0;
    border: 0;
    background: none;
    cursor: zoom-in;
  }
  .block {
    position: relative;
  }
  .block.bookmarked {
    box-shadow: -8px 0 0 var(--accent);
  }
  /* 窄窗口：按钮排在段落下面，点段落才出现 */
  .tools {
    display: none;
    justify-content: flex-end;
    gap: 8px;
    font-family: var(--font-ui);
    font-size: 16px;
    white-space: nowrap;
    /* 跨段选文字时不把按钮上的字带进去 */
    user-select: none;
  }
  .block.active .tools,
  .block.always .tools {
    display: flex;
  }
  .tools button {
    background: var(--bg);
  }
  /* 宽窗口：放在段落右侧的留白里，出现时不挤动正文 */
  @container (min-width: 900px) {
    article {
      padding-right: 130px;
    }
    .tools {
      display: flex;
      flex-direction: column;
      position: absolute;
      top: 0;
      left: 100%;
      padding-left: 14px;
      visibility: hidden;
    }
    .block:hover .tools,
    .block.active .tools,
    .block.always .tools {
      visibility: visible;
    }
    .block.always {
      min-height: 104px;
    }
  }
  .next {
    width: 100%;
    text-align: left;
    break-inside: avoid;
  }

  /* 分页：正文排成横向多栏，滚动区一次只露一栏 */
  .paged .frame {
    padding: 8px 8px 0;
  }
  .paged .scroller {
    overflow: hidden;
    max-width: var(--reader-column, 32em);
    font-size: var(--reader-font-size, 22px);
  }
  .paged article {
    height: 100%;
    max-width: none;
    padding: 0;
    columns: 1;
    column-gap: 40px;
    column-fill: auto;
  }
  .paged figure {
    break-inside: avoid;
  }
  .paged img {
    width: auto;
    max-height: 50vh;
  }
  .paged .block {
    padding-inline: 10px;
  }
  .paged .block.active {
    background: var(--panel);
  }
  .paged .block.bookmarked {
    box-shadow: inset 4px 0 0 var(--accent);
  }
  /* 分页时按钮在底栏，免得被挤到下一页看不见 */
  .paged .block .tools {
    display: none;
  }
  .edge {
    flex: none;
    align-self: stretch;
    width: 56px;
    font-size: 32px;
  }
  .bar {
    display: flex;
    flex-wrap: wrap;
    justify-content: center;
    align-items: center;
    gap: 12px;
    padding: 6px 12px;
    min-height: 44px;
  }
</style>
