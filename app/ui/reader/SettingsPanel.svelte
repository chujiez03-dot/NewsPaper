<!-- 设置面板。排版项在「只改这一期」打开时写到单期设置里。 -->
<script lang="ts">
  import Icon from "../icons/Icon.svelte";
  import {
    DEFAULTS,
    FONT,
    FONTS,
    GAP,
    IMAGES,
    LINE,
    MARGINS,
    THEME_MODES,
    THEMES,
    withTheme,
    ZOOM,
    type Settings,
    type Theme,
  } from "./settings.ts";

  let {
    settings,
    theme,
    motion,
    change,
    issueOnly,
    setIssueOnly,
    focus,
    help,
    close,
  }: {
    settings: Settings;
    /** 当前实际显示的主题 */
    theme: Theme;
    /** 当前实际是否开动画 */
    motion: boolean;
    change: (next: Settings) => void;
    /** null = 当前不在某一期里 */
    issueOnly: boolean | null;
    setIssueOnly: (on: boolean) => void;
    /** 只有读文章时能进专注模式 */
    focus: (() => void) | null;
    help: () => void;
    close: () => void;
  } = $props();

  const zoomBy = (d: number) => change({ ...settings, zoom: settings.zoom + d });
  const hours = Array.from({ length: 24 }, (_, i) => i);

  const toggles = [
    ["lastReadMarker", "显示「上次读到这里」"],
    ["copyAlways", "段落按钮（复制、书签）一直显示"],
    ["copySource", "复制时附上出处"],
    ["autoHideBar", "读文章时顶栏自动淡出"],
    ["paged", "分页阅读（不勾选是上下滚动）"],
    ["split", "左右分屏：右边显示原版（窗口够宽时）"],
  ] as const;
</script>

{#snippet choices(label: string, list: readonly { id: string; name: string }[], current: string, pick: (id: string) => void)}
  <div class="line">
    <span>{label}</span>
    {#each list as item (item.id)}
      <button
        class:primary={current === item.id}
        aria-pressed={current === item.id}
        onclick={() => pick(item.id)}
      >
        {#if current === item.id}<Icon name="check" />{/if} {item.name}
      </button>
    {/each}
  </div>
{/snippet}

{#snippet stepper(label: string, value: number, range: { min: number; max: number; step: number; default: number }, set: (v: number) => void)}
  <div class="line">
    <span>{label} {value}</span>
    <button onclick={() => set(value - range.step)} disabled={value <= range.min}>减小</button>
    <button onclick={() => set(value + range.step)} disabled={value >= range.max}>加大</button>
    <button onclick={() => set(range.default)}>复原</button>
  </div>
{/snippet}

<div class="panel" role="dialog" aria-label="设置">
  <div class="line">
    <button onclick={close}>关闭</button>
    {#if focus}<button onclick={focus}>专注模式</button>{/if}
    <button onclick={help}>快捷键说明（F1）</button>
  </div>

  <div class="line">
    <span>界面缩放 {Math.round(settings.zoom * 100)}%</span>
    <button onclick={() => zoomBy(-ZOOM.step)} disabled={settings.zoom <= ZOOM.min}>缩小</button>
    <button onclick={() => zoomBy(ZOOM.step)} disabled={settings.zoom >= ZOOM.max}>放大</button>
    <button onclick={() => change({ ...settings, zoom: ZOOM.default })}>复原</button>
  </div>

  <h2>排版和图片</h2>
  {#if issueOnly !== null}
    <label class="line">
      <input type="checkbox" checked={issueOnly} onchange={(e) => setIssueOnly(e.currentTarget.checked)} />
      只改这一期（取消勾选会回到全局设置）
    </label>
  {/if}
  {@render stepper("正文字号", settings.fontSize, { ...FONT }, (v) => change({ ...settings, fontSize: v }))}
  {@render stepper("行距", settings.lineHeight, LINE, (v) => change({ ...settings, lineHeight: v }))}
  {@render stepper("段距", settings.paraGap, GAP, (v) => change({ ...settings, paraGap: v }))}
  {@render choices("页边距", MARGINS, settings.margin, (id) => change({ ...settings, margin: id as Settings["margin"] }))}
  {@render choices("字体", FONTS, settings.font, (id) => change({ ...settings, font: id as Settings["font"] }))}
  {@render choices("图片", IMAGES, settings.images, (id) => change({ ...settings, images: id as Settings["images"] }))}

  <h2>主题</h2>
  {@render choices("颜色", THEMES, theme, (id) => change(withTheme(settings, id as Theme)))}
  {@render choices("切换方式", THEME_MODES, settings.themeMode, (id) =>
    change({ ...settings, themeMode: id as Settings["themeMode"] }),
  )}
  {#if settings.themeMode === "time"}
    <div class="line">
      {#each [["nightFrom", "深色从"], ["nightTo", "到"]] as const as [key, label] (key)}
        <label>
          {label}
          <select value={settings[key]} onchange={(e) => change({ ...settings, [key]: Number(e.currentTarget.value) })}>
            {#each hours as h (h)}<option value={h}>{h}:00</option>{/each}
          </select>
        </label>
      {/each}
    </div>
  {/if}

  <h2>其他</h2>
  {#each toggles as [key, label] (key)}
    <label class="line">
      <input
        type="checkbox"
        checked={settings[key]}
        onchange={(e) => change({ ...settings, [key]: e.currentTarget.checked })}
      />
      {label}
    </label>
  {/each}
  <label class="line">
    <input
      type="checkbox"
      checked={motion}
      onchange={(e) => change({ ...settings, animations: e.currentTarget.checked })}
    />
    动画{settings.animations === DEFAULTS.animations ? "（按内存大小自动）" : ""}
  </label>
</div>

<style>
  .line {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 10px;
  }
  .panel {
    display: flex;
    flex-direction: column;
    gap: 16px;
    padding: 16px 16px 20px;
    background: var(--bg);
    border-bottom: 1px solid var(--line);
    max-height: 60vh;
    overflow-y: auto;
  }
  h2 {
    margin: 6px 0 0;
    padding-bottom: 4px;
    border-bottom: 1px solid var(--line);
    font-family: var(--font-ui);
    font-size: 0.8em;
    font-weight: 600;
    letter-spacing: 0.08em;
    color: var(--muted);
  }
  input {
    width: 26px;
    height: 26px;
  }
  label {
    min-height: 44px;
  }
</style>
