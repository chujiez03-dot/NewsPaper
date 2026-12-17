<!-- 汇总页的筛选条件。 -->
<script lang="ts">
  import {
    articleKey,
    articleValue,
    articlesOf,
    chooseArticle,
    chooseIssue,
    emptyFilter,
    isEmpty,
    issueKey,
    issueValue,
    type Filter,
  } from "./overview.ts";
  import type { AnnotationFacets } from "./types.ts";

  let {
    filter,
    deleted,
    facets,
    change,
    showDeleted,
  }: {
    filter: Filter;
    deleted: boolean;
    facets: AnnotationFacets;
    /** typed = 正在打关键词，稍后再查 */
    change: (next: Filter, typed?: boolean) => void;
    showDeleted: (on: boolean) => void;
  } = $props();

  const articles = $derived(articlesOf(facets.articles, filter));
</script>

<div class="filters">
  <input
    type="search"
    aria-label="关键词"
    placeholder="关键词：原文、笔记、标题"
    value={filter.keyword}
    oninput={(e) => change({ ...filter, keyword: e.currentTarget.value }, true)}
  />
  <select
    aria-label="颜色"
    value={filter.color_id === null ? "" : String(filter.color_id)}
    onchange={(e) =>
      change({
        ...filter,
        color_id: e.currentTarget.value ? Number(e.currentTarget.value) : null,
      })}
  >
    <option value="">全部颜色</option>
    {#each facets.colors as color (color.id)}
      <option value={String(color.id)}>{color.name}</option>
    {/each}
  </select>
  <select
    aria-label="标签"
    value={filter.tag ?? ""}
    onchange={(e) => change({ ...filter, tag: e.currentTarget.value || null })}
  >
    <option value="">全部标签</option>
    {#each facets.tags as tag (tag)}<option value={tag}>#{tag}</option>{/each}
  </select>
  <select
    aria-label="期数"
    value={issueValue(filter)}
    onchange={(e) => change(chooseIssue(filter, e.currentTarget.value))}
  >
    <option value="">全部期数</option>
    {#each facets.issues as issue (issueKey(issue))}
      <option value={issueKey(issue)}>{issue.date} {issue.paper}</option>
    {/each}
  </select>
  <select
    class="article"
    aria-label="文章"
    value={articleValue(filter)}
    onchange={(e) => change(chooseArticle(filter, e.currentTarget.value))}
  >
    <option value="">全部文章</option>
    {#each articles as article (articleKey(article))}
      <option value={articleKey(article)}>
        {filter.date === null ? `${article.date} ` : ""}{article.title || article.slug}
      </option>
    {/each}
  </select>
  <label>
    <input
      type="checkbox"
      checked={filter.unanchored}
      onchange={(e) => change({ ...filter, unanchored: e.currentTarget.checked })}
    />
    只看已失效
  </label>
  <label>
    <input type="checkbox" checked={deleted} onchange={(e) => showDeleted(e.currentTarget.checked)} />
    已删除
  </label>
  <button disabled={isEmpty(filter)} onclick={() => change(emptyFilter())}>清除筛选</button>
</div>

<style>
  .filters {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    align-items: center;
  }
  input[type="search"] {
    flex: 1 1 220px;
    min-width: 0;
    min-height: 44px;
    font: inherit;
  }
  select {
    max-width: 100%;
  }
  .article {
    max-width: min(320px, 100%);
  }
  label {
    display: flex;
    align-items: center;
    gap: 6px;
    min-height: 44px;
  }
  input[type="checkbox"] {
    width: 20px;
    height: 20px;
  }
</style>
