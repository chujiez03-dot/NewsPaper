<!-- 原版对照：单页图，可缩放拖动，高亮当前段落，点文章区域回到重排版本。 -->
<script lang="ts">
  import { onMount, tick } from "svelte";
  import { fileSrc } from "./api.ts";
  import { box, clampScale, hitTest, PX_PER_PT, SCALE, scrollAfterZoom, type Target } from "./original.ts";
  import { PAGE_KIND_NAMES, visiblePages } from "./progress.ts";
  import type { ArticleRegions, SourceRegion, TocView } from "./types.ts";

  let {
    view,
    index,
    label,
    showAds,
    highlight,
    open,
  }: {
    view: TocView;
    index: ArticleRegions[];
    label: string | null;
    showAds: boolean;
    highlight: SourceRegion[];
    open: (target: Target) => void;
  } = $props();

  // svelte-ignore state_referenced_locally
  let ads = $state(showAds);
  // svelte-ignore state_referenced_locally
  let current = $state(label);
  /** null = 适应宽度 */
  let scale = $state<number | null>(null);
  /** 当前页面图的像素尺寸，加载完才有 */
  let natural = $state<{ label: string; width: number; height: number } | null>(null);
  let scroller: HTMLDivElement;
  let sheet = $state<HTMLDivElement>();

  const pages = $derived(visiblePages(view.toc.pages, ads || isAd(current)));
  const position = $derived(Math.max(0, pages.findIndex((p) => p.label === current)));
  const page = $derived(pages[position]);
  const adCount = $derived(view.toc.pages.filter((p) => p.kind === "ad").length);
  const marks = $derived(highlight.filter((r) => r.page_label === page?.label));
  const size = $derived(natural && natural.label === page?.label ? natural : null);

  function isAd(name: string | null): boolean {
    return view.toc.pages.some((p) => p.label === name && p.kind === "ad");
  }

  function show(i: number) {
    current = pages[i].label;
    scroller.scrollTo(0, 0);
  }

  function toggleAds() {
    ads = !ads;
    // 正在看广告页时关掉开关，翻回第一个非广告页
    if (!ads && isAd(current)) current = view.toc.pages.find((p) => p.kind !== "ad")?.label ?? null;
  }

  /** 换页时旧图片元素整个移除，并清掉地址让解码后的位图能回收。 */
  function release(node: HTMLImageElement) {
    return { destroy: () => node.removeAttribute("src") };
  }

  async function loaded(img: HTMLImageElement, name: string) {
    natural = { label: name, width: img.naturalWidth, height: img.naturalHeight };
    await tick();
    const first = sheet?.querySelector<HTMLElement>(".mark");
    if (!first || !sheet) return;
    const mark = first.getBoundingClientRect();
    const area = scroller.getBoundingClientRect();
    scroller.scrollLeft += mark.left + mark.width / 2 - area.left - area.width / 2;
    scroller.scrollTop += mark.top - area.top - area.height / 4;
  }

  async function zoomTo(next: number, x = scroller.clientWidth / 2, y = scroller.clientHeight / 2) {
    if (!sheet || !size) return;
    const old = sheet.clientWidth / size.width;
    scale = clampScale(next);
    const ratio = scale / old;
    const left = scrollAfterZoom(scroller.scrollLeft, x, ratio);
    const top = scrollAfterZoom(scroller.scrollTop, y, ratio);
    await tick();
    scroller.scrollTo(left, top);
  }

  const zoomBy = (factor: number, x?: number, y?: number) => {
    if (sheet && size) void zoomTo((sheet.clientWidth / size.width) * factor, x, y);
  };

  // 拖动平移；移动不到 5px 算点击
  let drag: { x: number; y: number; left: number; top: number; moved: boolean } | null = null;

  function down(e: PointerEvent) {
    if (e.button !== 0 || e.pointerType !== "mouse" || !sheet?.contains(e.target as Node)) return;
    e.preventDefault();
    scroller.setPointerCapture(e.pointerId);
    drag = { x: e.clientX, y: e.clientY, left: scroller.scrollLeft, top: scroller.scrollTop, moved: false };
  }

  function move(e: PointerEvent) {
    if (!drag) return;
    const dx = e.clientX - drag.x;
    const dy = e.clientY - drag.y;
    drag.moved ||= Math.hypot(dx, dy) > 5;
    if (drag.moved) scroller.scrollTo(drag.left - dx, drag.top - dy);
  }

  function up(e: PointerEvent) {
    const clicked = drag && !drag.moved;
    drag = null;
    if (clicked) pick(e);
  }

  function pick(e: MouseEvent) {
    if (!sheet || !size || !page) return;
    const r = sheet.getBoundingClientRect();
    const toPt = size.width / r.width / PX_PER_PT;
    const x = (e.clientX - r.left) * toPt;
    const y = (e.clientY - r.top) * toPt;
    const target = hitTest(index, page.label, x, y);
    if (target) open(target);
  }

  onMount(() => {
    // 这里的 Ctrl+滚轮缩放图片，不能传到外层去改字号
    const wheel = (e: WheelEvent) => {
      if (!e.ctrlKey || !e.deltaY) return;
      e.preventDefault();
      e.stopPropagation();
      const area = scroller.getBoundingClientRect();
      zoomBy(e.deltaY < 0 ? SCALE.step : 1 / SCALE.step, e.clientX - area.left, e.clientY - area.top);
    };
    scroller.addEventListener("wheel", wheel, { passive: false });
    scroller.focus({ preventScroll: true });
    return () => scroller.removeEventListener("wheel", wheel);
  });
</script>

<div class="viewer">
  <div class="tools">
    <button onclick={() => show(position - 1)} disabled={position <= 0}>上一页</button>
    <select
      aria-label="版面"
      value={page?.label}
      onchange={(e) => show(pages.findIndex((p) => p.label === e.currentTarget.value))}
    >
      {#each pages as p (p.label)}
        <option value={p.label}>{p.label} · {PAGE_KIND_NAMES[p.kind]}</option>
      {/each}
    </select>
    <button onclick={() => show(position + 1)} disabled={position >= pages.length - 1}>下一页</button>
    <button onclick={() => zoomBy(1 / SCALE.step)}>缩小</button>
    <button onclick={() => zoomBy(SCALE.step)}>放大</button>
    <button onclick={() => (scale = null)} disabled={scale === null}>适应宽度</button>
    {#if adCount}
      <button aria-pressed={ads} onclick={toggleAds}>
        {ads ? "不看广告页" : `显示广告页（${adCount}）`}
      </button>
    {/if}
    <span class="hint">点文章可跳转</span>
  </div>
  <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_static_element_interactions -->
  <div
    class="scroller"
    tabindex="0"
    bind:this={scroller}
    onpointerdown={down}
    onpointermove={move}
    onpointerup={up}
    onpointercancel={() => (drag = null)}
  >
    {#if page}
      {#key page.label}
        <div
          class="sheet"
          bind:this={sheet}
          style:width={scale !== null && size ? `${size.width * scale}px` : "100%"}
        >
          <img
            use:release
            src={fileSrc(view.issue_dir, page.image_path)}
            alt="原版 {page.label}"
            draggable="false"
            decoding="async"
            onload={(e) => void loaded(e.currentTarget as HTMLImageElement, page.label)}
          />
          {#if size}
            {#each marks as mark, i (i)}
              {@const b = box(mark.rect, size.width, size.height)}
              <div
                class="mark"
                style:left="{b.left}%"
                style:top="{b.top}%"
                style:width="{b.width}%"
                style:height="{b.height}%"
              ></div>
            {/each}
          {/if}
        </div>
      {/key}
    {/if}
  </div>
</div>

<style>
  .viewer {
    height: 100%;
    display: flex;
    flex-direction: column;
  }
  .tools {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 10px;
    padding: 8px 12px;
  }
  .hint {
    color: var(--muted);
  }
  .scroller {
    flex: 1;
    min-height: 0;
    overflow: auto;
  }
  .sheet {
    position: relative;
    margin: 0 auto;
    cursor: grab;
  }
  img {
    display: block;
    width: 100%;
    user-select: none;
  }
  .mark {
    position: absolute;
    box-sizing: content-box;
    margin: -3px;
    border: 3px solid #e05a00;
    background: rgb(255 170 0 / 0.25);
    pointer-events: none;
  }
</style>
