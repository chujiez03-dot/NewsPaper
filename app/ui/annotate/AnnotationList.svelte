<!-- 右侧抽屉：本篇和本期笔记、本篇标注。已失效的单独列出，原文片段保留在这里。 -->
<script lang="ts">
  import EmptyState from "../icons/EmptyState.svelte";
  import { markCss } from "./paint.ts";
  import { isMark, type Mark, type Note } from "./types.ts";

  let {
    live,
    stale,
    orphans,
    articleNotes,
    issueNotes,
    jump,
    remove,
    edit,
    write,
    pen,
    settings,
    copy,
    close,
  }: {
    live: Mark[];
    stale: Mark[];
    /** 本期里归不到任何文章的 */
    orphans: (Mark | Note)[];
    articleNotes: Note[];
    issueNotes: Note[];
    jump: (mark: Mark) => void;
    remove: (item: Mark | Note) => void;
    edit: (item: Mark | Note) => void;
    write: (scope: "article" | "issue") => void;
    pen: () => void;
    settings: () => void;
    copy: (text: string) => void;
    close: () => void;
  } = $props();
</script>

{#snippet item(mark: Mark, found: boolean)}
  <li>
    <div class="head">
      <span style={markCss(mark.color, 55)}>{mark.color.name}</span>
      {#if !found}<strong>已失效</strong>{/if}
    </div>
    <blockquote lang="en" class:full={!found}>{mark.target.quote}</blockquote>
    {@render body(mark)}
    <div class="row">
      {#if found}
        <button onclick={() => jump(mark)}>定位</button>
      {:else}
        <button onclick={() => copy(mark.target.quote)}>复制原文</button>
      {/if}
      <button onclick={() => edit(mark)}>笔记</button>
      <button onclick={() => remove(mark)}>删除</button>
    </div>
  </li>
{/snippet}

{#snippet body(a: Mark | Note)}
  {#if a.note_markdown}<p class="note">{a.note_markdown}</p>{/if}
  {#if a.tags.length}
    <p class="tags">{#each a.tags as tag (tag)}<span>#{tag}</span>{/each}</p>
  {/if}
{/snippet}

{#snippet noteItem(note: Note)}
  <li>
    {@render body(note)}
    <div class="row">
      <button onclick={() => edit(note)}>编辑</button>
      <button onclick={() => remove(note)}>删除</button>
    </div>
  </li>
{/snippet}

{#snippet noteGroup(label: string, scope: "article" | "issue", notes: Note[])}
  <h3>{label}</h3>
  {#if notes.length}
    <ul>
      {#each notes as note (note.id)}{@render noteItem(note)}{/each}
    </ul>
  {:else}
    <button onclick={() => write(scope)}>写{label}</button>
  {/if}
{/snippet}

<aside aria-label="本篇标注">
  <header>
    <h2>本篇标注（{live.length}）</h2>
    <button onclick={close}>关闭</button>
  </header>
  <div class="list">
    <div class="row">
      <button onclick={pen}>荧光笔</button>
      <button onclick={settings}>颜色设置</button>
    </div>
    {@render noteGroup("本篇笔记", "article", articleNotes)}
    {@render noteGroup("本期笔记", "issue", issueNotes)}
    <h3>划线</h3>
    {#if !live.length && !stale.length && !orphans.length}
      <EmptyState kind="mark" title="这篇还没有划线" hint="选中正文里的文字就能上色。" />
    {/if}
    <ul>
      {#each live as mark (mark.id)}{@render item(mark, true)}{/each}
    </ul>
    {#if stale.length}
      <h3>已失效（{stale.length}）</h3>
      <p>正文变了，找不到原来的位置。</p>
      <ul>
        {#each stale as mark (mark.id)}{@render item(mark, false)}{/each}
      </ul>
    {/if}
    {#if orphans.length}
      <h3>本期其他：找不到所属文章（{orphans.length}）</h3>
      <ul>
        {#each orphans as a (a.id)}
          <li class="from">原文章：{a.source.title ?? "（无标题）"}</li>
          {#if isMark(a)}{@render item(a, false)}{:else}{@render noteItem(a)}{/if}
        {/each}
      </ul>
    {/if}
  </div>
</aside>

<style>
  aside {
    flex: none;
    display: flex;
    flex-direction: column;
    box-sizing: border-box;
    width: min(320px, 45vw);
    height: 100%;
    min-height: 0;
    border-left: 1px solid var(--line);
    background: var(--panel);
  }
  header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 8px;
    padding: 6px 10px;
  }
  h2,
  h3 {
    font-size: 1em;
    margin: 0;
  }
  h3 {
    margin: 16px 0 6px;
  }
  .note {
    margin: 8px 0;
    display: -webkit-box;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 4;
    line-clamp: 4;
    overflow: hidden;
    overflow-wrap: anywhere;
    white-space: pre-line;
  }
  .tags {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    margin: 8px 0;
    color: var(--muted);
  }
  .list {
    overflow-y: auto;
    padding: 0 10px 40px;
  }
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  li {
    padding: 10px 0;
    border-bottom: 1px solid var(--line);
    /* 条数多时屏幕外的不排版 */
    content-visibility: auto;
    contain-intrinsic-size: auto 160px;
  }
  li.from {
    border: 0;
    padding-bottom: 0;
    color: var(--muted);
    contain-intrinsic-size: auto 30px;
  }
  blockquote {
    margin: 8px 0;
    display: -webkit-box;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 3;
    line-clamp: 3;
    overflow: hidden;
    overflow-wrap: anywhere;
    white-space: pre-line;
  }
  /* 失效的原文只剩这一处能看到，不截断 */
  blockquote.full {
    display: block;
  }
  .row {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
  .head {
    display: flex;
    gap: 10px;
  }
  .head strong {
    color: var(--warn);
  }
</style>
