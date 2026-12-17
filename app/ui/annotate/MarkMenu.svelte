<!-- 点了已有标注：改色、删除。叠在一起的几条一起列出，最短的在最上面。 -->
<script lang="ts">
  import { place, type Anchor } from "./dom.ts";
  import { markCss } from "./paint.ts";
  import type { Color, Mark } from "./types.ts";

  let {
    marks,
    colors,
    anchor,
    recolor,
    remove,
    note,
    close,
  }: {
    marks: Mark[];
    colors: Color[];
    anchor: Anchor;
    recolor: (mark: Mark, color: Color) => void;
    remove: (mark: Mark) => void;
    note: (mark: Mark) => void;
    close: () => void;
  } = $props();
</script>

<div class="popup" role="dialog" aria-label="修改标注" data-annotate-popup use:place={anchor}>
  {#each marks as mark (mark.id)}
    <section>
      <p>
        <span style={markCss(mark.color, 55)}>{mark.color.name}</span>
        <q lang="en">{mark.target.quote.slice(0, 60)}{mark.target.quote.length > 60 ? "…" : ""}</q>
      </p>
      {#if mark.note_markdown || mark.tags.length}
        <p class="note">
          {mark.note_markdown?.slice(0, 80) ?? ""}
          {#each mark.tags as tag (tag)} #{tag}{/each}
        </p>
      {/if}
      <div class="row">
        {#each colors as c (c.id)}
          <button aria-pressed={c.id === mark.color.id} onclick={() => recolor(mark, c)}>
            <span style={markCss(c, 55)}>{c.name}</span>
          </button>
        {/each}
        <button onclick={() => note(mark)}>{mark.note_markdown ? "改笔记" : "写笔记"}</button>
        <button onclick={() => remove(mark)}>删除</button>
      </div>
    </section>
  {/each}
  <button onclick={close}>关闭</button>
</div>

<style>
  .popup {
    position: fixed;
    z-index: 15;
    box-sizing: border-box;
    width: max-content;
    max-width: min(640px, calc(100vw - 16px));
    max-height: calc(100vh - 16px);
    overflow: auto;
    padding: 8px;
    background: var(--bg);
    border: 1px solid var(--line);
    border-radius: 10px;
    box-shadow: 0 4px 16px rgb(0 0 0 / 0.3);
    text-align: right;
  }
  section {
    border-bottom: 1px solid var(--line);
    margin-bottom: 8px;
    padding-bottom: 8px;
    text-align: left;
  }
  p {
    margin: 0 0 8px;
  }
  .note {
    max-width: 36em;
    overflow-wrap: anywhere;
  }
  q {
    margin-left: 8px;
    color: var(--muted);
    overflow-wrap: anywhere;
  }
  .row {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  button[aria-pressed="true"] {
    border: 2px solid var(--accent);
  }
</style>
