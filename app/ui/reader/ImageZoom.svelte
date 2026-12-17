<!-- 插图全屏查看：适应窗口、放大缩小、拖动。关掉时释放图片。 -->
<script lang="ts">
  import Icon from "../icons/Icon.svelte";
  import { onMount } from "svelte";
  import { clampScale, SCALE } from "./original.ts";

  let {
    src,
    width,
    caption,
    close,
    original,
  }: {
    src: string;
    width: number;
    caption: string | null;
    close: () => void;
    original: () => void;
  } = $props();

  /** null = 适应窗口 */
  let scale = $state<number | null>(null);
  let dialog: HTMLDivElement;
  let scroller: HTMLDivElement;
  let image: HTMLImageElement;
  let drag: { x: number; y: number; left: number; top: number } | null = null;

  function zoomBy(factor: number) {
    scale = clampScale((scale ?? image.clientWidth / width) * factor);
  }

  function down(e: PointerEvent) {
    if (e.button !== 0 || e.pointerType !== "mouse" || e.target !== image) return;
    e.preventDefault();
    scroller.setPointerCapture(e.pointerId);
    drag = { x: e.clientX, y: e.clientY, left: scroller.scrollLeft, top: scroller.scrollTop };
  }

  function move(e: PointerEvent) {
    if (drag) scroller.scrollTo(drag.left - (e.clientX - drag.x), drag.top - (e.clientY - drag.y));
  }

  function release(node: HTMLImageElement) {
    return { destroy: () => node.removeAttribute("src") };
  }

  onMount(() => {
    const wheel = (e: WheelEvent) => {
      if (!e.ctrlKey || !e.deltaY) return;
      e.preventDefault();
      e.stopPropagation();
      zoomBy(e.deltaY < 0 ? SCALE.step : 1 / SCALE.step);
    };
    dialog.addEventListener("wheel", wheel, { passive: false });
    dialog.focus();
    return () => dialog.removeEventListener("wheel", wheel);
  });
</script>

<svelte:window onkeydown={(e) => e.key === "Escape" && close()} />

<div class="overlay" role="dialog" aria-label="图片" tabindex="-1" bind:this={dialog}>
  <div class="tools">
    <button onclick={() => zoomBy(1 / SCALE.step)}>缩小</button>
    <button onclick={() => zoomBy(SCALE.step)}>放大</button>
    <button onclick={() => (scale = null)} disabled={scale === null}>适应窗口</button>
    <button onclick={original}>看原版这一版</button>
    <button class="primary close" onclick={close}><Icon name="close" /> 关闭</button>
  </div>
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div
    class="scroller"
    bind:this={scroller}
    onpointerdown={down}
    onpointermove={move}
    onpointerup={() => (drag = null)}
    onpointercancel={() => (drag = null)}
  >
    <img
      bind:this={image}
      use:release
      {src}
      alt={caption ?? ""}
      draggable="false"
      class:fit={scale === null}
      style:width={scale === null ? null : `${width * scale}px`}
    />
  </div>
  {#if caption}<p lang="en">{caption}</p>{/if}
</div>

<style>
  .overlay {
    position: fixed;
    inset: 0;
    z-index: 10;
    display: flex;
    flex-direction: column;
    background: var(--bg);
  }
  .tools {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
    padding: 8px 12px;
  }
  .close {
    margin-left: auto;
  }
  .scroller {
    flex: 1;
    min-height: 0;
    display: flex;
    overflow: auto;
  }
  img {
    margin: auto;
    height: auto;
    flex: none;
    cursor: grab;
    user-select: none;
  }
  img.fit {
    max-width: 100%;
    max-height: 100%;
  }
  p {
    margin: 0;
    padding: 8px 16px;
    max-height: 20vh;
    overflow: auto;
    color: var(--muted);
  }
</style>
