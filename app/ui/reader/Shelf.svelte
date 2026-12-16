<script lang="ts">
  import { fileSrc } from "./api.ts";
  import type { IssueView, LastRead } from "./types.ts";
  import VirtualList, { type ListMemory } from "./VirtualList.svelte";

  let {
    issues,
    resume,
    memory,
    openIssue,
    openArticle,
    importFiles,
    openBookmarks,
    busy,
  }: {
    issues: IssueView[];
    resume: LastRead | null;
    memory: ListMemory;
    openIssue: (id: number) => void;
    openArticle: (issueId: number, articleId: number) => void;
    importFiles: () => void;
    openBookmarks: () => void;
    busy: boolean;
  } = $props();

  const CARD = 220;
  let width = $state(900);
  const columns = $derived(Math.max(1, Math.floor(width / CARD)));

  type Row = { id: string; issues: IssueView[] | null };
  const rows = $derived.by(() => {
    const out: Row[] = [{ id: "head", issues: null }];
    for (let i = 0; i < issues.length; i += columns) {
      const group = issues.slice(i, i + columns);
      out.push({ id: `r${columns}-${group[0].id}`, issues: group });
    }
    return out;
  });
</script>

<div class="shelf" bind:clientWidth={width}>
  <VirtualList items={rows} key={(r) => r.id} estimate={(r) => (r.issues ? 390 : 80)} {memory}>
    {#snippet row(r)}
      {#if r.issues}
        <div class="grid" style:grid-template-columns="repeat({columns}, minmax(0, 1fr))">
          {#each r.issues as issue (issue.id)}
            <button class="card" onclick={() => openIssue(issue.id)}>
              <span class="cover">
                {#if issue.cover_path}
                  <img src={fileSrc(null, issue.cover_path)} alt="" loading="lazy" decoding="async" />
                {/if}
              </span>
              <strong>{issue.date}{issue.weekend ? "（周末版）" : ""}</strong>
              <span>{issue.paper}</span>
              <span class="muted">已读 {issue.finished_count} / {issue.article_count} 篇</span>
            </button>
          {/each}
        </div>
      {:else}
        <div class="head">
          <button class="primary" onclick={importFiles} disabled={busy}>导入报纸</button>
          <button onclick={openBookmarks}>书签</button>
          {#if resume}
            <button class="primary" onclick={() => openArticle(resume.issue_id, resume.article_id)}>
              继续阅读：{resume.title}
            </button>
          {/if}
          {#if !issues.length}
            <p>还没有报纸。点「导入报纸」，或把 PDF 拖进窗口。</p>
          {/if}
        </div>
      {/if}
    {/snippet}
  </VirtualList>
</div>

<style>
  .shelf {
    height: 100%;
  }
  .head {
    display: flex;
    flex-wrap: wrap;
    gap: 12px;
    padding: 16px;
  }
  .grid {
    display: grid;
    gap: 14px;
    padding: 0 16px 14px;
  }
  .card {
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding: 10px;
    text-align: left;
  }
  .cover {
    display: block;
    height: 250px;
    overflow: hidden;
    background: var(--line);
  }
  img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    object-position: top;
  }
  .muted {
    color: var(--muted);
  }
</style>
