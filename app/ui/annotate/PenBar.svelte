<!-- 荧光笔模式的提示条：当前颜色、换色、退出。 -->
<script lang="ts">
  import { markCss } from "./paint.ts";
  import type { Color } from "./types.ts";

  let {
    colors,
    current,
    pick,
    exit,
  }: {
    colors: Color[];
    current: number;
    pick: (color: Color) => void;
    exit: () => void;
  } = $props();
</script>

<!-- svelte-ignore a11y_interactive_supports_focus -->
<div
  role="toolbar"
  aria-label="荧光笔"
  data-annotate-popup
  onpointerdown={(e) => e.preventDefault()}
>
  <strong>荧光笔</strong>
  {#each colors as c (c.id)}
    <button aria-pressed={c.id === current} onclick={() => pick(c)}>
      <span style={markCss(c, 55)}>{c.name}</span>
    </button>
  {/each}
  <button onclick={exit}>退出（Esc）</button>
</div>

<style>
  div {
    position: fixed;
    z-index: 14;
    left: 50%;
    bottom: 72px;
    transform: translateX(-50%);
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: center;
    gap: 6px;
    box-sizing: border-box;
    width: max-content;
    max-width: calc(100vw - 16px);
    padding: 6px 10px;
    background: var(--panel);
    border: 2px solid var(--accent);
    border-radius: var(--radius-lg);
    user-select: none;
  }
  button[aria-pressed="true"] {
    border: 2px solid var(--accent);
  }
</style>
