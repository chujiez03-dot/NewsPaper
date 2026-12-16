<script lang="ts">
  import { onMount, tick } from "svelte";
  import { fileSrc, saveProgress } from "./api.ts";
  import {
    anchorOf,
    currentPid,
    fractionOf,
    isFinished,
    resumePid,
    type Box,
    type Place,
  } from "./progress.ts";
  import type { ArticleEntry, ArticleView, Figure } from "./types.ts";

  let {
    view,
    next,
    marker,
    openNext,
    openOriginal,
    at,
  }: {
    view: ArticleView;
    next: ArticleEntry | null;
    marker: boolean;
    openNext: (article: ArticleEntry) => void;
    openOriginal: () => void;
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
  const figuresAfter = new Map<string | null, Figure[]>();
  for (const f of article.figures) {
    figuresAfter.set(f.after_paragraph, [...(figuresAfter.get(f.after_paragraph) ?? []), f]);
  }

  let scroller: HTMLDivElement;
  let body: HTMLElement;
  let anchor: { pid: string; offset: number } | null = null;
  let timer: ReturnType<typeof setTimeout> | undefined;
  let pending: (() => void) | null = null;
  /** 上次记位置时的版面尺寸，用来区分重排和滚动 */
  let shape = "";
  const shapeNow = () => `${body.offsetHeight},${scroller.clientWidth},${scroller.clientHeight}`;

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
    const all = boxes();
    return {
      place: anchorOf(all, scroller.scrollTop),
      pid: currentPid(all, scroller.scrollTop),
    };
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
    anchor = anchorOf(boxes(), scroller.scrollTop);
    const fraction = fractionOf(scroller.scrollTop, scroller.scrollHeight, scroller.clientHeight);
    const pid = anchor?.pid ?? null;
    pending = () => void saveProgress(record.id, pid, fraction, isFinished(fraction));
    clearTimeout(timer);
    timer = setTimeout(flush, 600);
  }

  /** 字号、缩放、窗口宽度变化后回到原来那一段。 */
  function keepPlace() {
    shape = shapeNow();
    const el = anchor && element(anchor.pid);
    if (!anchor || !el) return;
    const top = el.getBoundingClientRect().top - scroller.getBoundingClientRect().top;
    scroller.scrollTop += top - anchor.offset;
  }

  onMount(() => {
    let observer: ResizeObserver | undefined;
    let alive = true;
    void tick().then(() => {
      if (!alive) return;
      scroller.focus({ preventScroll: true });
      if (resume) (body.querySelector(".marker") ?? element(resume))?.scrollIntoView();
      const target = start && element(start.pid);
      if (start && target) {
        target.scrollIntoView();
        scroller.scrollTop -= start.offset;
      }
      remember();
      observer = new ResizeObserver(keepPlace);
      observer.observe(body);
      observer.observe(scroller);
    });
    return () => {
      alive = false;
      observer?.disconnect();
      flush();
    };
  });
</script>

<svelte:window onpagehide={flush} />

{#snippet figures(after: string | null)}
  {#each figuresAfter.get(after) ?? [] as f (f.id)}
    <figure>
      <img
        src={fileSrc(issue_dir, f.path)}
        width={f.width_px}
        height={f.height_px}
        alt=""
        loading="lazy"
        decoding="async"
      />
      {#if f.caption || f.credit}
        <figcaption>{f.caption ?? ""} <small>{f.credit ?? ""}</small></figcaption>
      {/if}
    </figure>
  {/each}
{/snippet}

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
        ● 排版可能有误，可对照原版。
        <button onclick={openOriginal}>看原版</button>
      </p>
    {/if}
    {@render figures(null)}
    {#each article.paragraphs as p (p.id)}
      {#if marker && p.id === resume}
        <div class="marker" lang="zh-CN">— 上次读到这里 —</div>
      {/if}
      <!-- 段落元素里只能有 Paragraph.text，不能加空白或按钮（标注按偏移定位） -->
      {#if p.kind === "subhead"}
        <h2 data-pid={p.id}>{p.text}</h2>
      {:else if p.kind === "pull_quote"}
        <blockquote data-pid={p.id}>{p.text}</blockquote>
      {:else if p.kind === "list_item"}
        <ul><li data-pid={p.id}>{p.text}</li></ul>
      {:else}
        <p data-pid={p.id}>{p.text}</p>
      {/if}
      {@render figures(p.id)}
    {/each}
    {#if next}
      <button class="primary next" onclick={() => openNext(next)}>下一篇：{next.title}</button>
    {/if}
  </article>
</div>

<style>
  .scroller {
    height: 100%;
    overflow-y: auto;
    overflow-anchor: none;
  }
  article {
    max-width: 32em;
    margin: 0 auto;
    padding: 12px 20px 40vh;
    font-family: Georgia, "Times New Roman", "Microsoft YaHei", serif;
    font-size: var(--reader-font-size, 22px);
    line-height: 1.6;
    overflow-wrap: break-word;
  }
  h1 {
    line-height: 1.25;
    font-size: 1.6em;
  }
  h2 {
    font-size: 1.15em;
  }
  .subtitle {
    font-size: 1.1em;
    font-style: italic;
  }
  .meta,
  figcaption {
    color: var(--muted);
    font-size: 0.8em;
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
    font-weight: bold;
    animation: fade 1s 5s forwards;
  }
  @keyframes fade {
    to {
      opacity: 0.35;
    }
  }
  .next {
    width: 100%;
    text-align: left;
  }
</style>
