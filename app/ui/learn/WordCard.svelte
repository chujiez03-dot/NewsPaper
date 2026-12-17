<!-- 查词卡：选中一个英文词后弹出。词条在本机词典里查，不联网。 -->
<script lang="ts">
  import Icon from "../icons/Icon.svelte";
  import { onMount } from "svelte";
  import { place, type Anchor } from "../annotate/dom.ts";
  import * as api from "./api.ts";
  import type { Entry, LookupView, VocabWord } from "./types.ts";
  import { brief, FREQUENCY, SUGGEST_AFTER } from "./words.ts";

  let {
    word,
    spot,
    anchor,
    close,
  }: {
    /** 选中的词（已去掉空白） */
    word: string;
    /** 在文章里的位置，用来取原句和出处 */
    spot: { articleId: number; pid: string; offset: number };
    anchor: Anchor;
    close: () => void;
  } = $props();

  let view = $state.raw<LookupView | null>(null);
  let record = $state.raw<VocabWord | null>(null);
  let error = $state("");
  let more = $state(false);

  const found = $derived(view?.lookup ?? null);
  const entry = $derived<Entry | null>(found?.entry ?? null);
  const lemma = $derived(entry?.word ?? word.toLowerCase());
  const inBook = $derived(record?.in_book ?? false);

  async function guard<T>(work: Promise<T>): Promise<T | undefined> {
    try {
      return await work;
    } catch (e) {
      error = `操作失败：${e}`;
    }
  }

  async function toggle() {
    if (inBook && record) {
      await guard(api.removeWord(record.id));
      record = { ...record, in_book: false };
      return;
    }
    const id = await guard(
      api.addWord({
        article_id: spot.articleId,
        pid: spot.pid,
        offset: spot.offset,
        surface: word,
        lemma,
        meaning: entry?.translation ?? null,
      }),
    );
    if (id === undefined) return;
    const page = await guard(api.vocabPage(lemma, 0, 5));
    record = page?.items.find((i) => i.word.id === id)?.word ?? record;
  }

  onMount(() => {
    void guard(api.lookupWord(word)).then((v) => {
      view = v ?? null;
      record = v?.word ?? null;
    });
  });
</script>

<svelte:window onkeydown={(e) => e.key === "Escape" && close()} />

<!-- 按下时不能抢走选区 -->
<!-- svelte-ignore a11y_interactive_supports_focus -->
<div
  class="card"
  role="dialog"
  aria-label="查词"
  data-annotate-popup
  onpointerdown={(e) => e.target instanceof HTMLButtonElement || e.preventDefault()}
  use:place={anchor}
>
  <div class="head">
    <strong lang="en">{lemma}</strong>
    {#if entry?.phonetic}<span class="muted" lang="en">/{entry.phonetic}/</span>{/if}
    <button class="close" aria-label="关闭" onclick={close}><Icon name="close" /></button>
  </div>

  {#if error}
    <p>{error}</p>
  {:else if !view}
    <p class="muted">正在查…</p>
  {:else if !view.installed}
    <p>词典还没有安装，查不到释义。可以先把这个词加入生词本。</p>
  {:else if !entry}
    <p>词典里没有「{word}」。可以先加入生词本。</p>
  {:else}
    {#if found?.surface}
      <p class="muted">
        <span lang="en">{word}</span> 是 <span lang="en">{entry.word}</span> 的变形
      </p>
    {/if}
    <div class="tags">
      <span class="tag">{FREQUENCY[entry.frequency]}</span>
      {#if entry.collins}<span class="tag" title="柯林斯星级">{#each { length: entry.collins } as _, i (i)}<Icon name="star" size="0.9em" filled />{/each}</span>{/if}
      {#each entry.exams as exam (exam)}<span class="tag">{exam}</span>{/each}
      {#if record}<span class="muted">查过 {record.lookup_count} 次</span>{/if}
    </div>
    <p class="meaning">{brief(entry.translation)}</p>
    {#if found?.surface}
      <p class="muted"><span lang="en">{found.surface.word}</span> 自己的释义：{brief(found.surface.translation, 1)}</p>
    {/if}
    {#if more}
      <p class="meaning">{entry.translation}</p>
      {#if entry.definition}<p class="muted" lang="en">{entry.definition}</p>{/if}
    {/if}
    {#if record && !inBook && record.lookup_count >= SUGGEST_AFTER}
      <p class="hint">这个词已经查过 {record.lookup_count} 次，建议加入生词本。</p>
    {/if}
  {/if}

  <div class="actions">
    {#if view}
      <button class={inBook ? "" : "primary"} onclick={() => void toggle()}>
        {inBook ? "已在生词本（点击移出）" : "加入生词本"}
      </button>
    {/if}
    {#if entry && !more}<button onclick={() => (more = true)}>完整词条</button>{/if}
  </div>
</div>

<style>
  .card {
    position: fixed;
    z-index: 15;
    box-sizing: border-box;
    width: min(420px, calc(100vw - 16px));
    max-height: 70vh;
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
    align-items: baseline;
    gap: 10px;
  }
  .head strong {
    font-size: 1.4em;
  }
  .close {
    margin-left: auto;
  }
  p {
    margin: 8px 0;
  }
  .meaning {
    white-space: pre-line;
  }
  .muted {
    color: var(--muted);
  }
  .tags {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
  }
  .tag {
    padding: 0 8px;
    border: 1px solid var(--line);
    border-radius: var(--radius);
  }
  .hint {
    color: var(--warn);
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    margin-top: 8px;
  }
</style>
