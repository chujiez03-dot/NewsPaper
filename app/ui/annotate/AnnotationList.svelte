<!-- 右侧抽屉：本篇标注。已失效的单独列出，原文片段保留在这里。 -->
<script lang="ts">
  import { markCss } from "./paint.ts";
  import type { Mark } from "./types.ts";

  let {
    live,
    stale,
    orphans,
    jump,
    remove,
    copy,
    close,
  }: {
    live: Mark[];
    stale: Mark[];
    /** 本期里归不到任何文章的 */
    orphans: Mark[];
    jump: (mark: Mark) => void;
    remove: (mark: Mark) => void;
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
    <div class="row">
      {#if found}
        <button onclick={() => jump(mark)}>定位</button>
      {:else}
        <button onclick={() => copy(mark.target.quote)}>复制原文</button>
      {/if}
      <button onclick={() => remove(mark)}>删除</button>
    </div>
  </li>
{/snippet}

<aside aria-label="本篇标注">
  <header>
    <h2>本篇标注（{live.length}）</h2>
    <button onclick={close}>关闭</button>
  </header>
  <div class="list">
    {#if !live.length && !stale.length && !orphans.length}
      <p>还没有标注。选中正文里的文字就能上色。</p>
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
        {#each orphans as mark (mark.id)}
          <li class="from">原文章：{mark.source.title ?? "（无标题）"}</li>
          {@render item(mark, false)}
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
    margin-top: 16px;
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
