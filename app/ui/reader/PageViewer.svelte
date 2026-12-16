<!-- 原版页面的简单查看器。对照定位和缩放拖动在阶段二。 -->
<script lang="ts">
  import { fileSrc } from "./api.ts";
  import { PAGE_KIND_NAMES, visiblePages } from "./progress.ts";
  import type { TocView } from "./types.ts";

  let { view, label, showAds }: { view: TocView; label: string | null; showAds: boolean } =
    $props();

  // svelte-ignore state_referenced_locally
  let ads = $state(showAds);
  // svelte-ignore state_referenced_locally
  let current = $state(label);
  let actual = $state(false);
  let scroller: HTMLDivElement;

  const pages = $derived(visiblePages(view.toc.pages, ads));
  const index = $derived(Math.max(0, pages.findIndex((p) => p.label === current)));
  const page = $derived(pages[index]);
  const adCount = $derived(view.toc.pages.filter((p) => p.kind === "ad").length);

  function show(i: number) {
    current = pages[i].label;
    scroller.scrollTo(0, 0);
  }
</script>

<div class="viewer">
  <div class="tools">
    <button onclick={() => show(index - 1)} disabled={index <= 0}>上一页</button>
    <select
      aria-label="版面"
      value={page?.label}
      onchange={(e) => show(pages.findIndex((p) => p.label === e.currentTarget.value))}
    >
      {#each pages as p (p.label)}
        <option value={p.label}>{p.label} · {PAGE_KIND_NAMES[p.kind]}</option>
      {/each}
    </select>
    <button onclick={() => show(index + 1)} disabled={index >= pages.length - 1}>下一页</button>
    <button onclick={() => (actual = !actual)}>{actual ? "适应宽度" : "原始大小"}</button>
    {#if adCount}
      <button aria-pressed={ads} onclick={() => (ads = !ads)}>
        {ads ? "不看广告页" : `显示广告页（${adCount}）`}
      </button>
    {/if}
  </div>
  <div class="scroller" bind:this={scroller}>
    {#if page}
      <img
        class:actual
        src={fileSrc(view.issue_dir, page.image_path)}
        alt="原版 {page.label}"
        decoding="async"
      />
    {/if}
  </div>
</div>

<style>
  .viewer {
    height: 100%;
    display: flex;
    flex-direction: column;
  }
  .tools {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
    padding: 8px 12px;
  }
  .scroller {
    flex: 1;
    min-height: 0;
    overflow: auto;
  }
  img {
    display: block;
    width: 100%;
    margin: 0 auto;
  }
  img.actual {
    width: auto;
  }
</style>
