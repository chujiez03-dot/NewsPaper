<script lang="ts">
  import { FONT, THEMES, ZOOM, toggleNight, withTheme, type Settings } from "./settings.ts";

  let {
    settings,
    change,
    back,
    toToc,
    original,
  }: {
    settings: Settings;
    change: (next: Settings) => void;
    back: (() => void) | null;
    toToc: (() => void) | null;
    original: (() => void) | null;
  } = $props();

  let panel = $state(false);
  const night = $derived(settings.theme === "dark" || settings.theme === "black");

  const zoomBy = (d: number) => change({ ...settings, zoom: settings.zoom + d });
  const fontBy = (d: number) => change({ ...settings, fontSize: settings.fontSize + d });
</script>

<svelte:window onkeydown={(e) => e.key === "Escape" && (panel = false)} />

<header>
  {#if back}<button onclick={back}>← 返回</button>{/if}
  {#if toToc}<button onclick={toToc}>目录</button>{/if}
  {#if original}<button onclick={original}>原版</button>{/if}
  <span class="space"></span>
  <button onclick={() => fontBy(-FONT.step)} disabled={settings.fontSize <= FONT.min}>字号 A−</button>
  <button onclick={() => fontBy(FONT.step)} disabled={settings.fontSize >= FONT.max}>字号 A+</button>
  <button onclick={() => change(toggleNight(settings))}>{night ? "日间模式" : "夜间模式"}</button>
  <button aria-expanded={panel} onclick={() => (panel = !panel)}>设置</button>
</header>

{#if panel}
  <div class="panel" role="dialog" aria-label="设置">
    <div class="line">
      <span>界面缩放 {Math.round(settings.zoom * 100)}%</span>
      <button onclick={() => zoomBy(-ZOOM.step)} disabled={settings.zoom <= ZOOM.min}>缩小</button>
      <button onclick={() => zoomBy(ZOOM.step)} disabled={settings.zoom >= ZOOM.max}>放大</button>
      <button onclick={() => change({ ...settings, zoom: ZOOM.default })}>复原</button>
    </div>
    <div class="line">
      <span>正文字号 {settings.fontSize}</span>
      <button onclick={() => change({ ...settings, fontSize: FONT.default })}>复原</button>
    </div>
    <div class="line">
      <span>主题</span>
      {#each THEMES as theme (theme.id)}
        <button
          class:primary={settings.theme === theme.id}
          aria-pressed={settings.theme === theme.id}
          onclick={() => change(withTheme(settings, theme.id))}
        >
          {settings.theme === theme.id ? "✓ " : ""}{theme.name}
        </button>
      {/each}
    </div>
    <label class="line">
      <input
        type="checkbox"
        checked={settings.lastReadMarker}
        onchange={(e) => change({ ...settings, lastReadMarker: e.currentTarget.checked })}
      />
      显示「上次读到这里」
    </label>
    <label class="line">
      <input
        type="checkbox"
        checked={settings.copyAlways}
        onchange={(e) => change({ ...settings, copyAlways: e.currentTarget.checked })}
      />
      段落按钮（复制、书签）一直显示
    </label>
    <label class="line">
      <input
        type="checkbox"
        checked={settings.copySource}
        onchange={(e) => change({ ...settings, copySource: e.currentTarget.checked })}
      />
      复制时附上出处
    </label>
    <div class="line"><button onclick={() => (panel = false)}>关闭</button></div>
  </div>
{/if}

<style>
  header,
  .line {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 10px;
  }
  header {
    padding: 8px 12px;
    border-bottom: 1px solid var(--line);
  }
  .space {
    flex: 1;
  }
  .panel {
    display: flex;
    flex-direction: column;
    gap: 14px;
    padding: 14px 12px;
    background: var(--bg);
    border-bottom: 2px solid var(--line);
    max-height: 60vh;
    overflow-y: auto;
  }
  input {
    width: 26px;
    height: 26px;
  }
  label {
    min-height: 44px;
  }
</style>
