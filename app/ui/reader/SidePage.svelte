<!-- 左右分屏的右半边：当前段落所在的版，高亮跟着走。点一下进完整的原版。 -->
<script lang="ts">
  import { tick } from "svelte";
  import { fileSrc } from "./api.ts";
  import { box } from "./original.ts";
  import type { PageSummary, SourceRegion } from "./types.ts";

  let {
    issueDir,
    page,
    marks,
    open,
  }: {
    issueDir: string;
    page: PageSummary;
    marks: SourceRegion[];
    open: () => void;
  } = $props();

  let natural = $state<{ label: string; width: number; height: number } | null>(null);
  let scroller: HTMLButtonElement;
  const size = $derived(natural?.label === page.label ? natural : null);
  const shown = $derived(marks.filter((m) => m.page_label === page.label));

  function release(node: HTMLImageElement) {
    return { destroy: () => node.removeAttribute("src") };
  }

  $effect(() => {
    if (!size || !shown.length) return;
    void tick().then(() => {
      const mark = scroller.querySelector<HTMLElement>(".mark");
      if (!mark) return;
      const top = mark.getBoundingClientRect().top - scroller.getBoundingClientRect().top;
      scroller.scrollTop += top - scroller.clientHeight / 4;
    });
  });
</script>

<button class="side" bind:this={scroller} onclick={open} aria-label="打开原版 {page.label}">
  {#key page.label}
    <span class="sheet">
      <img
        use:release
        src={fileSrc(issueDir, page.image_path)}
        alt="原版 {page.label}"
        draggable="false"
        decoding="async"
        onload={(e) => {
          const img = e.currentTarget as HTMLImageElement;
          natural = { label: page.label, width: img.naturalWidth, height: img.naturalHeight };
        }}
      />
      {#if size}
        {#each shown as mark, i (i)}
          {@const b = box(mark.rect, size.width, size.height)}
          <span
            class="mark"
            style:left="{b.left}%"
            style:top="{b.top}%"
            style:width="{b.width}%"
            style:height="{b.height}%"
          ></span>
        {/each}
      {/if}
    </span>
  {/key}
</button>

<style>
  .side {
    display: block;
    height: 100%;
    width: 42%;
    flex: none;
    overflow-y: auto;
    padding: 0;
    border-width: 0 0 0 1px;
    border-radius: 0;
    cursor: zoom-in;
  }
  .sheet {
    display: block;
    position: relative;
  }
  img {
    display: block;
    width: 100%;
  }
  .mark {
    position: absolute;
    border: 3px solid #e05a00;
    background: rgb(255 170 0 / 0.25);
    margin: -3px;
    pointer-events: none;
  }
</style>
