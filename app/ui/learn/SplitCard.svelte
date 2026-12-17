<!-- 拆句卡片：原句始终在最上面，拆分结果在下面，可以一键收起。规则版，不联网。 -->
<script lang="ts">
  import Icon from "../icons/Icon.svelte";
  import { onMount } from "svelte";
  import { place, type Anchor } from "../annotate/dom.ts";
  import * as api from "./api.ts";
  import AiResult from "./AiResult.svelte";
  import { splitUi } from "./state.svelte.ts";
  import type { Segment } from "./types.ts";
  import { KIND_LABEL } from "./words.ts";

  let {
    text,
    articleId,
    anchor,
    close,
  }: {
    /** 选中的原文 */
    text: string;
    articleId: number;
    anchor: Anchor;
    close: () => void;
  } = $props();

  let sentences = $state.raw<Segment[][] | null>(null);
  let error = $state("");

  const split = $derived(sentences?.some((s) => s.length > 1) ?? false);

  onMount(() => {
    api.splitText(text).then(
      (s) => (sentences = s),
      (e) => (error = `操作失败：${e}`),
    );
  });
</script>

<svelte:window onkeydown={(e) => e.key === "Escape" && close()} />

<!-- 按下时不能抢走选区 -->
<!-- svelte-ignore a11y_interactive_supports_focus -->
<div
  class="card"
  role="dialog"
  aria-label="拆句"
  data-annotate-popup
  onpointerdown={(e) => e.target instanceof HTMLButtonElement || e.preventDefault()}
  use:place={anchor}
>
  <div class="head">
    <strong>拆句</strong>
    <button class="close" aria-label="关闭" onclick={close}><Icon name="close" /></button>
  </div>

  <p class="original" lang="en" aria-label="原句">{text}</p>

  {#if error}
    <p>{error}</p>
  {:else if !sentences}
    <p class="muted">正在拆…</p>
  {:else if !split}
    <p class="muted">这句话没有找到有把握拆开的地方，请直接看原句。</p>
  {:else}
    <p class="notice">按规则自动拆分，可能不准；有疑问以原句为准。</p>
    <button onclick={() => (splitUi.collapsed = !splitUi.collapsed)}>
      {splitUi.collapsed ? "展开拆分" : "收起拆分"}
    </button>
    {#if !splitUi.collapsed}
      {#each sentences as parts, i (i)}
        <ol class="parts">
          {#each parts as part, j (j)}
            <li class="level{part.level} {part.kind}" lang="en">
              <span class="label" lang="zh-CN">{KIND_LABEL[part.kind]}</span>
              {part.text.trim()}
            </li>
          {/each}
        </ol>
      {/each}
    {/if}
  {/if}

  <!-- 讲解需要 AI：没配置时灰掉。只发上面这段原文 -->
  <AiResult purpose="explain" {articleId} {text} />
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
  p {
    margin: 8px 0;
  }
  .original {
    padding: 6px 10px;
    background: var(--panel);
    border-radius: var(--radius);
    user-select: text;
  }
  .muted {
    color: var(--muted);
  }
  .notice {
    color: var(--warn);
  }
  .parts {
    list-style: none;
    margin: 10px 0 0;
    padding: 0;
  }
  li {
    margin: 4px 0;
    padding: 4px 8px;
    border-left: 4px solid var(--line);
  }
  /* 缩进之外再用边线颜色区分类型，不单靠颜色：每段前面还有文字标签 */
  li.level1 {
    margin-left: 28px;
  }
  li.clause {
    border-left-color: var(--accent);
  }
  li.aside {
    border-left-color: var(--warn);
  }
  li.coordinate {
    border-left-color: var(--fg);
  }
  .label {
    margin-right: 8px;
    padding: 0 6px;
    border: 1px solid var(--line);
    border-radius: var(--radius);
    font-size: 0.8em;
    color: var(--muted);
  }
</style>
