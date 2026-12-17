<!-- 一次 AI 请求（翻译或讲解）：没配置时灰掉并说明；结果是纯文本，不当 HTML 或 Markdown 渲染。 -->
<script lang="ts">
  import { onMount } from "svelte";
  import * as api from "./api.ts";
  import { ai, loadAi, nextAiId } from "./state.svelte.ts";
  import type { AiOutcome } from "./types.ts";

  let {
    purpose,
    articleId,
    text,
    auto = false,
  }: {
    purpose: "translate" | "explain";
    articleId: number;
    /** 选中的文字，只有它会被发出去 */
    text: string;
    /** 一出现就开始（翻译卡片）；否则等点按钮 */
    auto?: boolean;
  } = $props();

  const LABEL = { translate: "翻译", explain: "请 AI 讲解" } as const;
  const RUNNING = { translate: "正在翻译…", explain: "正在请 AI 讲解…" } as const;

  let running = $state<number | null>(null);
  let outcome = $state.raw<AiOutcome | null>(null);

  async function run() {
    if (running !== null) return;
    const id = nextAiId();
    running = id;
    outcome = null;
    const send = purpose === "translate" ? api.translateSelection : api.explainSentence;
    try {
      outcome = await send(id, articleId, text);
    } catch (e) {
      outcome = { status: "failed", message: `操作失败：${e}` };
    }
    running = null;
  }

  const cancel = () => running !== null && void api.cancelAi(running);

  onMount(() => {
    void loadAi().then(() => auto && ai.configured && void run());
    return () => cancel();
  });
</script>

{#if !ai.configured}
  <div class="row">
    <button class="off" aria-disabled="true" aria-describedby="ai-note-{purpose}">{LABEL[purpose]}</button>
    <span id="ai-note-{purpose}" class="note" role="status">尚未配置 AI</span>
  </div>
{:else if running !== null}
  <div class="row" role="status">
    <span>{RUNNING[purpose]}</span>
    <button onclick={cancel}>取消</button>
  </div>
{:else if outcome?.status === "ok"}
  <p class="text" lang="zh-CN">{outcome.text}</p>
{:else}
  {#if outcome?.status === "failed"}
    <p class="note" role="alert">{outcome.message}</p>
  {:else if outcome?.status === "cancelled"}
    <p class="muted" role="status">已取消</p>
  {:else if outcome?.status === "not_configured"}
    <p class="note" role="status">尚未配置 AI</p>
  {/if}
  <button class="primary" onclick={() => void run()}>
    {outcome ? "重试" : LABEL[purpose]}
  </button>
{/if}

<style>
  .row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 10px;
    margin: 8px 0;
  }
  .off {
    opacity: 0.45;
    cursor: default;
  }
  .note {
    color: var(--warn);
  }
  .muted {
    color: var(--muted);
  }
  .text {
    white-space: pre-wrap;
    margin: 8px 0;
  }
</style>
