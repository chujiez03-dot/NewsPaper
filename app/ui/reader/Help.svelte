<!-- F1：快捷键说明。 -->
<script lang="ts">
  import { onMount } from "svelte";

  let { close }: { close: () => void } = $props();

  const keys = [
    ["Ctrl 加 / 减 / 0", "整个界面放大、缩小、复原"],
    ["Ctrl + 滚轮", "正文字号（原版和图片里是放大缩小）"],
    ["← → / 空格", "分页阅读时翻页（Shift + 空格往前）"],
    ["Tab", "文章和原版之间切换"],
    ["X", "原版页面里框选取字，可复制（Esc 取消）"],
    ["1 – 9", "给选中的文字上色（默认 1–6）"],
    ["Ctrl + B", "收起或展开左侧本期目录"],
    ["Ctrl + D", "给当前段落加书签"],
    ["Esc", "关闭弹出的窗口、退出专注模式"],
    ["F1", "打开或关闭本说明"],
  ];

  let button: HTMLButtonElement;
  onMount(() => button.focus());
</script>

<div class="overlay" role="dialog" aria-label="快捷键说明">
  <div class="box">
    <h1>快捷键</h1>
    <dl>
      {#each keys as [key, what] (key)}
        <dt>{key}</dt>
        <dd>{what}</dd>
      {/each}
    </dl>
    <button class="primary" bind:this={button} onclick={close}>关闭</button>
  </div>
</div>

<style>
  .overlay {
    position: fixed;
    inset: 0;
    z-index: 20;
    display: flex;
    overflow: auto;
    background: var(--bg);
  }
  .box {
    margin: auto;
    max-width: 40em;
    padding: 24px;
  }
  dl {
    display: grid;
    grid-template-columns: auto 1fr;
    gap: 14px 24px;
  }
  dt {
    font-weight: 600;
  }
  dd {
    margin: 0;
  }
</style>
