<script lang="ts">
  import Icon from "../icons/Icon.svelte";
  import { onMount } from "svelte";
  import SettingsPanel from "./SettingsPanel.svelte";
  import { FONT, isDark, toggleNight, type Settings, type Theme } from "./settings.ts";

  let {
    settings,
    theme,
    motion,
    change,
    back,
    backLabel,
    toToc,
    original,
    issueOnly,
    setIssueOnly,
    focus,
    help,
    sidebar,
    notes,
    idle,
  }: {
    settings: Settings;
    theme: Theme;
    motion: boolean;
    change: (next: Settings) => void;
    back: (() => void) | null;
    backLabel: string;
    toToc: (() => void) | null;
    original: (() => void) | null;
    issueOnly: boolean | null;
    setIssueOnly: (on: boolean) => void;
    focus: (() => void) | null;
    help: () => void;
    /** 文章页左侧的本期目录 */
    sidebar: { open: boolean; toggle: () => void } | null;
    /** 文章页右侧的标注列表 */
    notes: { open: boolean; live: number; stale: number; toggle: () => void } | null;
    /** 可以淡出了 */
    idle: boolean;
  } = $props();

  let panel = $state(false);

  const fontBy = (d: number) => change({ ...settings, fontSize: settings.fontSize + d });

  onMount(() => {
    const escape = (e: KeyboardEvent) => e.key === "Escape" && (panel = false);
    window.addEventListener("keydown", escape);
    return () => window.removeEventListener("keydown", escape);
  });
</script>

<header class:faded={idle && !panel}>
  {#if back}<button onclick={back}><Icon name="back" /> {backLabel}</button>{/if}
  {#if toToc}<button onclick={toToc}>目录</button>{/if}
  {#if sidebar}
    <button aria-pressed={sidebar.open} title="Ctrl+B" onclick={sidebar.toggle}>
      {sidebar.open ? "收起侧栏" : "展开侧栏"}
    </button>
  {/if}
  {#if original}<button onclick={original}>原版</button>{/if}
  {#if notes}
    <button aria-pressed={notes.open} onclick={notes.toggle}>
      标注（{notes.live}{notes.stale ? `，失效 ${notes.stale}` : ""}）
    </button>
  {/if}
  <span class="space"></span>
  <button onclick={() => fontBy(-FONT.step)} disabled={settings.fontSize <= FONT.min}>字号 A−</button>
  <button onclick={() => fontBy(FONT.step)} disabled={settings.fontSize >= FONT.max}>字号 A+</button>
  <button onclick={() => change(toggleNight(settings, theme))}>
    {isDark(theme) ? "日间模式" : "夜间模式"}
  </button>
  <button aria-expanded={panel} onclick={() => (panel = !panel)}>设置</button>
</header>

{#if panel}
  <SettingsPanel
    {settings}
    {theme}
    {motion}
    {change}
    {issueOnly}
    {setIssueOnly}
    focus={focus &&
      (() => {
        panel = false;
        focus();
      })}
    {help}
    close={() => (panel = false)}
  />
{/if}

<style>
  header {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 10px;
    padding: 8px 12px;
    border-bottom: 1px solid var(--line);
    background: var(--bg);
    transition: opacity 0.4s;
  }
  header :global(button) {
    background: none;
  }
  header :global(button:hover:not(:disabled)) {
    background: var(--panel);
  }
  /* 只变透明、不挪版面；键盘焦点在顶栏上时保持可见 */
  header.faded:not(:focus-within) {
    opacity: 0;
  }
  .space {
    flex: 1;
  }
</style>
