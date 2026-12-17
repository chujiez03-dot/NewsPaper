<!-- 汇总页的一条。已失效、已删除和找不到原文章的单独标出来。 -->
<script lang="ts">
  import { goneLabel } from "./overview.ts";
  import { markCss } from "./paint.ts";
  import type { AnnotationRow } from "./types.ts";

  let {
    row,
    selected,
    select,
    open,
    copy,
    remove,
    restore,
  }: {
    row: AnnotationRow;
    selected: boolean;
    select: (on: boolean) => void;
    open: () => void;
    copy: (text: string) => void;
    remove: () => void;
    restore: () => void;
  } = $props();

  const a = $derived(row.annotation);
  const target = $derived(a.target);
  const deleted = $derived(a.deleted_at !== null);
  const stale = $derived(target.scope === "range" && !target.anchored);
  const gone = $derived(goneLabel(row, target.scope));
  const missing = $derived(gone !== null);
  const source = $derived(
    [a.source.date, a.source.paper, a.source.page_label].filter(Boolean).join(" · "),
  );
</script>

<li>
  <div class="head">
    {#if !deleted}
      <input
        type="checkbox"
        aria-label="选中"
        checked={selected}
        onchange={(e) => select(e.currentTarget.checked)}
      />
    {/if}
    {#if a.color}
      <span style={markCss(a.color, 55)}>{a.color.name}</span>
    {:else}
      <span>{target.scope === "issue" ? "整期笔记" : "整篇笔记"}</span>
    {/if}
    {#if stale}<strong>已失效</strong>{/if}
    {#if deleted}<strong>已删除</strong>{/if}
    {#if missing}<strong>{gone}</strong>{/if}
  </div>
  <p class="source">
    {source}{a.source.title ? " · " : ""}<span lang="en">{a.source.title}</span>
  </p>
  {#if target.scope === "range"}
    <blockquote lang="en" class:full={stale || missing}>{target.quote}</blockquote>
  {/if}
  {#if a.note_markdown}
    <p class="note">{a.note_markdown}</p>
  {:else if target.scope !== "range"}
    <p class="source">（空笔记）</p>
  {/if}
  {#if a.tags.length}
    <p class="tags">{#each a.tags as tag (tag)}<span>#{tag}</span>{/each}</p>
  {/if}
  <div class="row">
    <button onclick={open} disabled={missing} title={gone ? `${gone}，不能跳转` : undefined}>
      {target.scope === "issue" ? "打开本期" : "打开原文"}
    </button>
    {#if target.scope === "range"}
      <button onclick={() => copy(target.quote)}>复制原文</button>
    {/if}
    {#if deleted}
      <button class="primary" onclick={restore}>恢复</button>
    {:else}
      <button onclick={remove}>删除</button>
    {/if}
  </div>
</li>

<style>
  li {
    padding: 14px 0;
    border-bottom: 1px solid var(--line);
    overflow-wrap: anywhere;
    content-visibility: auto;
    contain-intrinsic-size: auto 220px;
  }
  .head,
  .row,
  .tags {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 10px;
  }
  .head strong {
    color: var(--warn);
  }
  input {
    width: 22px;
    height: 22px;
  }
  .source,
  .tags {
    color: var(--muted);
  }
  p,
  blockquote {
    margin: 8px 0;
  }
  blockquote,
  .note {
    display: -webkit-box;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 4;
    line-clamp: 4;
    overflow: hidden;
    white-space: pre-line;
  }
  /* 回不到原文的，只剩这里能看全 */
  blockquote.full {
    display: block;
  }
</style>
