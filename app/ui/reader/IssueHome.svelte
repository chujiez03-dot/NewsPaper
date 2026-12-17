<!-- 点开一期后的两栏视图：左边首页，右边本期目录。 -->
<script lang="ts">
  import type { SvelteSet } from "svelte/reactivity";
  import { fileSrc } from "./api.ts";
  import IssueToc from "./IssueToc.svelte";
  import { PAGE_KIND_NAMES } from "./progress.ts";
  import type { LastRead, TocView } from "./types.ts";
  import type { ListMemory } from "./VirtualList.svelte";

  let {
    view,
    resume,
    finished,
    closed,
    memory,
    openArticle,
    openPages,
  }: {
    view: TocView;
    resume: LastRead | null;
    finished: Set<number>;
    closed: SvelteSet<string>;
    memory: ListMemory;
    openArticle: (issueId: number, articleId: number) => void;
    openPages: (label: string | null, showAds: boolean) => void;
  } = $props();

  const front = $derived(view.toc.pages[0]);
  const ads = $derived(view.toc.pages.filter((p) => p.kind === "ad"));
  const data = $derived(view.toc.pages.filter((p) => p.kind === "data"));

  let width = $state(0);
  /** 窄窗口不显示首页图，也就不加载 */
  const wide = $derived(width >= 700);
  let sharp = $state(false);
  const release = (node: HTMLImageElement) => ({ destroy: () => node.removeAttribute("src") });
</script>

<div class="home" class:wide bind:clientWidth={width}>
  <section class="front">
    <h1>{view.toc.issue.date} · {view.toc.issue.paper}</h1>
    <div class="actions">
      <button onclick={() => openPages(null, false)}>看原版</button>
      {#if ads.length}
        <button onclick={() => openPages(ads[0].label, true)}>显示广告页（{ads.length}）</button>
      {/if}
      {#if data.length}
        <button onclick={() => openPages(data[0].label, false)}>
          {PAGE_KIND_NAMES.data}（{data.length}）
        </button>
      {/if}
    </div>
    {#if wide && front}
      <button class="page" aria-label="看首页原版" onclick={() => openPages(front.label, false)}>
        <!-- 缩略图先顶上，整版图读完再换 -->
        {#if !sharp}
          <img src={fileSrc(view.issue_dir, front.thumbnail_path)} alt="" />
        {/if}
        <img
          class:loading={!sharp}
          use:release
          src={fileSrc(view.issue_dir, front.image_path)}
          alt=""
          decoding="async"
          onload={() => (sharp = true)}
        />
      </button>
    {/if}
  </section>
  <div class="panel">
    <IssueToc
      {view}
      home
      {resume}
      current={resume?.article_id ?? null}
      {finished}
      {closed}
      {memory}
      openArticle={(a) => openArticle(a.issue_id, a.id)}
    />
  </div>
</div>

<style>
  .home {
    display: flex;
    flex-direction: column;
    height: 100%;
    overflow: hidden;
  }
  .wide {
    flex-direction: row;
  }
  .front {
    display: flex;
    flex-direction: column;
    gap: 12px;
    min-height: 0;
    padding: 8px 16px;
  }
  .wide .front {
    flex: 1;
    min-width: 0;
  }
  h1 {
    margin: 0;
    font-size: 1.2em;
    line-height: 1.3;
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
  }
  .page {
    flex: 1;
    min-height: 0;
    padding: 0;
    border: 0;
    background: none;
  }
  img {
    width: 100%;
    height: 100%;
    object-fit: contain;
    object-position: top;
  }
  .loading {
    display: none;
  }
  .panel {
    flex: 1;
    min-height: 0;
    border-top: 1px solid var(--line);
    animation: slide-in 150ms ease-out;
  }
  .wide .panel {
    flex: 0 0 min(420px, 46%);
    border-top: 0;
    border-left: 1px solid var(--line);
  }
  @keyframes slide-in {
    from {
      transform: translateX(40px);
      opacity: 0;
    }
  }
</style>
