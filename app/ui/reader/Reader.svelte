<!-- M4 阅读器：书架、本期目录、文章、原版页面之间切换。 -->
<script lang="ts">
  import { onMount } from "svelte";
  import * as api from "./api.ts";
  import ArticleViewer from "./ArticleView.svelte";
  import PageViewer from "./PageViewer.svelte";
  import { nextArticle } from "./progress.ts";
  import {
    clampFont,
    clampZoom,
    DEFAULTS,
    FONT,
    fromStored,
    KEYS,
    ZOOM,
    type Settings,
  } from "./settings.ts";
  import Shelf from "./Shelf.svelte";
  import TocList from "./Toc.svelte";
  import TopBar from "./TopBar.svelte";
  import type { ArticleView, ImportProgress, IssueView, LastRead, TocView } from "./types.ts";
  import { newMemory, type ListMemory } from "./VirtualList.svelte";
  import "./theme.css";

  type Screen =
    | { name: "shelf" }
    | { name: "toc"; toc: TocView }
    | { name: "article"; toc: TocView; article: ArticleView }
    | { name: "pages"; toc: TocView; label: string | null; showAds: boolean; from: Screen };

  let settings = $state.raw<Settings>(DEFAULTS);
  let screen = $state.raw<Screen>({ name: "shelf" });
  let issues = $state.raw<IssueView[]>([]);
  let resume = $state.raw<LastRead | null>(null);
  let importing = $state<ImportProgress | { file: string } | null>(null);
  let messages = $state<string[]>([]);

  const shelfMemory = newMemory();
  const tocMemories = new Map<number, ListMemory>();
  function tocMemory(issueId: number): ListMemory {
    let memory = tocMemories.get(issueId);
    if (!memory) tocMemories.set(issueId, (memory = newMemory()));
    return memory;
  }

  function apply(s: Settings) {
    document.documentElement.dataset.theme = s.theme;
    document.documentElement.style.setProperty("--reader-font-size", `${s.fontSize}px`);
  }

  function change(next: Settings) {
    const s = { ...next, zoom: clampZoom(next.zoom), fontSize: clampFont(next.fontSize) };
    const old = settings;
    settings = s;
    apply(s);
    if (s.zoom !== old.zoom) void guard(api.setZoom(s.zoom));
    for (const name of Object.keys(KEYS) as (keyof Settings)[]) {
      if (s[name] !== old[name]) void guard(api.setSetting(KEYS[name], s[name]));
    }
  }

  async function guard<T>(work: Promise<T>): Promise<T | undefined> {
    try {
      return await work;
    } catch (e) {
      messages = [`出错了：${e}`];
    }
  }

  // 快速连点时只显示最后一次要去的页面
  let request = 0;

  async function openShelf() {
    const mine = ++request;
    const loaded = await guard(Promise.all([api.listIssues(), api.lastRead(null)]));
    if (mine !== request) return;
    if (loaded) [issues, resume] = loaded;
    screen = { name: "shelf" };
  }

  async function openToc(issueId: number) {
    const mine = ++request;
    const loaded = await guard(Promise.all([api.getToc(issueId), api.lastRead(issueId)]));
    if (!loaded || mine !== request) return;
    resume = loaded[1];
    screen = { name: "toc", toc: loaded[0] };
  }

  async function openArticle(issueId: number, articleId: number) {
    const mine = ++request;
    const known = screen.name !== "shelf" && screen.toc.toc.issue.id === issueId;
    const loaded = await guard(
      Promise.all([
        known && screen.name !== "shelf" ? Promise.resolve(screen.toc) : api.getToc(issueId),
        api.getArticle(articleId),
      ]),
    );
    if (!loaded || mine !== request) return;
    screen = { name: "article", toc: loaded[0], article: loaded[1] };
  }

  function openPages(label: string | null, showAds: boolean) {
    if (screen.name === "shelf") return;
    request++;
    const from = screen.name === "pages" ? screen.from : screen;
    screen = { name: "pages", toc: screen.toc, label, showAds, from };
  }

  function back() {
    if (screen.name === "pages") {
      const from = screen.from;
      // 回到文章时重新读进度
      if (from.name === "article") {
        void openArticle(from.article.record.issue_id, from.article.record.id);
      } else screen = from;
    } else if (screen.name === "article") void openToc(screen.toc.toc.issue.id);
    else void openShelf();
  }

  function goToToc() {
    if (screen.name !== "shelf") void openToc(screen.toc.toc.issue.id);
  }

  function showOriginal() {
    if (screen.name === "article") openPages(screen.article.record.article.page_label, false);
  }

  async function importPaths(paths: string[]) {
    if (!paths.length) return;
    if (importing) {
      messages = ["正在导入，请等这一批完成"];
      return;
    }
    importing = { file: "" };
    messages = [];
    const outcomes = await guard(api.importPdfs(paths));
    importing = null;
    if (!outcomes) return;
    const words = { imported: "已导入", duplicate: "已经导入过", failed: "导入失败" };
    messages = outcomes.map(
      (o) => `${o.file}：${words[o.status]}${o.message ? `。${o.message}` : ""}`,
    );
    if (screen.name === "shelf") await openShelf();
  }

  async function importFromDialog() {
    await importPaths((await guard(api.pickPdfs())) ?? []);
  }

  function onkeydown(e: KeyboardEvent) {
    if (!e.ctrlKey || e.altKey) return;
    let zoom: number;
    if (e.key === "=" || e.key === "+") zoom = settings.zoom + ZOOM.step;
    else if (e.key === "-") zoom = settings.zoom - ZOOM.step;
    else if (e.key === "0") zoom = ZOOM.default;
    else return;
    e.preventDefault();
    change({ ...settings, zoom });
  }

  onMount(() => {
    const wheel = (e: WheelEvent) => {
      if (!e.ctrlKey || !e.deltaY) return;
      e.preventDefault();
      change({ ...settings, fontSize: settings.fontSize - Math.sign(e.deltaY) * FONT.step });
    };
    window.addEventListener("wheel", wheel, { passive: false });
    const listeners = [
      api.onImportProgress((p) => {
        if (importing) importing = p;
      }),
      api.onPdfDrop((paths) => void importPaths(paths)),
    ];
    void (async () => {
      settings = fromStored((await guard(api.getSettings())) ?? {});
      apply(settings);
      await guard(api.setZoom(settings.zoom));
      await openShelf();
    })();
    return () => {
      window.removeEventListener("wheel", wheel);
      listeners.forEach((l) => void l.then((stop) => stop()));
    };
  });

  function importText(p: ImportProgress | { file: string }): string {
    if (!("phase" in p)) return "正在准备导入…";
    const which = p.count > 1 ? `（${p.index}/${p.count}）` : "";
    const step =
      p.phase === "reading"
        ? `正在识别第 ${p.done}/${p.total} 页`
        : p.phase === "layout"
          ? "正在排版"
          : "正在保存";
    return `${which}${p.file}：${step}`;
  }
</script>

<svelte:window {onkeydown} />

<main>
  <TopBar
    {settings}
    {change}
    back={screen.name === "shelf" ? null : back}
    toToc={screen.name === "article" || screen.name === "pages" ? goToToc : null}
    original={screen.name === "article" ? showOriginal : null}
  />

  {#if importing}
    <div class="notice" role="status">{importText(importing)}</div>
  {/if}
  {#if messages.length}
    <div class="notice" role="alert">
      <div>
        {#each messages as m, i (i)}<div>{m}</div>{/each}
      </div>
      <button onclick={() => (messages = [])}>关闭</button>
    </div>
  {/if}

  <div class="content">
    {#if screen.name === "shelf"}
      <Shelf
        {issues}
        {resume}
        memory={shelfMemory}
        openIssue={openToc}
        {openArticle}
        importFiles={importFromDialog}
        busy={importing !== null}
      />
    {:else if screen.name === "toc"}
      {#key screen.toc}
        <TocList
          view={screen.toc}
          {resume}
          memory={tocMemory(screen.toc.toc.issue.id)}
          {openArticle}
          {openPages}
        />
      {/key}
    {:else if screen.name === "article"}
      {#key screen.article}
        <ArticleViewer
          view={screen.article}
          next={nextArticle(screen.toc.toc.sections, screen.article.record.id)}
          marker={settings.lastReadMarker}
          openNext={(a) => void openArticle(a.issue_id, a.id)}
          openPages={(label) => openPages(label, false)}
        />
      {/key}
    {:else}
      <PageViewer view={screen.toc} label={screen.label} showAds={screen.showAds} />
    {/if}
  </div>
</main>

<style>
  main {
    height: 100%;
    display: flex;
    flex-direction: column;
  }
  .content {
    flex: 1;
    min-height: 0;
  }
  .notice {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 12px;
    padding: 8px 12px;
    background: var(--panel);
    border-bottom: 1px solid var(--line);
    max-height: 30vh;
    overflow: auto;
    overflow-wrap: anywhere;
  }
</style>
