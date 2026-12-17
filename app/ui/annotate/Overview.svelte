<!-- 标注汇总页：筛选在后端查，一页 50 条。 -->
<script lang="ts">
  import EmptyState from "../icons/EmptyState.svelte";
  import { onMount, tick } from "svelte";
  import { SvelteSet } from "svelte/reactivity";
  import * as api from "./api.ts";
  import * as exportApi from "../export/api.ts";
  import { summary } from "../export/logic.ts";
  import Collections from "./Collections.svelte";
  import OverviewFilters from "./OverviewFilters.svelte";
  import OverviewItem from "./OverviewItem.svelte";
  import {
    emptyFilter,
    onlyTag,
    pageCount,
    tagCollections,
    toQuery,
    type Filter,
    type OverviewMemory,
  } from "./overview.ts";
  import { UNDO_MS } from "./panel.svelte.ts";
  import type { AnnotationFacets, AnnotationPage, AnnotationRow, Collection } from "./types.ts";

  let {
    memory,
    open,
  }: {
    memory: OverviewMemory;
    open: (row: AnnotationRow) => void;
  } = $props();

  // memory 是普通对象，离开页面前的状态从这里取回
  const saved = () => memory;
  let filter = $state.raw(saved().filter);
  let deleted = $state(saved().deleted);
  let page = $state(saved().page);

  let data = $state.raw<AnnotationPage | null>(null);
  let facets = $state.raw<AnnotationFacets>({ colors: [], tags: [], issues: [], articles: [] });
  let collections = $state.raw<Collection[]>([]);
  const selected = new SvelteSet<string>();
  let message = $state("");
  /** 刚删掉、还能撤销的 */
  let undo = $state<string | null>(null);
  let topic = $state<string | null>(null);
  /** 导出 Markdown 的文件名；null = 没在填 */
  let exportName = $state<string | null>(null);
  let exporting = $state(false);
  let box = $state<HTMLElement>();

  const pages = $derived(pageCount(data?.total ?? 0));
  const items = $derived(data?.items ?? []);
  const manual = $derived(tagCollections(collections));
  const activeTag = $derived(
    !deleted && manual.some((c) => c.filter.tag === onlyTag(filter)) ? onlyTag(filter) : null,
  );

  async function guard<T>(work: Promise<T>): Promise<T | undefined> {
    try {
      return await work;
    } catch (e) {
      message = `操作失败：${e}`;
    }
  }

  // 快速改条件时只用最后一次的结果
  let request = 0;
  async function load() {
    const mine = ++request;
    const found = await guard(api.annotationPage(toQuery(filter, deleted, page)));
    if (!found || mine !== request) return;
    // 删掉最后一页的最后一条后往前退
    if (page >= pageCount(found.total)) {
      page = pageCount(found.total) - 1;
      return load();
    }
    data = found;
    Object.assign(memory, { filter, deleted, page });
  }

  async function reload() {
    const [f, c] = await Promise.all([
      guard(api.annotationFacets()),
      guard(api.listCollections()),
      load(),
    ]);
    facets = f ?? facets;
    collections = c ?? collections;
  }

  let timer: ReturnType<typeof setTimeout> | undefined;
  function show(next: () => void, typed = false) {
    clearTimeout(timer);
    next();
    page = 0;
    selected.clear();
    message = "";
    const run = () => void load().then(() => box?.scrollTo(0, 0));
    if (typed) timer = setTimeout(run, 300);
    else run();
  }
  const change = (next: Filter, typed = false) => show(() => (filter = next), typed);

  async function turn(by: number) {
    page += by;
    selected.clear();
    await load();
    box?.scrollTo(0, 0);
  }

  let undoTimer: ReturnType<typeof setTimeout> | undefined;
  async function remove(id: string) {
    await guard(api.deleteAnnotation(id));
    selected.delete(id);
    undo = id;
    clearTimeout(undoTimer);
    undoTimer = setTimeout(() => (undo = null), UNDO_MS);
    await reload();
  }

  async function restore(id: string) {
    await guard(api.restoreAnnotation(id));
    if (undo === id) undo = null;
    await reload();
  }

  async function copy(text: string) {
    const done = await guard(navigator.clipboard.writeText(text).then(() => true));
    if (done) message = "已复制原文";
  }

  /** 没选导出文件夹时只提示，不写任何东西 */
  async function askExport() {
    const status = await guard(exportApi.exportStatus());
    if (!status) return;
    if (!status.ready) {
      message = status.hint ?? "请先在设置里选择导出文件夹";
      return;
    }
    message = "";
    exportName = "标注汇总";
  }

  async function runExport(e: SubmitEvent) {
    e.preventDefault();
    const name = exportName?.trim();
    if (!name || exporting) return;
    exporting = true;
    const report = await guard(exportApi.exportSummary(name, { ...toQuery(filter, false, 0) }));
    exporting = false;
    if (!report) return;
    exportName = null;
    message = report.skipped.length ? `${summary(report)}：${report.skipped[0].reason}` : `已导出「${name}」：${report.annotations || 0} 条标注`;
    if (!report.created && !report.updated && !report.unchanged && !report.skipped.length) message = "没有符合条件的标注可导出";
  }

  async function saveFilter(name: string) {
    const id = await guard(api.saveCollection(0, name, toQuery(filter, false, 0)));
    if (id === undefined) return false;
    await reload();
    return true;
  }

  async function removeCollection(id: number) {
    await guard(api.deleteCollection(id));
    await reload();
  }

  async function tagSelected(tag: string, add: boolean, name: string) {
    const count = selected.size;
    const changed = await guard(api.tagAnnotations([...selected], tag, add));
    if (changed === undefined) return;
    selected.clear();
    message = add ? `已把 ${count} 条加入「${name}」` : `已从「${name}」移出 ${changed} 条`;
    await reload();
  }

  /** 新主题本 = 同名标签 + 按这个标签筛选；同名的主题本直接用 */
  async function newTopic(e: SubmitEvent) {
    e.preventDefault();
    const name = topic?.trim();
    if (!name) return;
    const existing = manual.find((c) => c.name === name);
    if (!existing) {
      const query = toQuery({ ...emptyFilter(), tag: name }, false, 0);
      if ((await guard(api.saveCollection(0, name, query))) === undefined) return;
    }
    topic = null;
    await tagSelected(existing?.filter.tag ?? name, true, name);
  }

  function addTo(id: string) {
    const c = manual.find((c) => String(c.id) === id);
    if (c?.filter.tag) void tagSelected(c.filter.tag, true, c.name);
  }

  const focus = (node: HTMLElement) => node.focus();

  onMount(() => {
    const scroll = memory.scroll;
    void reload().then(async () => {
      await tick();
      box?.scrollTo(0, scroll);
    });
    return () => {
      clearTimeout(timer);
      clearTimeout(undoTimer);
    };
  });
</script>

<div class="scroll" bind:this={box} onscroll={() => (memory.scroll = box!.scrollTop)}>
  <div class="column">
    <h1>标注汇总</h1>
    <Collections
      {collections}
      {filter}
      {deleted}
      apply={(next) => show(() => ((filter = next), (deleted = false)))}
      save={saveFilter}
      remove={(id) => void removeCollection(id)}
    />
    <OverviewFilters
      {filter}
      {deleted}
      {facets}
      {change}
      showDeleted={(on) => show(() => (deleted = on))}
    />

    <div class="bar" role="status">
      <span>{data ? `共 ${data.total} 条` : "正在读取…"}</span>
      {#if !deleted && items.length}
        <button onclick={() => items.forEach((r) => selected.add(r.annotation.id))}>选中本页</button>
      {/if}
      {#if !deleted && exportName === null}
        <button onclick={() => void askExport()}>导出 Markdown</button>
      {/if}
      {#if message}<span>{message}</span>{/if}
    </div>

    {#if exportName !== null}
      <form class="bar" onsubmit={runExport}>
        <input bind:value={exportName} maxlength="40" aria-label="导出的文件名" use:focus />
        <button class="primary" type="submit" disabled={!exportName.trim() || exporting}>
          {exporting ? "正在导出…" : "导出当前筛选"}
        </button>
        <button type="button" onclick={() => (exportName = null)}>取消</button>
      </form>
    {/if}

    {#if selected.size}
      <div class="bar selection">
        <strong>已选 {selected.size} 条</strong>
        {#if manual.length}
          <select aria-label="加入主题本" value="" onchange={(e) => addTo(e.currentTarget.value)}>
            <option value="">加入主题本…</option>
            {#each manual as c (c.id)}<option value={String(c.id)}>{c.name}</option>{/each}
          </select>
        {/if}
        {#if topic === null}
          <button onclick={() => (topic = "")}>新建主题本</button>
        {:else}
          <form class="bar" onsubmit={newTopic}>
            <input bind:value={topic} maxlength="20" placeholder="主题本名字" aria-label="新主题本名字" use:focus />
            <button class="primary" type="submit" disabled={!topic.trim()}>建立并加入</button>
            <button type="button" onclick={() => (topic = null)}>取消</button>
          </form>
        {/if}
        {#if activeTag !== null}
          <button onclick={() => void tagSelected(activeTag, false, activeTag)}>移出主题本</button>
        {/if}
        <button onclick={() => selected.clear()}>取消选择</button>
      </div>
    {/if}

    {#if data && !data.total}
      <EmptyState
        kind="mark"
        title={deleted ? "没有已删除的标注" : "没有符合条件的标注"}
        hint={deleted ? "" : "换个筛选条件试试。"}
      />
    {/if}
    <ul>
      {#each items as row (row.annotation.id)}
        {@const id = row.annotation.id}
        <OverviewItem
          {row}
          selected={selected.has(id)}
          select={(on) => (on ? selected.add(id) : selected.delete(id))}
          open={() => open(row)}
          copy={(text) => void copy(text)}
          remove={() => void remove(id)}
          restore={() => void restore(id)}
        />
      {/each}
    </ul>

    {#if pages > 1}
      <div class="bar">
        <button disabled={page === 0} onclick={() => void turn(-1)}>上一页</button>
        <span>第 {page + 1} / {pages} 页</span>
        <button disabled={page + 1 >= pages} onclick={() => void turn(1)}>下一页</button>
      </div>
    {/if}
  </div>

  {#if undo !== null}
    <div class="toast" role="status">
      <span>已删除 1 条标注</span>
      <button class="primary" onclick={() => undo && void restore(undo)}>撤销</button>
    </div>
  {/if}
</div>

<style>
  .scroll {
    height: 100%;
    overflow-y: auto;
  }
  .column {
    display: flex;
    flex-direction: column;
    gap: 12px;
    max-width: 900px;
    margin: 0 auto;
    padding: 12px 16px 80px;
  }
  h1 {
    margin: 0;
    padding-bottom: 8px;
    border-bottom: 1px solid var(--line);
    font-size: 1.5em;
  }
  .bar {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
    align-items: center;
  }
  .selection {
    position: sticky;
    top: 0;
    z-index: 1;
    padding: 8px;
    background: var(--panel);
    border: 1px solid var(--line);
    border-radius: var(--radius);
  }
  input {
    min-height: 44px;
    font: inherit;
  }
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  .toast {
    position: fixed;
    bottom: 16px;
    left: 50%;
    transform: translateX(-50%);
    display: flex;
    gap: 12px;
    align-items: center;
    padding: 8px 14px;
    background: var(--panel);
    border: 1px solid var(--line);
    border-radius: var(--radius);
    white-space: nowrap;
  }
</style>
