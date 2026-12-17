<!-- 关于：版本、第三方组件和许可证。全部读安装目录里的本地文件，不联网。 -->
<script lang="ts">
  import { onMount } from "svelte";
  import * as api from "./api.ts";
  import type { AboutInfo, Component } from "./types.ts";

  let info = $state.raw<AboutInfo | null>(null);
  let message = $state("");
  let shown = $state<string | null>(null);
  let text = $state("");
  let next = $state<number | null>(null);
  let loading = $state(false);

  onMount(() => {
    api.aboutInfo().then(
      (found) => (info = found),
      () => (message = "读不到组件清单，请重新安装读报。"),
    );
  });

  async function more(file: string, from: number) {
    loading = true;
    try {
      const part = await api.readLicense(file, from);
      if (shown !== file) return;
      text += part.text;
      next = part.next;
    } catch (e) {
      message = String(e);
    } finally {
      loading = false;
    }
  }

  function toggle(c: Component) {
    message = "";
    if (shown === c.file) {
      shown = null;
      text = "";
      next = null;
      return;
    }
    shown = c.file;
    text = "";
    next = null;
    void more(c.file, 0);
  }
</script>

<div class="scroll">
  <div class="column">
    <h1>关于读报</h1>
    {#if info}
      <p class="ver">版本 {info.version}</p>
    {/if}
    <p>
      读报把 PDF 报纸重新排成适合阅读的文章，并支持标注、查词和导出笔记。所有数据都保存在这台电脑上，应用本身不联网。
    </p>

    <h2>第三方组件与许可证</h2>
    <p class="muted">下面这些组件随读报一起安装。点「查看许可证」可以离线阅读全文。</p>
    {#if message}<p class="notice" role="status">{message}</p>{/if}
    <ul>
      {#each info?.components ?? [] as c (c.file)}
        <li>
          <div class="head">
            <span>
              <strong>{c.name}</strong>
              {#if c.version}<span class="muted">{c.version}</span>{/if}
              <span class="muted">· {c.license} · {c.use}</span>
            </span>
            <button aria-expanded={shown === c.file} onclick={() => toggle(c)}>
              {shown === c.file ? "收起" : "查看许可证"}
            </button>
          </div>
          {#if shown === c.file}
            <pre>{text}</pre>
            {#if loading}<p class="muted">正在读取…</p>{/if}
            {#if next !== null && !loading}
              <button onclick={() => more(c.file, next!)}>再显示一段</button>
            {/if}
          {/if}
        </li>
      {/each}
    </ul>
  </div>
</div>

<style>
  .scroll {
    height: 100%;
    overflow-y: auto;
  }
  .column {
    max-width: 800px;
    margin: 0 auto;
    padding: 0 16px 48px;
    overflow-wrap: anywhere;
  }
  h2 {
    margin: 28px 0 4px;
    font-size: 1.15em;
  }
  .ver {
    margin: 0 0 12px;
    color: var(--muted);
  }
  ul {
    list-style: none;
    margin: 12px 0 0;
    padding: 0;
  }
  li {
    padding: 10px 0;
    border-bottom: 1px solid var(--line);
  }
  .head {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: 12px;
    flex-wrap: wrap;
  }
  pre {
    margin: 10px 0;
    padding: 12px;
    max-height: 60vh;
    overflow: auto;
    white-space: pre-wrap;
    font-family: var(--font-ui);
    font-size: 0.8em;
    line-height: 1.5;
    background: var(--panel);
    border: 1px solid var(--line);
  }
  .muted {
    color: var(--muted);
  }
  .notice {
    padding: 8px 12px;
    background: var(--panel);
    border: 1px solid var(--line);
  }
</style>
