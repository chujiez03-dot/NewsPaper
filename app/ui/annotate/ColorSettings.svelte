<!-- 颜色的名称、色值、快捷键和样式。改了立即保存。 -->
<script lang="ts">
  import { onMount } from "svelte";
  import { markCss } from "./paint.ts";
  import type { Color } from "./types.ts";

  let {
    colors,
    save,
    remove,
    close,
  }: {
    colors: Color[];
    /** 返回出错原因，成功返回空串 */
    save: (color: Color) => Promise<string>;
    remove: (id: number) => Promise<string>;
    close: () => void;
  } = $props();

  let error = $state("");
  /** 点过一次删除的颜色 */
  let armed = $state<number | null>(null);
  let dialog: HTMLDialogElement;

  async function change(color: Color, patch: Partial<Color>, input?: HTMLInputElement) {
    armed = null;
    error = await save({ ...color, ...patch });
    // 没存上就把输入框改回原值
    if (error && input) input.value = String(color[input.name as "name" | "hex"]);
  }

  async function drop(id: number) {
    if (armed !== id) {
      armed = id;
      return;
    }
    armed = null;
    error = await remove(id);
  }

  async function add() {
    const used = new Set(colors.map((c) => c.hotkey));
    const hotkey = [1, 2, 3, 4, 5, 6, 7, 8, 9].find((k) => !used.has(k)) ?? null;
    error = await save({ id: 0, name: "新颜色", hex: "#f0a860", style: "highlight", hotkey });
  }

  onMount(() => dialog.showModal());
</script>

<!-- svelte-ignore a11y_no_redundant_roles -->
<dialog
  bind:this={dialog}
  role="dialog"
  aria-label="颜色设置"
  data-annotate-popup
  onkeydown={(e) => {
    if (e.key !== "Escape") return;
    e.preventDefault();
    e.stopPropagation();
    close();
  }}
  oncancel={(e) => {
    e.preventDefault();
    close();
  }}
  onwheel={(e) => e.stopPropagation()}
>
  <header>
    <h2>颜色设置</h2>
    <button onclick={close}>完成</button>
  </header>
  {#if error}<p role="alert">{error}</p>{/if}
  <ul>
    {#each colors as color (color.id)}
      <li>
        <span class="sample" style={markCss(color, 55)}>示例 Aa</span>
        <input
          name="name"
          aria-label="名称"
          maxlength="12"
          value={color.name}
          onchange={(e) => void change(color, { name: e.currentTarget.value }, e.currentTarget)}
        />
        <input
          name="hex"
          type="color"
          aria-label="颜色"
          value={color.hex}
          onchange={(e) => void change(color, { hex: e.currentTarget.value }, e.currentTarget)}
        />
        <select
          aria-label="样式"
          value={color.style}
          onchange={(e) => void change(color, { style: e.currentTarget.value as Color["style"] })}
        >
          <option value="highlight">底色</option>
          <option value="underline">下划线</option>
          <option value="wavy">波浪线</option>
        </select>
        <select
          aria-label="快捷键"
          value={color.hotkey ?? 0}
          onchange={(e) => void change(color, { hotkey: Number(e.currentTarget.value) || null })}
        >
          <option value={0}>无快捷键</option>
          {#each [1, 2, 3, 4, 5, 6, 7, 8, 9] as key (key)}
            <option value={key}>按 {key}</option>
          {/each}
        </select>
        <button disabled={colors.length <= 1} onclick={() => void drop(color.id)}>
          {armed === color.id ? "再点一次删除" : "删除"}
        </button>
      </li>
    {/each}
  </ul>
  <button disabled={colors.length >= 9} onclick={() => void add()}>添加颜色</button>
  <p class="muted">写笔记默认用名叫「笔记」的颜色。最多 9 种。删掉的颜色，已经划过的地方照常显示；删除不能撤销。</p>
</dialog>

<style>
  dialog {
    box-sizing: border-box;
    width: min(760px, calc(100vw - 32px));
    max-height: calc(100vh - 32px);
    padding: 12px;
    overflow: auto;
    color: var(--fg);
    background: var(--bg);
    border: 1px solid var(--line);
    border-radius: var(--radius-lg);
  }
  dialog::backdrop {
    background: var(--scrim);
  }
  header {
    display: flex;
    justify-content: space-between;
    align-items: center;
  }
  h2 {
    font-size: 1em;
    margin: 0;
  }
  ul {
    list-style: none;
    padding: 0;
  }
  li {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
    padding: 6px 0;
    border-bottom: 1px solid var(--line);
  }
  .sample {
    min-width: 4.5em;
  }
  input {
    min-height: 44px;
    font: inherit;
    color: var(--fg);
    background: var(--panel);
    border: 1px solid var(--line);
    border-radius: var(--radius);
  }
  input[name="name"] {
    width: 8em;
    padding: 0 8px;
  }
  input[type="color"] {
    width: 52px;
  }
  [role="alert"] {
    color: var(--warn);
  }
  .muted {
    color: var(--muted);
  }
</style>
