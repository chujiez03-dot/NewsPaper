<!-- 原版对照：单页图，可缩放拖动，高亮当前段落，点文章区域回到重排版本。 -->
<script lang="ts">
  import { onMount, tick } from "svelte";
  import { extractRegionText, fileSrc } from "./api.ts";
  import {
    box,
    clampScale,
    hitTest,
    PX_PER_PT,
    OCR_WARNING,
    regionNotice,
    SCALE,
    scrollAfterZoom,
    selectionRect,
    type Target,
  } from "./original.ts";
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

  // 框选取字：按 X（或点小按钮）进入，拖出矩形，松手后取字；Esc 取消
  let picking = $state(false);
  /** 正在拖的框，屏幕坐标 */
  let band = $state<{ x0: number; y0: number; x1: number; y1: number } | null>(null);
  /** 取字弹窗：null = 没开；text 为 null 表示还在取 */
  let grabbed = $state<{
    text: string | null;
    notice: string | null;
    ocr: boolean;
    copied: boolean;
  } | null>(null);
  let grabSeq = 0;

  const bandStyle = $derived.by(() => {
    if (!band || !sheet) return null;
    const r = sheet.getBoundingClientRect();
    return {
      left: Math.min(band.x0, band.x1) - r.left,
      top: Math.min(band.y0, band.y1) - r.top,
      width: Math.abs(band.x1 - band.x0),
      height: Math.abs(band.y1 - band.y0),
    };
  });

  function togglePicking() {
    picking = !picking;
    band = null;
    if (picking) grabbed = null;
  }

  async function grab(from: { x: number; y: number }, to: { x: number; y: number }) {
    if (!sheet || !size || !page) return;
    const rect = selectionRect(from, to, sheet.getBoundingClientRect(), size.width, size.height);
    if (!rect) return; // 手滑，留在框选状态
    picking = false;
    const mine = ++grabSeq;
    grabbed = { text: null, notice: null, ocr: false, copied: false };
    // 序号取完整页面列表里的位置（含被隐藏的广告页），和导入时一致
    const ordinal = view.toc.pages.findIndex((p) => p.label === page.label);
    try {
      const got = await extractRegionText(view.toc.issue.id, ordinal, rect);
      if (mine !== grabSeq || !grabbed) return;
      const notice = regionNotice(got.kind);
      grabbed = { text: notice ? null : got.text, notice, ocr: got.source === "ocr", copied: false };
      await tick();
      const overlay = document.querySelector<HTMLElement>(".overlay");
      if (overlay) focusFirst(overlay);
    } catch (e) {
      if (mine !== grabSeq || !grabbed) return;
      grabbed = { text: null, notice: typeof e === "string" ? e : "取字没有成功，请再试一次", ocr: false, copied: false };
    }
  }

  function closeGrab() {
    grabSeq++;
    grabbed = null;
    scroller.focus({ preventScroll: true });
  }

  async function copyGrab() {
    if (!grabbed?.text) return;
    await navigator.clipboard.writeText(grabbed.text);
    grabbed.copied = true;
  }

  /** 弹窗打开时把焦点放到第一个可用的按钮上 */
  function focusFirst(node: HTMLElement) {
    node.querySelector<HTMLButtonElement>("button:not(:disabled)")?.focus();
  }

  function onkeydown(e: KeyboardEvent) {
    if (e.key === "Escape") {
      if (grabbed) closeGrab();
      else if (picking) togglePicking();
      return;
    }
    // 单个字母 X：这个视图里没有文字输入框；下拉框聚焦时字母用来选项，不抢
    const target = e.target as HTMLElement;
    if (e.key.toLowerCase() !== "x" || e.ctrlKey || e.altKey || e.metaKey || e.repeat) return;
    if (/^(SELECT|INPUT|TEXTAREA)$/.test(target.tagName) || document.querySelector('[role="dialog"]')) return;
    e.preventDefault();
    togglePicking();
  }

  // 拖动平移；移动不到 5px 算点击
  let drag: { x: number; y: number; left: number; top: number; moved: boolean } | null = null;

  function down(e: PointerEvent) {
    if (e.button !== 0 || e.pointerType !== "mouse" || !sheet?.contains(e.target as Node)) return;
    e.preventDefault();
    scroller.setPointerCapture(e.pointerId);
    if (picking) {
      band = { x0: e.clientX, y0: e.clientY, x1: e.clientX, y1: e.clientY };
      return;
    }
    drag = { x: e.clientX, y: e.clientY, left: scroller.scrollLeft, top: scroller.scrollTop, moved: false };
  }

  function move(e: PointerEvent) {
    if (band) {
      band = { ...band, x1: e.clientX, y1: e.clientY };
      return;
    }
    if (!drag) return;
    const dx = e.clientX - drag.x;
    const dy = e.clientY - drag.y;
    drag.moved ||= Math.hypot(dx, dy) > 5;
    if (drag.moved) scroller.scrollTo(drag.left - dx, drag.top - dy);
  }

  function up(e: PointerEvent) {
    if (band) {
      const done = band;
      band = null;
      void grab({ x: done.x0, y: done.y0 }, { x: e.clientX, y: e.clientY });
      return;
    }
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
    <button
      class="quiet"
      aria-pressed={picking}
      title="框选取字（X）"
      onclick={togglePicking}
    >
      {picking ? "取消框选" : "框选取字"}
    </button>
    <span class="hint">{picking ? "拖出一个框，取框里的文字（Esc 取消）" : "点文章可跳转"}</span>
  </div>
  <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_static_element_interactions -->
  <div
    class="scroller"
    class:picking
    tabindex="0"
    bind:this={scroller}
    onpointerdown={down}
    onpointermove={move}
    onpointerup={up}
    onpointercancel={() => {
      drag = null;
      band = null;
    }}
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
          {#if bandStyle}
            <div
              class="band"
              style:left="{bandStyle.left}px"
              style:top="{bandStyle.top}px"
              style:width="{bandStyle.width}px"
              style:height="{bandStyle.height}px"
            ></div>
          {/if}
        </div>
      {/key}
    {/if}
  </div>
  {#if grabbed}
    <div class="overlay" role="dialog" aria-label="框选取字" use:focusFirst>
      <div class="box">
        {#if grabbed.text !== null}
          {#if grabbed.ocr}<p class="warn">{OCR_WARNING}</p>{/if}
          <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
          <div class="grabbed" tabindex="0">{grabbed.text}</div>
        {:else}
          <p class="notice">{grabbed.notice ?? "正在取字…"}</p>
        {/if}
        <div class="buttons">
          <button class="primary" disabled={!grabbed.text} onclick={() => void copyGrab()}>
            {grabbed.copied ? "已复制" : "复制"}
          </button>
          <button onclick={closeGrab}>关闭</button>
        </div>
      </div>
    </div>
  {/if}
</div>

<svelte:window {onkeydown} />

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
    border-bottom: 1px solid var(--line);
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
  .quiet {
    opacity: 0.75;
  }
  .scroller.picking .sheet {
    cursor: crosshair;
  }
  .band {
    position: absolute;
    box-sizing: border-box;
    border: 2px dashed var(--accent);
    background: color-mix(in srgb, var(--accent) 15%, transparent);
    pointer-events: none;
  }
  .overlay {
    position: fixed;
    inset: 0;
    z-index: 15;
    display: flex;
    background: var(--scrim);
  }
  .box {
    margin: auto;
    width: min(34em, 92vw);
    max-height: 80vh;
    display: flex;
    flex-direction: column;
    gap: 14px;
    padding: 20px 24px;
    background: var(--bg);
    color: var(--fg);
    border: 1px solid var(--muted);
    border-radius: var(--radius-lg);
  }
  .grabbed {
    overflow: auto;
    white-space: pre-wrap;
    line-height: 1.5;
    user-select: text;
  }
  .warn {
    margin: 0;
    color: var(--warn);
  }
  .notice {
    margin: 0;
  }
  .buttons {
    display: flex;
    gap: 12px;
    justify-content: flex-end;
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
