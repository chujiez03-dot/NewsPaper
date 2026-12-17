<!-- 书签页：按添加时间倒序。 -->
<script lang="ts">
  import EmptyState from "../icons/EmptyState.svelte";
  import type { BookmarkView } from "./types.ts";
  import VirtualList, { type ListMemory } from "./VirtualList.svelte";

  let {
    bookmarks,
    memory,
    open,
    remove,
  }: {
    bookmarks: BookmarkView[];
    memory: ListMemory;
    open: (bookmark: BookmarkView) => void;
    remove: (id: number) => void;
  } = $props();

  type Row = { id: string; bookmark: BookmarkView | null };
  const rows = $derived<Row[]>([
    { id: "head", bookmark: null },
    ...bookmarks.map((bookmark) => ({ id: `b${bookmark.id}`, bookmark })),
  ]);
</script>

<VirtualList items={rows} key={(r) => r.id} estimate={(r) => (r.bookmark ? 140 : 90)} {memory}>
  {#snippet row(r)}
    <div class="column">
      {#if !r.bookmark}
        <h1>书签</h1>
        {#if !bookmarks.length}
          <EmptyState kind="bookmark" title="书签夹还是空的" hint="读文章时点段落旁的「加书签」，或按 Ctrl+D。" />
        {/if}
      {:else}
        {@const b = r.bookmark}
        <div class="entry">
          <button
            class="open"
            onclick={() => open(b)}
            disabled={b.article_id === null || b.issue_id === null}
          >
            <strong>{b.name ?? b.excerpt ?? b.title}</strong>
            {#if b.name && b.excerpt}<span lang="en">{b.excerpt}</span>{/if}
            <span class="muted">
              {b.date} · {b.page_label} · {b.title}
              {#if b.article_id === null}（这期已删除）{/if}
            </span>
          </button>
          <button onclick={() => remove(b.id)}>删除</button>
        </div>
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
  .entry {
    display: flex;
    align-items: flex-start;
    gap: 10px;
    margin-bottom: 10px;
  }
  .open {
    flex: 1;
    display: flex;
    flex-direction: column;
    gap: 4px;
    min-width: 0;
    text-align: left;
  }
  .muted {
    color: var(--muted);
  }
</style>
