<!-- 选中文字后的工具条。查词（M6）已加；翻译、拆句等由 M6 / M8 以后加在这里。 -->
<script lang="ts">
  import { place, type Anchor } from "./dom.ts";
  import { markCss } from "./paint.ts";
  import type { Color } from "./types.ts";

  let {
    colors,
    anchor,
    pick,
    copy,
    note,
    pen,
    lookup = null,
    split = null,
    translate = null,
    aiOn = false,
  }: {
    colors: Color[];
    anchor: Anchor;
    pick: (color: Color) => void;
    copy: () => void;
    note: () => void;
    pen: () => void;
    /** 选中的是单个英文词时才有 */
    lookup?: (() => void) | null;
    /** 选中的文字够长时才有 */
    split?: (() => void) | null;
    /** 翻译（需要 AI）；没配置时按钮灰掉，点一下只说明原因 */
    translate?: (() => void) | null;
    aiOn?: boolean;
  } = $props();
</script>

<!-- 按下时不能抢走选区 -->
<!-- svelte-ignore a11y_interactive_supports_focus -->
<div
  class="popup"
  role="toolbar"
  aria-label="标注"
  data-annotate-popup
  onpointerdown={(e) => e.preventDefault()}
  use:place={anchor}
>
  {#each colors as c (c.id)}
    <button onclick={() => pick(c)}>
      {#if c.hotkey}<small>{c.hotkey}</small>{/if}
      <span style={markCss(c, 55)}>{c.name}</span>
    </button>
  {/each}
  <button onclick={note}>写笔记</button>
  <button onclick={pen}>荧光笔</button>
  {#if lookup}<button onclick={lookup}>查词</button>{/if}
  {#if split}<button onclick={split}>拆句</button>{/if}
  {#if translate}
    <button
      class:off={!aiOn}
      aria-disabled={!aiOn}
      title={aiOn ? "" : "尚未配置 AI"}
      onclick={translate}>翻译</button
    >
  {/if}
  <button onclick={copy}>复制</button>
</div>

<style>
  .popup {
    position: fixed;
    z-index: 15;
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    box-sizing: border-box;
    width: max-content;
    max-width: min(640px, calc(100vw - 16px));
    padding: 6px;
    background: var(--bg);
    border: 1px solid var(--line);
    border-radius: 10px;
    box-shadow: 0 4px 16px rgb(0 0 0 / 0.3);
    user-select: none;
  }
  small {
    color: var(--muted);
  }
  .off {
    opacity: 0.45;
  }
</style>
