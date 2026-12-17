<!-- 笔记框：同一处切换编辑和预览。停顿 3 秒自动保存，关闭、换文章、关窗口时也保存。 -->
<script lang="ts">
  import Icon from "../icons/Icon.svelte";
  import { onMount } from "svelte";
  import * as api from "./api.ts";
  import { autosaver, type SaveState } from "./autosave.ts";
  import { isWebLink, renderNote } from "./markdown.ts";
  import { cleanTags, type NoteSession } from "./notes.ts";

  let {
    title,
    quote,
    session,
    close,
  }: {
    title: string;
    /** 划线笔记显示原文 */
    quote?: string;
    session: NoteSession;
    close: () => void;
  } = $props();

  // 组件按编辑对象重建，这里只取初值
  // svelte-ignore state_referenced_locally
  const start = session.current;

  let text = $state(start.note_markdown ?? "");
  let tags = $state.raw<string[]>(start.tags);
  let typing = $state("");
  let preview = $state(false);
  let status = $state<SaveState | "">("");
  let error = $state("");
  let known = $state.raw<string[]>([]);
  let dialog: HTMLDialogElement;

  const html = $derived(preview ? renderNote(text) : "");

  // svelte-ignore state_referenced_locally
  const current = session;
  const saver = autosaver(current.save, (state, e) => {
    status = state;
    error = state === "error" ? `${e}` : "";
  });
  // 没按回车的半个标签不自动保存，不然会留下半截的标签名
  const changed = () => saver.change({ text, tags });
  let discarded = false;
  function discard() {
    discarded = true;
    close();
  }

  function addTag() {
    if (!typing.trim()) return;
    tags = cleanTags([...tags, ...typing.split(/[,，]/)]);
    typing = "";
    changed();
  }

  function removeTag(tag: string) {
    tags = tags.filter((t) => t !== tag);
    changed();
  }

  async function done() {
    addTag();
    if (!(await saver.flush())) return;
    try {
      await current.finish();
    } catch (e) {
      status = "error";
      error = `${e}`;
      return;
    }
    close();
  }

  function onkeydown(e: KeyboardEvent) {
    if (e.key !== "Escape") return;
    e.preventDefault();
    e.stopPropagation();
    // 输入法正在选字时的 Esc 留给输入法
    if (!e.isComposing) void done();
  }

  /** 链接一律不在应用窗口里打开。 */
  function onlink(e: MouseEvent) {
    const link = (e.target as Element).closest("a");
    if (!link) return;
    e.preventDefault();
    const url = link.getAttribute("href") ?? "";
    if (e.type === "click" && isWebLink(url)) {
      api.openLink(url).catch((reason) => (error = `${reason}`));
    }
  }

  onMount(() => {
    dialog.showModal();
    void api.listTags().then((list) => (known = list));
    return () => {
      if (discarded) return;
      addTag();
      void saver.flush().then(async (ok) => {
        if (ok) await current.finish();
      });
    };
  });
</script>

<svelte:window onpagehide={() => void saver.flush()} />

<!-- svelte-ignore a11y_no_redundant_roles -->
<dialog
  bind:this={dialog}
  role="dialog"
  aria-label={title}
  data-annotate-popup
  {onkeydown}
  oncancel={(e) => {
    e.preventDefault();
    void done();
  }}
  onwheel={(e) => e.stopPropagation()}
>
  <header>
    <h2>{title}</h2>
    <div class="row">
      <button aria-pressed={!preview} onclick={() => (preview = false)}>编辑</button>
      <button aria-pressed={preview} onclick={() => (preview = true)}>预览</button>
    </div>
  </header>

  {#if quote}<blockquote lang="en">{quote}</blockquote>{/if}

  {#if preview}
    <!-- 原始 HTML 已在 markdown.ts 里关掉 -->
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <div
      class="body preview"
      onclick={onlink}
      onauxclick={onlink}
      oncontextmenu={onlink}
      ondragstart={(e) => e.preventDefault()}
    >
      {#if text.trim()}{@html html}{:else}<p class="muted">还没有内容。</p>{/if}
    </div>
  {:else}
    <!-- svelte-ignore a11y_autofocus -->
    <textarea
      class="body"
      aria-label="笔记内容"
      placeholder="支持 Markdown：**粗体**、- 列表、> 引用、[链接](https://…)"
      bind:value={text}
      oninput={changed}
      autofocus
    ></textarea>
  {/if}

  <div class="row tags">
    {#each tags as tag (tag)}
      <button title="去掉这个标签" onclick={() => removeTag(tag)}>#{tag} <Icon name="close" size="0.9em" /></button>
    {/each}
    <input
      aria-label="添加标签"
      placeholder="+ 标签，回车确认"
      list="annotate-tags"
      bind:value={typing}
      onchange={addTag}
      onkeydown={(e) => {
        if (e.key === "Enter" && !e.isComposing) addTag();
      }}
    />
    <datalist id="annotate-tags">
      {#each known.filter((t) => !tags.includes(t)) as tag (tag)}<option value={tag}></option>{/each}
    </datalist>
  </div>

  <footer>
    <span class="muted" role="status">
      {#if error}<strong>没存上：{error}</strong>
      {:else if status === "dirty"}还没保存
      {:else if status === "saving"}正在保存…
      {:else if status === "saved"}已保存
      {/if}
    </span>
    <div class="row">
      {#if error}<button onclick={discard}>不保存，关闭</button>{/if}
      <button class="primary" onclick={() => void done()}>完成</button>
    </div>
  </footer>
</dialog>

<style>
  dialog {
    box-sizing: border-box;
    width: min(680px, calc(100vw - 32px));
    height: min(560px, calc(100vh - 32px));
    padding: 12px;
    color: var(--fg);
    background: var(--bg);
    border: 1px solid var(--line);
    border-radius: var(--radius-lg);
  }
  dialog[open] {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  dialog::backdrop {
    background: var(--scrim);
  }
  header,
  footer {
    display: flex;
    flex-wrap: wrap;
    justify-content: space-between;
    align-items: center;
    gap: 8px;
  }
  h2 {
    font-size: 1em;
    margin: 0;
  }
  blockquote {
    margin: 0;
    max-height: 4.5em;
    overflow: auto;
    color: var(--muted);
    white-space: pre-line;
  }
  .body {
    flex: 1;
    min-height: 80px;
    box-sizing: border-box;
    padding: 8px 10px;
    font: inherit;
    color: var(--fg);
    background: var(--panel);
    border: 1px solid var(--line);
    border-radius: var(--radius);
    overflow: auto;
    overflow-wrap: anywhere;
    resize: none;
  }
  .preview {
    user-select: text;
  }
  .preview :global(a) {
    color: var(--accent);
  }
  .preview :global(> :first-child) {
    margin-top: 0;
  }
  .row {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  input {
    flex: 1;
    min-width: 140px;
    min-height: 44px;
    padding: 0 10px;
    font: inherit;
    color: var(--fg);
    background: var(--panel);
    border: 1px solid var(--line);
    border-radius: var(--radius);
  }
  button[aria-pressed="true"] {
    border: 2px solid var(--accent);
  }
  .muted {
    color: var(--muted);
  }
  strong {
    color: var(--warn);
  }
</style>
