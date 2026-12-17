<!-- 删除一期：说明会发生什么，可先导出笔记，二选一的删除方式。导出失败就不删。 -->
<script lang="ts">
  import { onMount } from "svelte";
  import { pickFolder, setExportFolder } from "../export/api.ts";
  import * as api from "./api.ts";
  import {
    actionLabel,
    blocker,
    exportByDefault,
    exportState,
    failureText,
    mineLine,
    readLine,
    shouldExport,
    type RemoveMode,
  } from "./deleteIssue.ts";
  import type { DeleteInfo, DeleteResult, IssueView } from "./types.ts";

  let {
    issue,
    close,
    done,
  }: {
    issue: IssueView;
    close: () => void;
    /** 删完了；`mode` 是用户选的方式 */
    done: (result: DeleteResult, mode: RemoveMode) => void;
  } = $props();

  let dialog: HTMLDialogElement;
  let info = $state.raw<DeleteInfo | null>(null);
  let mode = $state<RemoveMode>("remove");
  let wantExport = $state(false);
  let busy = $state(false);
  let error = $state("");

  const exportKind = $derived(info ? exportState(info) : "none");
  const stop = $derived(info ? blocker(info, wantExport, busy) : "正在读取…");

  async function load() {
    try {
      info = await api.issueDeleteInfo(issue.id);
      wantExport = exportByDefault(info);
    } catch (e) {
      error = `读取失败：${failureText(e)}`;
    }
  }

  async function choose() {
    error = "";
    try {
      const picked = await pickFolder();
      if (!picked) return;
      await setExportFolder(picked);
      await load();
    } catch (e) {
      error = `操作失败：${failureText(e)}`;
    }
  }

  async function submit() {
    if (!info || stop) return;
    busy = true;
    error = "";
    try {
      const result = await api.deleteIssue(issue.id, mode === "erase", shouldExport(info, wantExport));
      dialog.close();
      done(result, mode);
    } catch (e) {
      error = failureText(e);
    } finally {
      busy = false;
    }
  }

  onMount(() => {
    dialog.showModal();
    void load();
  });
</script>

<dialog
  bind:this={dialog}
  aria-label="删除这一期"
  onkeydown={(e) => {
    if (e.key !== "Escape") return;
    e.preventDefault();
    if (!busy) close();
  }}
  onclose={close}
>
  <header>
    <h2>删除这一期</h2>
  </header>
  <p class="which"><span lang="en">{issue.paper}</span> · {issue.date}{issue.weekend ? "（周末版）" : ""}</p>

  {#if info}
    <p>{readLine(info)}</p>
    <p>{mineLine(info)}</p>

    {#if exportKind !== "none"}
      <div class="export">
        <label>
          <input type="checkbox" bind:checked={wantExport} disabled={busy} />
          先导出笔记
        </label>
        {#if exportKind === "done"}
          <p class="muted">已导出：上次导出之后，这一期的划线和笔记没有改动。</p>
        {:else}
          <p class="muted">会把全部笔记完整导出一遍（含这一期），导出失败就不会删除。</p>
        {/if}
        {#if info.export_ready}
          <p class="muted" title={info.export_folder}>导出到：{info.export_folder}</p>
        {:else}
          <p class="muted">还没有可用的导出文件夹。</p>
          <button onclick={choose} disabled={busy}>选择导出文件夹…</button>
        {/if}
      </div>
    {/if}

    <fieldset disabled={busy}>
      <legend>删除方式</legend>
      <label>
        <input type="radio" name="mode" value="remove" bind:group={mode} />
        <span>
          <strong>仅从书架移除</strong>（默认）
          <small>
            笔记、划线、书签、生词保留。资料库里的副本（PDF、页面图、配图）移到回收站，30 天内可恢复。
          </small>
        </span>
      </label>
      <label>
        <input type="radio" name="mode" value="erase" bind:group={mode} />
        <span>
          <strong>彻底删除</strong>
          <small>
            立即删除资料库里的副本（PDF、页面图、配图），不可恢复。笔记和划线的文字仍保留。
          </small>
        </span>
      </label>
    </fieldset>

    <p class="muted">
      不会改动你当初导入的那个原文件。删除后，这一期的划线在「标注汇总」里标为「原文已删除」，不能跳转；重新导入同一期后恢复。
    </p>
  {/if}

  {#if error}<p role="alert" class="warn">{error}</p>{/if}

  <div class="row">
    <button onclick={close} disabled={busy}>取消</button>
    <button
      class={mode === "erase" ? "danger" : "primary"}
      aria-disabled={Boolean(stop)}
      aria-describedby="delete-hint"
      onclick={submit}
    >
      {busy ? "正在处理…" : actionLabel(mode)}
    </button>
    <span id="delete-hint" class="muted">{info && stop && !busy ? stop : ""}</span>
  </div>
</dialog>

<style>
  dialog {
    box-sizing: border-box;
    width: min(540px, calc(100vw - 32px));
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
  h2 {
    margin: 0;
    font-size: 1em;
  }
  p {
    margin: 8px 0;
  }
  .which {
    color: var(--muted);
  }
  .muted,
  small {
    color: var(--muted);
  }
  .export {
    margin: 12px 0;
    padding: 8px 12px;
    background: var(--panel);
    border-radius: var(--radius);
  }
  fieldset {
    margin: 12px 0;
    padding: 8px 12px;
    border: 1px solid var(--line);
    border-radius: var(--radius);
  }
  fieldset label {
    display: flex;
    gap: 8px;
    align-items: flex-start;
    padding: 6px 0;
  }
  small {
    display: block;
  }
  .row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
    margin-top: 12px;
  }
  .warn {
    color: var(--warn);
  }
  .danger {
    color: var(--warn);
    border-color: var(--warn);
  }
  button[aria-disabled="true"] {
    opacity: 0.5;
    cursor: not-allowed;
  }
</style>
