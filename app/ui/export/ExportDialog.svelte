<!-- 导出到 Obsidian：选文件夹、导出、看结果。没选文件夹时「导出」灰掉。 -->
<script lang="ts">
  import { onMount } from "svelte";
  import * as api from "./api.ts";
  import { autoLine, shortPath, summary } from "./logic.ts";
  import type { ExportReport, ExportStatus } from "./types.ts";

  let { close }: { close: () => void } = $props();

  let dialog: HTMLDialogElement;
  let status = $state<ExportStatus | null>(null);
  let report = $state.raw<ExportReport | null>(null);
  let busy = $state(false);
  let error = $state("");

  async function guard<T>(work: Promise<T>): Promise<T | undefined> {
    error = "";
    try {
      return await work;
    } catch (e) {
      error = `操作失败：${e}`;
    }
  }

  async function choose() {
    const picked = await guard(api.pickFolder());
    if (!picked) return;
    const next = await guard(api.setExportFolder(picked));
    if (next) {
      status = next;
      report = null;
    }
  }

  async function clear() {
    const next = await guard(api.setExportFolder(null));
    if (next) {
      status = next;
      report = null;
    }
  }

  async function toggleAuto(on: boolean) {
    await guard(api.setExportAuto(on));
    const next = await guard(api.exportStatus());
    if (next) status = next;
  }

  async function toggleCallout(on: boolean) {
    const next = await guard(api.setExportCallout(on));
    if (next) status = next;
  }

  async function run() {
    // 灰按钮点了只是提示，不报错、不写任何东西
    if (!status?.ready || busy) return;
    busy = true;
    report = null;
    const done = await guard(api.exportObsidian());
    busy = false;
    if (done) report = done;
  }

  onMount(() => {
    dialog.showModal();
    void guard(api.exportStatus()).then((s) => s && (status = s));
    let stop = () => {};
    void api.onAutoDone((r) => status && (status = { ...status, last_auto: r })).then((f) => (stop = f));
    return () => stop();
  });
</script>

<dialog
  bind:this={dialog}
  aria-label="导出到 Obsidian"
  onkeydown={(e) => {
    if (e.key !== "Escape") return;
    e.preventDefault();
    close();
  }}
  onclose={close}
>
  <header>
    <h2>导出到 Obsidian</h2>
    <button onclick={close}>关闭</button>
  </header>

  <p class="muted">
    把划线摘录、笔记、颜色、标签和出处写成 Markdown 文件，另外导出生词本和每个主题本。不导出整篇文章原文。
    只会写进你选的文件夹；你在文件里「我的补充」下面写的内容不会被覆盖。
  </p>

  <section aria-label="导出文件夹">
    <h3>导出文件夹</h3>
    {#if status?.folder}
      <p class="folder" title={status.folder}>{shortPath(status.folder)}</p>
    {:else}
      <p class="muted">还没有选择</p>
    {/if}
    <div class="row">
      <button onclick={choose}>{status?.folder ? "更改…" : "选择文件夹…"}</button>
      {#if status?.folder}<button onclick={clear}>清除</button>{/if}
    </div>
  </section>

  <label class="option">
    <input
      type="checkbox"
      checked={status?.callout ?? false}
      onchange={(e) => void toggleCallout(e.currentTarget.checked)}
    />
    用 Obsidian 的 Callout 语法显示划线（按颜色区分「引文」「重点」等）
  </label>

  <label class="option">
    <input
      type="checkbox"
      checked={status?.auto ?? false}
      onchange={(e) => void toggleAuto(e.currentTarget.checked)}
    />
    标注变化 10 秒后自动更新导出文件（默认关闭；需要先选好文件夹）
  </label>
  {#if status?.auto && status.last_auto}
    <p class="muted" aria-live="polite">{autoLine(status.last_auto)}</p>
    {#if status.last_auto.report?.skipped.length}
      <ul>
        {#each status.last_auto.report.skipped as s (s.path)}
          <li><span class="clip" title={s.path}>{shortPath(s.path)}</span>：{s.reason}</li>
        {/each}
      </ul>
    {/if}
  {/if}

  <div class="row">
    <button
      class="primary"
      aria-disabled={!status?.ready || busy}
      aria-describedby="export-hint"
      onclick={run}
    >
      {busy ? "正在导出…" : "导出"}
    </button>
    <span id="export-hint" class="muted">{status && !status.ready ? status.hint : ""}</span>
  </div>

  {#if error}<p role="alert" class="warn">{error}</p>{/if}

  {#if report}
    <section aria-label="导出结果" aria-live="polite">
      <p>{summary(report)}</p>
      {#if report.skipped.length}
        <ul>
          {#each report.skipped as s (s.path)}
            <li><span class="clip" title={s.path}>{shortPath(s.path)}</span>：{s.reason}</li>
          {/each}
        </ul>
      {/if}
    </section>
  {/if}
</dialog>

<style>
  dialog {
    box-sizing: border-box;
    width: min(560px, calc(100vw - 32px));
    max-height: calc(100vh - 32px);
    padding: 16px 24px 20px;
    overflow: auto;
    color: var(--fg);
    background: var(--bg);
    border: 1px solid var(--muted);
    border-radius: var(--radius-lg);
  }
  dialog::backdrop {
    background: var(--scrim);
  }
  header,
  .row {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }
  header {
    justify-content: space-between;
  }
  h2,
  h3 {
    margin: 0;
    font-size: 1em;
  }
  h3 {
    margin-top: 16px;
    padding-bottom: 4px;
    border-bottom: 1px solid var(--line);
    font-family: var(--font-ui);
    font-size: 0.8em;
    font-weight: 600;
    letter-spacing: 0.08em;
    color: var(--muted);
  }
  .folder {
    margin: 4px 0;
    word-break: break-all;
  }
  .row {
    margin: 8px 0;
  }
  button {
    min-height: 44px;
  }
  button[aria-disabled="true"] {
    opacity: 0.5;
    cursor: not-allowed;
  }
  .option {
    display: flex;
    align-items: center;
    gap: 8px;
    min-height: 44px;
  }
  .option input {
    width: 20px;
    height: 20px;
  }
  .muted {
    color: var(--muted);
  }
  .warn {
    color: var(--warn);
  }
  ul {
    padding-left: 1.2em;
  }
  .clip {
    word-break: break-all;
  }
</style>
