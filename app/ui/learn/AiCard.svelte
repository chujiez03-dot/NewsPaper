<!-- 翻译卡片：原文在上，译文在下。只发选中的这段文字。 -->
<script lang="ts">
  import Icon from "../icons/Icon.svelte";
  import { place, type Anchor } from "../annotate/dom.ts";
  import AiResult from "./AiResult.svelte";

  let {
    text,
    articleId,
    anchor,
    close,
  }: {
    text: string;
    articleId: number;
    anchor: Anchor;
    close: () => void;
  } = $props();
</script>

<svelte:window onkeydown={(e) => e.key === "Escape" && close()} />

<!-- 按下时不能抢走选区 -->
<!-- svelte-ignore a11y_interactive_supports_focus -->
<div
  class="card"
  role="dialog"
  aria-label="翻译"
  data-annotate-popup
  onpointerdown={(e) => e.target instanceof HTMLButtonElement || e.preventDefault()}
  use:place={anchor}
>
  <div class="head">
    <strong>翻译</strong>
    <button class="close" aria-label="关闭" onclick={close}><Icon name="close" /></button>
  </div>
  <p class="original" lang="en">{text}</p>
  <AiResult purpose="translate" {articleId} {text} auto />
</div>

<style>
  .card {
    position: fixed;
    z-index: 15;
    box-sizing: border-box;
    width: min(560px, calc(100vw - 16px));
    max-height: 75vh;
    overflow: auto;
    padding: 10px 14px;
    background: var(--bg);
    border: 1px solid var(--line);
    border-radius: var(--radius-lg);
    border-color: var(--muted);
    font-size: 1.05em;
  }
  .head {
    display: flex;
    align-items: center;
  }
  .close {
    margin-left: auto;
  }
  .original {
    margin: 8px 0;
    padding: 6px 10px;
    background: var(--panel);
    border-radius: var(--radius);
    user-select: text;
  }
</style>
