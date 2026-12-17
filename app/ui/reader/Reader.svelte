<!-- M4 阅读器：书架、本期目录、文章、原版页面之间切换。 -->
<script lang="ts">
  import { onMount } from "svelte";
  import { SvelteSet } from "svelte/reactivity";
  import Overview from "../annotate/Overview.svelte";
  import { newOverviewMemory } from "../annotate/overview.ts";
  import { panel } from "../annotate/panel.svelte.ts";
  import type { AnnotationRow } from "../annotate/types.ts";
  import * as api from "./api.ts";
  import { afterNote, type RemoveMode } from "./deleteIssue.ts";
  import ArticleViewer from "./ArticleView.svelte";
  import Bookmarks from "./Bookmarks.svelte";
  import VocabPage from "../learn/VocabPage.svelte";
  import type { VocabContext } from "../learn/types.ts";
  import Help from "./Help.svelte";
  import IssueHome from "./IssueHome.svelte";
  import IssueToc from "./IssueToc.svelte";
  import { locate, type Target } from "./original.ts";
  import OriginalView from "./OriginalView.svelte";
  import { nextArticle, type Place } from "./progress.ts";
  import {
    clampFont,
    clampGap,
    clampLine,
    clampZoom,
    DEFAULTS,
    FONT,
    FONTS,
    fromStored,
    ISSUE_FIELDS,
    issueOverride,
    KEYS,
    MARGINS,
    shownTheme,
    ZOOM,
    type Settings,
  } from "./settings.ts";
  import AboutPage from "../about/AboutPage.svelte";
  import Shelf from "./Shelf.svelte";
  import SidePage from "./SidePage.svelte";
  import { SIDEBAR_WIDTH, sidebarShown, SPLIT_MIN, splitTight } from "./sidebar.ts";
  import TopBar from "./TopBar.svelte";
  import type {
    DeleteResult,
    ArticleRegions,
    ArticleView,
    BookmarkView,
    Figure,
    ImportProgress,
    IssueView,
    LastRead,
    SourceRegion,
    TocView,
  } from "./types.ts";
  import { newMemory, type ListMemory } from "./VirtualList.svelte";
  import "./theme.css";

  /** 从书签或标注汇总打开的文章，返回时回到那里 */
  type Origin = "bookmarks" | "marks" | "vocab";

  type Screen =
    | { name: "shelf" }
    | { name: "bookmarks" }
    | { name: "marks" }
    | { name: "vocab" }
    | { name: "about" }
    | { name: "toc"; toc: TocView }
    | { name: "article"; toc: TocView; article: ArticleView; at?: Place; origin?: Origin }
    | {
        name: "original";
        toc: TocView;
        index: ArticleRegions[];
        label: string | null;
        showAds: boolean;
        highlight: SourceRegion[];
        from: Screen;
        /** 从文章切过来时记下的位置 */
        place?: Place;
      };

  let settings = $state.raw<Settings>(DEFAULTS);
  let screen = $state.raw<Screen>({ name: "shelf" });
  let issues = $state.raw<IssueView[]>([]);
  let resume = $state.raw<LastRead | null>(null);
  let importing = $state<ImportProgress | { file: string } | null>(null);
  let messages = $state<string[]>([]);

  let bookmarks = $state.raw<BookmarkView[]>([]);
  /** 正在起名的新书签 */
  let naming = $state<{ articleId: number; pid: string; name: string } | null>(null);
  /** 刚删掉、还能撤销的书签 */
  let deleted = $state<number | null>(null);
  const bookmarkMemory = newMemory();

  const bookmarked = $derived.by(() => {
    if (screen.name !== "article") return new Set<string>();
    const id = screen.article.record.id;
    return new Set(bookmarks.filter((b) => b.article_id === id).map((b) => b.pid));
  });

  async function refreshBookmarks() {
    bookmarks = (await guard(api.listBookmarks())) ?? bookmarks;
  }

  async function removeBookmark(id: number) {
    await guard(api.deleteBookmark(id));
    deleted = id;
    await refreshBookmarks();
  }

  async function undoDelete() {
    if (deleted === null) return;
    const id = deleted;
    deleted = null;
    await guard(api.restoreBookmark(id));
    await refreshBookmarks();
  }

  function addBookmark(pid: string | null) {
    if (screen.name !== "article" || !pid || bookmarked.has(pid)) return;
    naming = { articleId: screen.article.record.id, pid, name: "" };
  }

  function toggleBookmark(pid: string) {
    if (screen.name !== "article") return;
    const id = screen.article.record.id;
    const existing = bookmarks.find((b) => b.article_id === id && b.pid === pid);
    if (existing) void removeBookmark(existing.id);
    else addBookmark(pid);
  }

  async function saveBookmark(e: SubmitEvent) {
    e.preventDefault();
    if (!naming) return;
    const { articleId, pid, name } = naming;
    naming = null;
    await guard(api.addBookmark(articleId, pid, name));
    await refreshBookmarks();
  }

  // autofocus 属性抢不走文章区已有的焦点
  const focus = (node: HTMLElement) => node.focus();

  async function openBookmarks() {
    const mine = ++request;
    await refreshBookmarks();
    if (mine === request) screen = { name: "bookmarks" };
  }

  function openBookmark(b: BookmarkView) {
    if (b.article_id === null || b.issue_id === null) return;
    void openArticle(b.issue_id, b.article_id, { pid: b.pid, offset: 16 }, "bookmarks");
  }

  function openVocab() {
    ++request;
    screen = { name: "vocab" };
  }
  function openAbout() {
    ++request;
    screen = { name: "about" };
  }
  function openWord(c: VocabContext) {
    if (c.issue_id === null || c.article_id === null) return;
    void openArticle(c.issue_id, c.article_id, c.pid ? { pid: c.pid, offset: 16 } : undefined, "vocab");
  }

  const overviewMemory = newOverviewMemory();
  function openMarks() {
    ++request;
    screen = { name: "marks" };
  }
  function openMark({ annotation: { target }, issue_id, article_id }: AnnotationRow) {
    if (issue_id === null) return;
    if (article_id === null) return void openToc(issue_id);
    // 已失效的划线没有可定位的段落
    const at =
      target.scope === "range" && target.anchored
        ? { pid: target.start.paragraph_id, offset: 16 }
        : undefined;
    void openArticle(issue_id, article_id, at, "marks");
  }

  let articleView = $state<ReturnType<typeof ArticleViewer>>();
  const regionCache = new Map<number, ArticleRegions[]>();
  async function regions(issueId: number): Promise<ArticleRegions[] | undefined> {
    const cached = regionCache.get(issueId);
    if (cached) return cached;
    const loaded = await guard(api.pageRegions(issueId));
    if (loaded) regionCache.set(issueId, loaded);
    return loaded;
  }

  const shelfMemory = newMemory();
  const tocMemories = new Map<number, ListMemory>();
  function tocMemory(issueId: number): ListMemory {
    let memory = tocMemories.get(issueId);
    if (!memory) tocMemories.set(issueId, (memory = newMemory()));
    return memory;
  }

  /** 当前期自己的排版设置；空对象 = 用全局的 */
  let override = $state.raw<{ id: number | null; values: Partial<Settings> }>({
    id: null,
    values: {},
  });
  const issueId = $derived("toc" in screen ? screen.toc.toc.issue.id : null);
  const issueValues = $derived(override.id === issueId ? override.values : {});
  const issueOnly = $derived(Object.keys(issueValues).length > 0);
  const effective = $derived<Settings>({ ...settings, ...issueValues });

  let hourNow = $state(new Date().getHours());
  let systemDark = $state(false);
  const theme = $derived(shownTheme(settings, hourNow, systemDark));
  // deviceMemory 只给 2、4、8 这样的档位
  const lowMemory = ((navigator as { deviceMemory?: number }).deviceMemory ?? 8) < 6;
  const motion = $derived(settings.animations ?? !lowMemory);

  $effect(() => {
    const root = document.documentElement;
    const font = FONTS.find((f) => f.id === effective.font)!;
    const margin = MARGINS.find((m) => m.id === effective.margin)!;
    root.dataset.theme = theme;
    root.dataset.motion = motion ? "on" : "off";
    const vars = {
      "--reader-font-size": `${Math.round(effective.fontSize * font.scale)}px`,
      "--reader-font": font.css,
      "--reader-line-height": `${effective.lineHeight}`,
      "--reader-para-gap": `${effective.paraGap}em`,
      "--reader-column": `${margin.column}em`,
      "--reader-gutter": `${margin.gutter}px`,
    };
    for (const [name, value] of Object.entries(vars)) root.style.setProperty(name, value);
  });

  async function loadOverride(id: number) {
    if (override.id === id) return;
    const stored = await guard(api.getIssueSettings(id));
    if (stored) override = { id, values: issueOverride(stored) };
  }

  /** `next` 基于当前显示的值；排版项在单期模式下只写到这一期。 */
  function change(next: Settings) {
    const s = {
      ...next,
      zoom: clampZoom(next.zoom),
      fontSize: clampFont(next.fontSize),
      lineHeight: clampLine(next.lineHeight),
      paraGap: clampGap(next.paraGap),
    };
    const old = effective;
    const global = { ...settings };
    const values = { ...issueValues };
    const id = issueId;
    for (const name of Object.keys(KEYS) as (keyof Settings)[]) {
      if (s[name] === old[name]) continue;
      if (issueOnly && id !== null && (ISSUE_FIELDS as readonly string[]).includes(name)) {
        Object.assign(values, { [name]: s[name] });
        void guard(api.setIssueSetting(id, KEYS[name], s[name]));
      } else {
        Object.assign(global, { [name]: s[name] });
        void guard(api.setSetting(KEYS[name], s[name]));
      }
    }
    if (s.zoom !== old.zoom) void guard(api.setZoom(s.zoom));
    settings = global;
    if (id !== null) override = { id, values };
  }

  function setIssueOnly(on: boolean) {
    const id = issueId;
    if (id === null) return;
    const values: Partial<Settings> = {};
    for (const name of ISSUE_FIELDS) {
      if (on) Object.assign(values, { [name]: effective[name] });
      void guard(api.setIssueSetting(id, KEYS[name], on ? effective[name] : null));
    }
    override = { id, values };
  }

  /** 分屏：当前段落、本期各版区域、内容区宽度 */
  let sidePid = $state<string | null>(null);
  let sideIndex = $state.raw<{ id: number; index: ArticleRegions[] } | null>(null);
  let contentWidth = $state(0);

  $effect(() => {
    const id = issueId;
    if (!splitOn || id === null) return;
    void regions(id).then((index) => index && (sideIndex = { id, index }));
  });

  const side = $derived.by(() => {
    if (!splitOn || screen.name !== "article" || sideIndex?.id !== issueId) return null;
    const { record, issue_dir } = screen.article;
    const found = locate(sideIndex!.index, record.id, sidePid);
    const label = found.label ?? record.article.page_label;
    const page = screen.toc.toc.pages.find((p) => p.label === label);
    return page ? { page, marks: found.regions, issueDir: issue_dir } : null;
  });

  let focusMode = $state(false);
  let help = $state(false);
  /** 3 秒没动静 */
  let idle = $state(false);
  let idleTimer: ReturnType<typeof setTimeout> | undefined;
  function active() {
    idle = false;
    clearTimeout(idleTimer);
    idleTimer = setTimeout(() => (idle = true), 3000);
  }
  const reading = $derived(screen.name === "article");
  const focused = $derived(focusMode && reading);
  $effect(() => {
    if (!reading) focusMode = false;
  });

  /** 分屏放不下时临时打开目录，不记住 */
  let peek = $state(false);
  const sidebarOn: boolean = $derived(
    screen.name === "article" &&
      !focused &&
      sidebarShown(settings.tocOpen, contentWidth, effective.split, peek),
  );
  const splitOn = $derived(
    screen.name === "article" &&
      effective.split &&
      contentWidth - (sidebarOn ? SIDEBAR_WIDTH : 0) >= SPLIT_MIN,
  );

  function toggleSidebar() {
    if (screen.name !== "article" || focused) return;
    if (splitTight(effective.split, contentWidth)) peek = !peek;
    else change({ ...effective, tocOpen: !sidebarOn });
  }
  const sidebarMemories = new Map<number, ListMemory>();
  function sidebarMemory(issueId: number): ListMemory {
    let memory = sidebarMemories.get(issueId);
    if (!memory) sidebarMemories.set(issueId, (memory = newMemory()));
    return memory;
  }
  /** 收起的栏目；目录页和侧栏共用，只在本次打开应用期间记住 */
  const closedSections = new Map<number, SvelteSet<string>>();
  function closedOf(issueId: number): SvelteSet<string> {
    let closed = closedSections.get(issueId);
    if (!closed) closedSections.set(issueId, (closed = new SvelteSet()));
    return closed;
  }
  /** 缓存的目录数据里还没标上的已读文章 */
  let finishedNow = $state.raw(new Set<number>());
  function markFinished(id: number) {
    if (!finishedNow.has(id)) finishedNow = new Set(finishedNow).add(id);
  }

  // 捕获阶段：这时弹出的窗口还在，Esc 先留给它们
  function onkeydowncapture(e: KeyboardEvent) {
    if (e.key === "F1") {
      e.preventDefault();
      help = !help;
    } else if (e.key === "Escape") {
      if (help) help = false;
      else if (!document.querySelector('[role="dialog"]')) {
        focusMode = false;
        if (screen.name === "toc" && !e.repeat) void openShelf();
      }
    }
  }

  async function guard<T>(work: Promise<T>): Promise<T | undefined> {
    try {
      return await work;
    } catch (e) {
      messages = [`操作失败：${e}`];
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

  /** 书架上删完一期：刷新书架；没删干净时说一声 */
  async function afterDelete(result: DeleteResult, mode: RemoveMode) {
    await openShelf();
    const note = afterNote(result, mode);
    if (note) messages = [note];
  }

  async function openToc(issueId: number) {
    const mine = ++request;
    const loaded = await guard(Promise.all([api.getToc(issueId), api.lastRead(issueId)]));
    await loadOverride(issueId);
    if (!loaded || mine !== request) return;
    resume = loaded[1];
    screen = { name: "toc", toc: loaded[0] };
  }

  async function openArticle(
    issueId: number,
    articleId: number,
    at?: Place,
    origin?: Origin,
  ) {
    const mine = ++request;
    const known = "toc" in screen && screen.toc.toc.issue.id === issueId ? screen.toc : null;
    const loaded = await guard(
      Promise.all([
        known ?? api.getToc(issueId),
        api.getArticle(articleId),
      ]),
    );
    await loadOverride(issueId);
    if (!loaded || mine !== request) return;
    screen = { name: "article", toc: loaded[0], article: loaded[1], at, origin };
  }

  /** 从目录或侧栏进原版：不带高亮。 */
  async function openPages(label: string | null, showAds: boolean) {
    if (screen.name !== "toc" && screen.name !== "article") return;
    const from = screen;
    const place = from.name === "article" ? articleView?.position().place : undefined;
    const mine = ++request;
    const index = await regions(from.toc.toc.issue.id);
    if (!index || mine !== request) return;
    screen = { name: "original", toc: from.toc, index, label, showAds, highlight: [], from, place };
  }

  /** 从文章进原版：翻到当前段落（或指定插图）所在的版并高亮。 */
  async function showOriginal(figure?: Figure) {
    if (screen.name !== "article" || !articleView) return;
    const from = screen;
    const { place, pid } = articleView.position();
    const mine = ++request;
    const index = await regions(from.toc.toc.issue.id);
    if (!index || mine !== request) return;
    const found = figure
      ? { label: figure.source.page_label, regions: [figure.source] }
      : locate(index, from.article.record.id, pid);
    screen = {
      name: "original",
      toc: from.toc,
      index,
      label: found.label ?? from.article.record.article.page_label,
      showAds: false,
      highlight: found.regions,
      from,
      place,
    };
  }

  /** 原版上点了某篇文章。 */
  function openTarget(target: Target) {
    if (screen.name !== "original") return;
    const at = target.pid ? { pid: target.pid, offset: 16 } : null;
    void openArticle(screen.toc.toc.issue.id, target.articleId, at);
  }

  function back() {
    if (screen.name === "original") {
      const { from, place } = screen;
      if (from.name === "article") {
        const { issue_id, id } = from.article.record;
        void openArticle(issue_id, id, place, from.origin);
      } else screen = from;
    } else if (screen.name === "article") {
      if (screen.origin === "bookmarks") void openBookmarks();
      else if (screen.origin === "marks") openMarks();
      else if (screen.origin === "vocab") openVocab();
      else void openToc(screen.toc.toc.issue.id);
    } else void openShelf();
  }

  function goToToc() {
    if ("toc" in screen) void openToc(screen.toc.toc.issue.id);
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

  /** Tab 在文章和原版之间切换；设置面板打开时保留原本的焦点移动。 */
  function toggleOriginal(e: KeyboardEvent) {
    if (document.querySelector('[role="dialog"]')) return;
    const fromArticle = screen.name === "original" && screen.from.name === "article";
    if (screen.name !== "article" && !fromArticle) return;
    e.preventDefault();
    if (e.repeat) return;
    if (fromArticle) back();
    else void showOriginal();
  }

  function onkeydown(e: KeyboardEvent) {
    if (e.key === "Tab" && !e.ctrlKey && !e.altKey && !e.shiftKey) toggleOriginal(e);
    if (e.key === "Escape") naming = null;
    if (!e.ctrlKey || e.altKey) return;
    if (e.key.toLowerCase() === "b") {
      e.preventDefault();
      if (!e.repeat && !document.querySelector('[role="dialog"]')) toggleSidebar();
      return;
    }
    if (e.key.toLowerCase() === "d") {
      e.preventDefault();
      if (!document.querySelector('[role="dialog"]')) {
        addBookmark(articleView?.bookmarkTarget() ?? null);
      }
      return;
    }
    let zoom: number;
    if (e.key === "=" || e.key === "+") zoom = settings.zoom + ZOOM.step;
    else if (e.key === "-") zoom = settings.zoom - ZOOM.step;
    else if (e.key === "0") zoom = ZOOM.default;
    else return;
    e.preventDefault();
    change({ ...effective, zoom });
  }

  onMount(() => {
    const wheel = (e: WheelEvent) => {
      if (!e.ctrlKey || !e.deltaY) return;
      e.preventDefault();
      change({ ...effective, fontSize: effective.fontSize - Math.sign(e.deltaY) * FONT.step });
    };
    const events = ["pointermove", "pointerdown", "keydown", "wheel", "scroll"];
    for (const name of events) window.addEventListener(name, active, { capture: true, passive: true });
    active();
    const clock = setInterval(() => (hourNow = new Date().getHours()), 30_000);
    const scheme = matchMedia("(prefers-color-scheme: dark)");
    const follow = () => (systemDark = scheme.matches);
    follow();
    scheme.addEventListener("change", follow);
    window.addEventListener("wheel", wheel, { passive: false });
    const listeners = [
      api.onImportProgress((p) => {
        if (importing) importing = p;
      }),
      api.onPdfDrop((paths) => void importPaths(paths)),
    ];
    void (async () => {
      settings = fromStored((await guard(api.getSettings())) ?? {});
      await guard(api.setZoom(settings.zoom));
      await openShelf();
      await refreshBookmarks();
    })();
    return () => {
      window.removeEventListener("wheel", wheel);
      for (const name of events) window.removeEventListener(name, active, { capture: true });
      scheme.removeEventListener("change", follow);
      clearInterval(clock);
      clearTimeout(idleTimer);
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

<svelte:window {onkeydown} {onkeydowncapture} />

<main>
  {#if !focused}
    <TopBar
      settings={effective}
      {theme}
      {motion}
      {change}
      back={screen.name === "shelf" ? null : back}
      backLabel={screen.name === "toc" ? "返回书架" : "返回"}
      toToc={screen.name === "article" || screen.name === "original" ? goToToc : null}
      original={screen.name === "article" ? () => void showOriginal() : null}
      issueOnly={issueId === null ? null : issueOnly}
      {setIssueOnly}
      focus={reading ? () => ((focusMode = true), (panel.open = false)) : null}
      notes={reading
        ? {
            open: panel.open,
            live: panel.live,
            stale: panel.stale,
            toggle: () => (panel.open = !panel.open),
          }
        : null}
      sidebar={reading ? { open: sidebarOn, toggle: toggleSidebar } : null}
      help={() => (help = true)}
      idle={reading && effective.autoHideBar && idle}
    />
  {:else if !idle}
    <button class="leave" onclick={() => (focusMode = false)}>退出专注（Esc）</button>
  {/if}
  {#if help}<Help close={() => (help = false)} />{/if}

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

  {#if deleted !== null}
    <div class="notice" role="status">
      <span>已删除书签</span>
      <span>
        <button class="primary" onclick={undoDelete}>撤销</button>
        <button onclick={() => (deleted = null)}>关闭</button>
      </span>
    </div>
  {/if}
  {#if naming}
    <div role="dialog" aria-label="加书签">
      <form class="notice" onsubmit={saveBookmark}>
        <input bind:value={naming.name} placeholder="书签名字（可以不填）" use:focus />
        <span>
          <button class="primary" type="submit">保存书签</button>
          <button type="button" onclick={() => (naming = null)}>取消</button>
        </span>
      </form>
    </div>
  {/if}

  <div class="content" bind:clientWidth={contentWidth}>
    {#if screen.name === "shelf"}
      <Shelf
        {issues}
        {resume}
        memory={shelfMemory}
        open={settings.shelfOpen}
        setOpen={(shelfOpen) => change({ ...effective, shelfOpen })}
        lastRead={api.lastRead}
        openIssue={openToc}
        {openArticle}
        importFiles={importFromDialog}
        {openBookmarks}
        {openMarks}
        {openVocab}
        {openAbout}
        removed={afterDelete}
        busy={importing !== null}
      />
    {:else if screen.name === "about"}
      <AboutPage />
    {:else if screen.name === "vocab"}
      <VocabPage open={openWord} />
    {:else if screen.name === "marks"}
      <Overview memory={overviewMemory} open={openMark} />
    {:else if screen.name === "bookmarks"}
      <Bookmarks
        {bookmarks}
        memory={bookmarkMemory}
        open={openBookmark}
        remove={(id) => void removeBookmark(id)}
      />
    {:else if screen.name === "toc"}
      {#key screen.toc}
        <IssueHome
          view={screen.toc}
          {resume}
          finished={finishedNow}
          closed={closedOf(screen.toc.toc.issue.id)}
          memory={tocMemory(screen.toc.toc.issue.id)}
          {openArticle}
          {openPages}
        />
      {/key}
    {:else if screen.name === "article"}
      <div class="reading">
      {#if sidebarOn}
        {@const at = screen}
        {#key at.toc.toc.issue.id}
          <div class="side" style:width="{SIDEBAR_WIDTH}px">
            <IssueToc
              view={at.toc}
              current={at.article.record.id}
              finished={finishedNow}
              closed={closedOf(at.toc.toc.issue.id)}
              memory={sidebarMemory(at.toc.toc.issue.id)}
              openArticle={(a) => void openArticle(a.issue_id, a.id, undefined, at.origin)}
              openAds={(label) => void openPages(label, true)}
            />
          </div>
        {/key}
      {/if}
      <div class="main">
      {#key screen.article}
        <ArticleViewer
          bind:this={articleView}
          at={screen.at}
          view={screen.article}
          next={nextArticle(screen.toc.toc.sections, screen.article.record.id)}
          marker={settings.lastReadMarker}
          images={effective.images}
          openNext={(a) => void openArticle(a.issue_id, a.id)}
          openOriginal={(figure) => void showOriginal(figure)}
          issue={screen.toc.toc.issue}
          copySource={settings.copySource}
          alwaysTools={settings.copyAlways}
          {bookmarked}
          {toggleBookmark}
          paged={effective.paged}
          onPlace={(pid) => (sidePid = pid)}
          onFinished={markFinished}
        />
      {/key}
      </div>
      {#if side}
        <SidePage
          issueDir={side.issueDir}
          page={side.page}
          marks={side.marks}
          open={() => void showOriginal()}
        />
      {/if}
      </div>
    {:else}
      {#key screen}
        <OriginalView
          view={screen.toc}
          index={screen.index}
          label={screen.label}
          showAds={screen.showAds}
          highlight={screen.highlight}
          open={openTarget}
        />
      {/key}
    {/if}
  </div>
</main>

<style>
  main {
    height: 100%;
    display: flex;
    flex-direction: column;
  }
  form input {
    flex: 1;
    min-width: 0;
    min-height: 44px;
    font: inherit;
  }
  .leave {
    position: fixed;
    top: 8px;
    right: 24px;
    z-index: 5;
  }
  .reading {
    display: flex;
    height: 100%;
  }
  .side {
    flex: none;
    min-height: 0;
    border-right: 1px solid var(--line);
  }
  .main {
    flex: 1;
    min-width: 0;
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
