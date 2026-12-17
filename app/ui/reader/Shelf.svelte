<script lang="ts">
  import Welcome from "../about/Welcome.svelte";
  import Icon from "../icons/Icon.svelte";
  import { SvelteMap } from "svelte/reactivity";
  import { fileSrc } from "./api.ts";
  import { dayName, shelfRows, splitShelf, type OpenGroups, type ShelfRow } from "./shelf.ts";
  import type { DeleteResult, IssueView, LastRead } from "./types.ts";
  import ExportDialog from "../export/ExportDialog.svelte";
  import DeleteIssueDialog from "./DeleteIssueDialog.svelte";
  import type { RemoveMode } from "./deleteIssue.ts";
  import VirtualList, { type ListMemory } from "./VirtualList.svelte";

  let {
    issues,
    resume,
    memory,
    open,
    setOpen,
    lastRead,
    openIssue,
    openArticle,
    importFiles,
    openBookmarks,
    openMarks,
    openVocab,
    openAbout,
    removed,
    busy,
  }: {
    issues: IssueView[];
    resume: LastRead | null;
    memory: ListMemory;
    open: OpenGroups;
    setOpen: (open: OpenGroups) => void;
    lastRead: (issueId: number) => Promise<LastRead | null>;
    openIssue: (id: number) => void;
    openArticle: (issueId: number, articleId: number) => void;
    importFiles: () => void;
    openBookmarks: () => void;
    openMarks: () => void;
    openVocab: () => void;
    openAbout: () => void;
    /** 某一期删完了 */
    removed: (result: DeleteResult, mode: RemoveMode) => void;
    busy: boolean;
  } = $props();

  let exporting = $state(false);
  let deleting = $state.raw<IssueView | null>(null);
  const shelf = $derived(splitShelf(issues));

  type Row = { id: string; type: "bar" | "welcome" | "latest" } | ShelfRow;
  const rows = $derived.by((): Row[] => [
    { id: "bar", type: "bar" },
    ...(issues.length ? [] : [{ id: "welcome", type: "welcome" } as const]),
    ...(shelf.latest ? [{ id: "latest", type: "latest" } as const] : []),
    ...shelfRows(shelf.rest, open),
  ]);
  const HEIGHTS = { bar: 76, welcome: 520, latest: 340, year: 62, month: 58, day: 36, issue: 112 };

  // 只查渲染到的期；回到书架时组件重建，重新查
  const last = new SvelteMap<number, LastRead | null>();
  function load(_node: HTMLElement, id: number) {
    if (last.has(id)) return;
    lastRead(id).then(
      (found) => last.set(id, found),
      () => {},
    );
  }
</script>

{#snippet cover(issue: IssueView)}
  <span class="cover">
    {#if issue.cover_path}
      <img src={fileSrc(null, issue.cover_path)} alt="" loading="lazy" decoding="async" />
    {/if}
  </span>
{/snippet}

{#snippet status(issue: IssueView)}
  {@const at = last.get(issue.id)}
  <span class="muted">
    {#if at === null && !issue.finished_count}
      未读 · 共 {issue.article_count} 篇
    {:else}
      已读 {issue.finished_count} / {issue.article_count} 篇
    {/if}
  </span>
  {#if at}<span class="muted clip">读到《<span lang="en">{at.title}</span>》</span>{/if}
{/snippet}

<VirtualList items={rows} key={(r) => r.id} estimate={(r) => HEIGHTS[r.type]} {memory}>
  {#snippet row(r)}
    <div class="column">
      {#if r.type === "bar"}
        <div class="bar">
          <button class="primary" onclick={importFiles} disabled={busy}>导入报纸</button>
          <button onclick={openBookmarks}>书签</button>
          <button onclick={openMarks}>标注汇总</button>
          <button onclick={openVocab}>生词本</button>
          <button onclick={() => (exporting = true)}>导出</button>
          <button class="about" onclick={openAbout}>关于</button>
          {#if resume && resume.issue_id !== shelf.latest?.id}
            <button onclick={() => openArticle(resume.issue_id, resume.article_id)}>
              继续阅读：{resume.title}
            </button>
          {/if}
        </div>
      {:else if r.type === "welcome"}
        <Welcome {importFiles} {busy} />
      {:else if r.type === "latest"}
        {@const issue = shelf.latest!}
        {@const at = last.get(issue.id)}
        <div class="latest" use:load={issue.id}>
          <button class="big" aria-label="打开 {issue.date} 的目录" onclick={() => openIssue(issue.id)}>
            {@render cover(issue)}
          </button>
          <div class="info">
            <span class="muted">最新一期</span>
            <h1>{issue.date.slice(0, 4)}年{dayName(issue.date)}</h1>
            <span>
              {issue.paper}{issue.weekend ? " · 周末版" : ""}
              {#if issue.volume}· 卷 {issue.volume}{/if}
              {#if issue.number}· 第 {issue.number} 号{/if}
            </span>
            <progress max={issue.article_count || 1} value={issue.finished_count}></progress>
            {@render status(issue)}
            <div class="bar">
              <button
                class="primary"
                onclick={() => (at ? openArticle(issue.id, at.article_id) : openIssue(issue.id))}
              >
                {at || issue.finished_count ? "继续阅读" : "开始阅读"}
              </button>
              <button onclick={() => openIssue(issue.id)}>本期目录</button>
              <button onclick={() => (deleting = issue)}>删除此期…</button>
            </div>
          </div>
        </div>
      {:else if r.type === "year" || r.type === "month"}
        <button
          class="group {r.type}"
          aria-expanded={r.open}
          onclick={() => setOpen({ ...open, [r.key]: !r.open })}
        >
          <Icon name={r.open ? "down" : "right"} />
          {r.name}
          <span class="muted">{r.count} 期</span>
        </button>
      {:else if r.type === "day"}
        <h2>{r.name}</h2>
      {:else if r.type === "issue"}
        <div class="issue-row">
          <button class="issue" use:load={r.issue.id} onclick={() => openIssue(r.issue.id)}>
            {@render cover(r.issue)}
            <span class="info">
              <strong>{r.issue.paper}{r.issue.weekend ? "（周末版）" : ""}</strong>
              {@render status(r.issue)}
            </span>
          </button>
          <button class="del" aria-label="删除 {r.issue.date} 这一期" onclick={() => (deleting = r.issue)}>
            删除此期…
          </button>
        </div>
      {/if}
    </div>
  {/snippet}
</VirtualList>

{#if exporting}
  <ExportDialog close={() => (exporting = false)} />
{/if}

{#if deleting}
  <DeleteIssueDialog
    issue={deleting}
    close={() => (deleting = null)}
    done={(result, mode) => {
      deleting = null;
      removed(result, mode);
    }}
  />
{/if}

<style>
  .column {
    max-width: 860px;
    margin: 0 auto;
    padding: 0 16px;
    overflow-wrap: anywhere;
  }
  .bar {
    display: flex;
    flex-wrap: wrap;
    gap: 12px;
    padding: 16px 0;
    margin-bottom: 16px;
    border-bottom: 1px solid var(--line);
  }
  .latest {
    display: flex;
    flex-wrap: wrap;
    gap: 20px;
    padding-bottom: 20px;
  }
  .big {
    flex: 0 1 230px;
    padding: 8px;
    background: var(--panel);
    border-radius: var(--radius);
  }
  .cover {
    display: block;
    overflow: hidden;
    background: var(--line);
    border: 1px solid var(--line);
  }
  .big .cover {
    /* 高缩放时封面不能把「继续阅读」挤出屏幕 */
    height: min(300px, 40vh);
  }
  img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    object-position: top;
  }
  .info {
    flex: 1 1 260px;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  h1 {
    margin: 0;
    font-size: 1.8em;
    line-height: 1.25;
  }
  h2 {
    margin: 0;
    padding: 6px 0;
    font-family: var(--font-ui);
    font-size: 0.8em;
    font-weight: 600;
    letter-spacing: 0.08em;
    color: var(--muted);
  }
  progress {
    width: 100%;
    accent-color: var(--accent);
  }
  /* 年、月、期：去掉按钮的底色，用细线分隔，像目录页 */
  .group,
  .issue {
    background: none;
    border-color: transparent;
    border-radius: 0;
    border-bottom-color: var(--line);
  }
  .group:hover:not(:disabled),
  .issue:hover:not(:disabled) {
    background: var(--panel);
    border-color: transparent;
    border-bottom-color: var(--line);
  }
  .group {
    width: 100%;
    margin-bottom: 8px;
    text-align: left;
  }
  .year {
    font-family: var(--font-serif);
    font-size: 1.2em;
    font-weight: 600;
  }
  .month {
    padding-left: 32px;
  }
  .issue {
    display: flex;
    gap: 14px;
    width: 100%;
    margin-bottom: 8px;
    text-align: left;
  }
  .issue-row {
    display: flex;
    align-items: flex-start;
    gap: 8px;
  }
  .issue-row .issue {
    flex: 1 1 auto;
    min-width: 0;
  }
  .del {
    flex: none;
    align-self: center;
    margin-bottom: 8px;
  }
  .issue .cover {
    flex: 0 0 60px;
    height: 84px;
  }
  .about {
    margin-left: auto;
  }
  .clip {
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
  .muted {
    color: var(--muted);
  }
</style>
