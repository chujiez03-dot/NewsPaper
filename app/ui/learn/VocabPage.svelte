<!-- 生词本：列表、搜索、跳回原文、复习。 -->
<script lang="ts">
  import EmptyState from "../icons/EmptyState.svelte";
  import { onMount } from "svelte";
  import * as api from "./api.ts";
  import type { Grade, VocabContext, VocabItem, VocabPage } from "./types.ts";
  import { brief, dueText } from "./words.ts";

  let {
    open,
  }: {
    /** 跳回原文 */
    open: (context: VocabContext) => void;
  } = $props();

  const PAGE = 50;
  let keyword = $state("");
  let page = $state(0);
  let data = $state.raw<VocabPage | null>(null);
  let message = $state("");
  /** 刚移出、还能撤销的 */
  let undo = $state<VocabItem | null>(null);
  let undoTimer: ReturnType<typeof setTimeout> | undefined;
  /** 复习中的队列；null = 不在复习 */
  let queue = $state.raw<VocabItem[] | null>(null);
  let shown = $state(false);
  let done = $state(0);

  const pages = $derived(Math.max(1, Math.ceil((data?.total ?? 0) / PAGE)));

  async function guard<T>(work: Promise<T>): Promise<T | undefined> {
    try {
      return await work;
    } catch (e) {
      message = `操作失败：${e}`;
    }
  }

  let request = 0;
  async function load() {
    const mine = ++request;
    const found = await guard(api.vocabPage(keyword, page * PAGE, PAGE));
    if (!found || mine !== request) return;
    if (page > 0 && page * PAGE >= found.total) {
      page = Math.max(0, Math.ceil(found.total / PAGE) - 1);
      return load();
    }
    data = found;
  }

  let timer: ReturnType<typeof setTimeout> | undefined;
  function search() {
    clearTimeout(timer);
    page = 0;
    timer = setTimeout(() => void load(), 300);
  }

  async function remove(item: VocabItem) {
    await guard(api.removeWord(item.word.id));
    undo = item;
    clearTimeout(undoTimer);
    undoTimer = setTimeout(() => (undo = null), 10_000);
    await load();
  }

  async function restore() {
    if (!undo) return;
    const id = undo.word.id;
    undo = null;
    await guard(api.restoreWord(id));
    await load();
  }

  async function startReview() {
    const due = await guard(api.dueWords(100));
    if (!due?.length) {
      message = "现在没有要复习的词。";
      return;
    }
    queue = due;
    shown = false;
    done = 0;
  }

  async function grade(g: Grade) {
    if (!queue) return;
    const [first, ...rest] = queue;
    await guard(api.reviewWord(first.word.id, g));
    done += 1;
    shown = false;
    // 不认识的词排到队尾，本轮再见一次
    queue = g === "again" ? [...rest, first] : rest;
    if (!queue.length) {
      queue = null;
      message = `本轮复习了 ${done} 次。`;
      await load();
    }
  }

  const current = $derived(queue?.[0] ?? null);

  onMount(() => {
    void load();
    return () => {
      clearTimeout(timer);
      clearTimeout(undoTimer);
    };
  });
</script>

<div class="scroll">
  <div class="column">
    <h1>生词本</h1>

    {#if queue && current}
      <section class="review" aria-label="复习">
        <p class="muted">还剩 {queue.length} 个</p>
        <h2 lang="en">{current.word.lemma}</h2>
        {#if current.context}
          <p class="sentence" lang="en">{current.context.sentence}</p>
        {/if}
        {#if !shown}
          <button class="primary" onclick={() => (shown = true)}>显示释义</button>
        {:else}
          <p class="meaning">{brief(current.word.meaning ?? "（没有释义）", 6)}</p>
          <div class="bar">
            <button onclick={() => void grade("again")}>不认识</button>
            <button onclick={() => void grade("hard")}>模糊</button>
            <button class="primary" onclick={() => void grade("good")}>认识</button>
          </div>
        {/if}
        <button onclick={() => ((queue = null), void load())}>结束复习</button>
      </section>
    {:else}
      <div class="bar" role="status">
        <input
          type="search"
          bind:value={keyword}
          oninput={search}
          placeholder="搜单词或释义"
          aria-label="搜索生词"
        />
        <span>{data ? `共 ${data.total} 个` : "正在读取…"}</span>
        <button class="primary" disabled={!data?.due} onclick={() => void startReview()}>
          复习（{data?.due ?? 0}）
        </button>
        {#if message}<span>{message}</span>{/if}
      </div>

      {#if data && !data.total}
        <EmptyState
          kind="word"
          title={keyword ? "没有符合的生词" : "生词本还是空的"}
          hint={keyword ? "换个关键词试试。" : "读文章时选中一个词，点「查词」再加入。"}
        />
      {/if}
      <ul>
        {#each data?.items ?? [] as item (item.word.id)}
          {@const c = item.context}
          <li>
            <div class="top">
              <strong lang="en">{item.word.lemma}</strong>
              <span class="muted">查过 {item.word.lookup_count} 次 · {dueText(item.word.due_at)}</span>
              <button onclick={() => void remove(item)}>移出</button>
            </div>
            {#if item.word.meaning}<div class="meaning">{brief(item.word.meaning, 2)}</div>{/if}
            {#if c}
              <div class="sentence" lang="en">{c.sentence}</div>
              <button class="source" onclick={() => open(c)} disabled={c.article_id === null}>
                {c.source.date} · {c.source.title}
                {#if c.article_id === null}（这期已删除）{:else}— 回到原文{/if}
              </button>
            {/if}
          </li>
        {/each}
      </ul>

      {#if pages > 1}
        <div class="bar">
          <button disabled={page === 0} onclick={() => (page--, void load())}>上一页</button>
          <span>第 {page + 1} / {pages} 页</span>
          <button disabled={page + 1 >= pages} onclick={() => (page++, void load())}>下一页</button>
        </div>
      {/if}
    {/if}
  </div>

  {#if undo}
    <div class="toast" role="status">
      <span>已移出「{undo.word.lemma}」</span>
      <button class="primary" onclick={() => void restore()}>撤销</button>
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
    max-width: 800px;
    margin: 0 auto;
    padding: 12px 16px 80px;
    overflow-wrap: anywhere;
  }
  h1,
  h2 {
    margin: 0;
  }
  h1 {
    padding-bottom: 8px;
    border-bottom: 1px solid var(--line);
  }
  .bar {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
    align-items: center;
  }
  input {
    min-height: 44px;
    font: inherit;
  }
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  li {
    padding: 10px 12px;
    border: 1px solid var(--line);
    border-radius: var(--radius);
  }
  .top {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
    align-items: center;
  }
  .top button {
    margin-left: auto;
  }
  .meaning {
    white-space: pre-line;
  }
  .sentence {
    margin: 6px 0;
    font-style: italic;
  }
  .muted {
    color: var(--muted);
  }
  .source {
    border: 0;
    background: none;
    padding: 0;
    color: var(--accent);
    text-align: left;
  }
  .review {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 12px;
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
