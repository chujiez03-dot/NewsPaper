<script lang="ts">
  import { PAGE_KIND_NAMES, readingMinutes } from "./progress.ts";
  import type { ArticleEntry, LastRead, TocView } from "./types.ts";
  import VirtualList, { type ListMemory } from "./VirtualList.svelte";

  let {
    view,
    resume,
    memory,
    openArticle,
    openPages,
  }: {
    view: TocView;
    resume: LastRead | null;
    memory: ListMemory;
    openArticle: (issueId: number, articleId: number) => void;
    openPages: (label: string | null, showAds: boolean) => void;
  } = $props();

  type Row =
    | { id: string; type: "head" }
    | { id: string; type: "section"; name: string }
    | { id: string; type: "article"; article: ArticleEntry };

  const rows = $derived.by(() => {
    const out: Row[] = [{ id: "head", type: "head" }];
    for (const section of view.toc.sections) {
      out.push({ id: `s:${section.name}`, type: "section", name: section.name });
      for (const article of section.articles) {
        out.push({ id: `a${article.id}`, type: "article", article });
      }
    }
    return out;
  });
  const ads = $derived(view.toc.pages.filter((p) => p.kind === "ad"));
  const data = $derived(view.toc.pages.filter((p) => p.kind === "data"));
  const estimate = (r: Row) => (r.type === "article" ? 110 : r.type === "section" ? 60 : 360);
</script>

<VirtualList items={rows} key={(r) => r.id} {estimate} {memory}>
  {#snippet row(r)}
    <div class="column">
      {#if r.type === "head"}
        {#if resume}
          <button class="primary resume" onclick={() => openArticle(resume.issue_id, resume.article_id)}>
            继续上次读到的文章：<span lang="en">{resume.title}</span>
          </button>
        {/if}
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
        {#if view.toc.whats_news.length}
          <h2>What's News</h2>
          <ul lang="en">
            {#each view.toc.whats_news as item, i (i)}<li>{item}</li>{/each}
          </ul>
        {/if}
      {:else if r.type === "section"}
        <h2 lang="en">{r.name}</h2>
      {:else}
        {@const a = r.article}
        <button class="entry" onclick={() => openArticle(a.issue_id, a.id)}>
          <strong lang="en">{a.title}</strong>
          {#if a.subtitle}<span lang="en">{a.subtitle}</span>{/if}
          <span class="muted">
            {a.page_label} · {a.word_count} 词 · 约 {readingMinutes(a.word_count)} 分钟
            {#if a.finished}· ✓ 已读{:else if a.fraction > 0.02}· 读到 {Math.round(a.fraction * 100)}%{/if}
            {#if a.confidence < 0.7}<span class="dot">● 排版可能有误</span>{/if}
          </span>
        </button>
      {/if}
    </div>
  {/snippet}
</VirtualList>

<style>
  .column {
    max-width: 800px;
    margin: 0 auto;
    padding: 0 16px;
    overflow-wrap: anywhere;
  }
  .resume {
    width: 100%;
    margin-top: 16px;
    text-align: left;
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
  }
  .entry {
    display: flex;
    flex-direction: column;
    gap: 4px;
    width: 100%;
    margin-bottom: 10px;
    text-align: left;
  }
  .muted {
    color: var(--muted);
  }
  .dot {
    color: var(--warn);
    margin-left: 8px;
  }
</style>
