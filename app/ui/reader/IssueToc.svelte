<!-- 本期目录：目录页右栏和阅读时的侧栏共用。按栏目分组，可折叠；上下键选择，Enter 打开。 -->
<script lang="ts">
  import Icon from "../icons/Icon.svelte";
  import { onMount, untrack } from "svelte";
  import type { SvelteSet } from "svelte/reactivity";
  import { groupLabel, sidebarRows, stepRow, type SidebarRow } from "./sidebar.ts";
  import type { ArticleEntry, LastRead, TocView } from "./types.ts";
  import VirtualList, { type ListMemory } from "./VirtualList.svelte";

  let {
    view,
    current,
    finished,
    closed,
    memory,
    home = false,
    resume = null,
    openArticle,
    openAds,
  }: {
    view: TocView;
    /** 侧栏里是正在读的文章，目录页里是上次读到的那篇 */
    current: number | null;
    /** 打开目录数据之后才读完的文章 */
    finished: Set<number>;
    /** 收起的栏目 */
    closed: SvelteSet<string>;
    memory: ListMemory;
    /** 在目录页：不点进来也能用方向键，当前篇可以点开 */
    home?: boolean;
    resume?: LastRead | null;
    openArticle: (article: ArticleEntry) => void;
    openAds?: (label: string) => void;
  } = $props();

  const rows = $derived(sidebarRows(view.toc.sections, closed));
  const all = $derived(view.toc.sections.flatMap((s) => s.articles));
  const resumed = $derived(all.find((a) => a.id === resume?.article_id));
  const ads = $derived(view.toc.pages.filter((p) => p.kind === "ad"));
  const estimate = (r: SidebarRow) => (r.type === "article" ? 44 : 46);

  /** 键盘正停在哪一行 */
  let selected = $state<string | null>(null);
  let nav: HTMLElement;

  const rowNode = (id: string) => nav.querySelector<HTMLElement>(`[data-row="${CSS.escape(id)}"]`);

  // 换了当前篇：展开它所在的栏目
  $effect(() => {
    const id = current;
    untrack(() => {
      selected = null;
      const name = view.toc.sections.find((s) => s.articles.some((a) => a.id === id))?.name;
      if (name !== undefined) closed.delete(name);
    });
  });

  function toggle(name: string) {
    if (!closed.delete(name)) closed.add(name);
  }

  function onkeydown(e: KeyboardEvent) {
    if (e.key !== "ArrowDown" && e.key !== "ArrowUp") return;
    if (e.ctrlKey || e.altKey || e.shiftKey || document.querySelector('[role="dialog"]')) return;
    if (e.target instanceof HTMLInputElement || e.target instanceof HTMLSelectElement) return;
    // 侧栏里的方向键不能同时翻正文
    e.preventDefault();
    e.stopPropagation();
    const from = (document.activeElement as HTMLElement | null)?.dataset.row ?? selected;
    const id = stepRow(rows, from ?? `a${current}`, e.key === "ArrowDown" ? 1 : -1);
    if (id === null) return;
    selected = id;
    // 等虚拟列表滚过去、把这一行画出来
    requestAnimationFrame(() => rowNode(id)?.focus());
  }

  onMount(() => {
    if (!home) return;
    requestAnimationFrame(() => {
      const id = current === null ? rows[0]?.id : `a${current}`;
      if (id) rowNode(id)?.focus({ preventScroll: true });
    });
  });
</script>

<svelte:window onkeydown={home ? onkeydown : undefined} />

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<nav aria-label="本期目录" bind:this={nav} onkeydown={home ? undefined : onkeydown}>
  {#if resumed}
    <button class="resume" onclick={() => openArticle(resumed)}>继续上次读到的文章</button>
  {/if}
  <div class="list">
    <VirtualList
      items={rows}
      key={(r) => r.id}
      {estimate}
      {memory}
      reveal={selected ?? (current === null ? undefined : `a${current}`)}
    >
      {#snippet row(r)}
        {#if r.type === "group"}
          <button
            class="group"
            data-row={r.id}
            aria-expanded={r.open}
            lang="en"
            onclick={() => toggle(r.name)}
          >
            <Icon name={r.open ? "down" : "right"} />
            <span class="title" lang={r.name.trim() ? undefined : "zh-Hans"}>{groupLabel(r.name)}</span>
            <span class="page">{r.count}</span>
          </button>
        {:else}
          {@const a = r.article}
          <button
            class="entry"
            data-row={r.id}
            class:read={a.finished || finished.has(a.id)}
            aria-current={a.id === current ? (home ? "true" : "page") : undefined}
            title={a.title}
            onclick={() => (home || a.id !== current) && openArticle(a)}
          >
            <span class="title" lang="en">{a.title}</span>
            {#if a.confidence < 0.7}<span class="dot" title="排版可能有误">●</span>{/if}
            <span class="page">{a.page_label}</span>
          </button>
        {/if}
      {/snippet}
    </VirtualList>
  </div>
  {#if openAds && ads.length}
    <button onclick={() => openAds(ads[0].label)}>显示广告页（{ads.length}）</button>
  {/if}
</nav>

<style>
  nav {
    display: flex;
    flex-direction: column;
    height: 100%;
    min-height: 0;
  }
  .list {
    flex: 1;
    min-height: 0;
  }
  .resume {
    margin: 6px 8px;
    font-size: 15px;
  }
  .group,
  .entry {
    display: flex;
    align-items: center;
    gap: 6px;
    width: 100%;
    min-height: 44px;
    padding: 4px 10px;
    border: 0;
    border-left: 4px solid transparent;
    border-radius: 0;
    background: none;
    text-align: left;
    font-size: 16px;
  }
  .group {
    margin-top: 2px;
    border-bottom: 1px solid var(--line);
    font-size: 14px;
    font-weight: 600;
    letter-spacing: 0.06em;
    color: var(--muted);
  }
  .entry:hover {
    background: var(--panel);
  }
  .title {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
  .page {
    color: var(--muted);
    font-size: 13px;
    font-weight: normal;
  }
  .dot {
    color: var(--warn);
    font-size: 11px;
  }
  .read {
    color: var(--muted);
  }
  .entry[aria-current] {
    border-left-color: var(--accent);
    background: var(--panel);
    font-weight: 600;
  }
  /* 虚拟列表会裁掉外侧的焦点框 */
  .group:focus-visible,
  .entry:focus-visible {
    outline-offset: -3px;
  }
</style>
