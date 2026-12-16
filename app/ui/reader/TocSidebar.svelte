<!-- 阅读文章时左侧的本期目录。 -->
<script lang="ts">
  import { sidebarRows, SIDEBAR_WIDTH, type SidebarRow } from "./sidebar.ts";
  import type { ArticleEntry, TocView } from "./types.ts";
  import VirtualList, { type ListMemory } from "./VirtualList.svelte";

  let {
    view,
    current,
    finished,
    memory,
    openArticle,
    openAds,
  }: {
    view: TocView;
    current: number;
    /** 打开目录数据之后才读完的文章 */
    finished: Set<number>;
    memory: ListMemory;
    openArticle: (article: ArticleEntry) => void;
    openAds: (label: string) => void;
  } = $props();

  const rows = $derived(sidebarRows(view.toc.sections));
  const ads = $derived(view.toc.pages.filter((p) => p.kind === "ad"));
  const estimate = (r: SidebarRow) => (r.type === "article" ? 68 : 40);
</script>

<nav aria-label="本期目录" style:width="{SIDEBAR_WIDTH}px">
  <div class="list">
    <VirtualList items={rows} key={(r) => r.id} {estimate} {memory} reveal={`a${current}`}>
      {#snippet row(r)}
        {#if r.type === "group"}
          <h2>{r.name}</h2>
        {:else}
          {@const a = r.article}
          <button
            class="entry"
            class:read={a.finished || finished.has(a.id)}
            aria-current={a.id === current ? "page" : undefined}
            lang="en"
            onclick={() => a.id !== current && openArticle(a)}
          >
            {a.title}
          </button>
        {/if}
      {/snippet}
    </VirtualList>
  </div>
  {#if ads.length}
    <button onclick={() => openAds(ads[0].label)}>显示广告页（{ads.length}）</button>
  {/if}
</nav>

<style>
  nav {
    flex: none;
    display: flex;
    flex-direction: column;
    min-height: 0;
    border-right: 1px solid var(--line);
    overflow-wrap: anywhere;
  }
  .list {
    flex: 1;
    min-height: 0;
  }
  h2 {
    margin: 0;
    padding: 10px 12px 4px;
    font-size: 16px;
  }
  .entry {
    display: block;
    width: 100%;
    min-height: 44px;
    border: 0;
    border-left: 4px solid transparent;
    border-radius: 0;
    background: none;
    text-align: left;
    font-size: 16px;
    line-height: 1.35;
  }
  .entry.read {
    color: var(--muted);
  }
  .entry[aria-current] {
    border-left-color: var(--accent);
    background: var(--panel);
    font-weight: bold;
  }
</style>
