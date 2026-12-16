<!-- 变高虚拟列表，自带滚动容器。高度实测后缓存，返回时回到原位。 -->
<script lang="ts" module>
  export interface ListMemory {
    top: number;
    heights: Map<string, number>;
  }
  export const newMemory = (): ListMemory => ({ top: 0, heights: new Map() });
</script>

<script lang="ts" generics="T">
  import { onMount, untrack, type Snippet } from "svelte";
  import { offsetsOf, visibleRange } from "./virtual.ts";

  let {
    items,
    key,
    estimate,
    memory,
    row,
    reveal,
  }: {
    items: T[];
    key: (item: T) => string;
    estimate: (item: T) => number;
    memory: ListMemory;
    row: Snippet<[T]>;
    /** 这一项变了就把它滚进视野 */
    reveal?: string;
  } = $props();

  let scroller: HTMLDivElement;
  let top = $state(0);
  let viewport = $state(600);
  let version = $state(0);

  const offsets = $derived.by(() => {
    void version;
    return offsetsOf(items.map((i) => memory.heights.get(key(i)) ?? estimate(i)));
  });
  const range = $derived(visibleRange(offsets, top, viewport));

  function measure(node: HTMLElement, id: string) {
    const observer = new ResizeObserver(() => {
      const height = node.offsetHeight;
      if (height && memory.heights.get(id) !== height) {
        memory.heights.set(id, height);
        version++;
      }
    });
    observer.observe(node);
    return { destroy: () => observer.disconnect() };
  }

  onMount(() => {
    scroller.scrollTop = memory.top;
    top = scroller.scrollTop;
  });

  $effect(() => {
    const id = reveal;
    if (id === undefined) return;
    untrack(() => {
      const i = items.findIndex((item) => key(item) === id);
      if (i < 0) return;
      const height = scroller.clientHeight;
      if (offsets[i] >= scroller.scrollTop && offsets[i + 1] <= scroller.scrollTop + height) return;
      scroller.scrollTop = offsets[i] - height / 3;
      top = scroller.scrollTop;
    });
  });
</script>

<div
  class="scroller"
  bind:this={scroller}
  bind:clientHeight={viewport}
  onscroll={(e) => (memory.top = top = e.currentTarget.scrollTop)}
>
  <div style:height="{offsets[range[0]] ?? 0}px"></div>
  {#each items.slice(range[0], range[1]) as item (key(item))}
    <div class="row" use:measure={key(item)}>{@render row(item)}</div>
  {/each}
  <div style:height="{offsets[offsets.length - 1] - (offsets[range[1]] ?? 0)}px"></div>
</div>

<style>
  .scroller {
    height: 100%;
    overflow-y: auto;
    overflow-anchor: none;
  }
  .row {
    display: flow-root;
  }
</style>
