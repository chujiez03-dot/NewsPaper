<!-- 空状态：一幅线条小图加一句标题、一句提示。不用外部图片。 -->
<script lang="ts">
  let { kind, title, hint = "" }: { kind: "paper" | "bookmark" | "mark" | "word"; title: string; hint?: string } = $props();
</script>

<div class="empty">
  <svg viewBox="0 0 96 64" width="96" height="64" aria-hidden="true" focusable="false">
    {#if kind === "paper"}
      <rect x="14" y="6" width="68" height="52" rx="2" />
      <path d="M22 16h52M22 22h52" />
      <path d="M22 32h22M22 38h22M22 44h16M52 32h22M52 38h22M52 44h22" />
    {:else if kind === "bookmark"}
      <path d="M34 6h28v50l-14-11-14 11z" />
      <path d="M72 18h10M72 26h10M14 18h10M14 26h10" />
    {:else if kind === "mark"}
      <path d="M16 16h64M16 28h64M16 40h40M16 52h52" />
      <path d="M30 30h40" class="strong" />
    {:else}
      <rect x="22" y="6" width="52" height="52" rx="2" />
      <text x="48" y="42" text-anchor="middle" class="aa">Aa</text>
    {/if}
  </svg>
  <p class="title">{title}</p>
  {#if hint}<p class="hint">{hint}</p>{/if}
</div>

<style>
  .empty {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 6px;
    padding: 32px 16px;
    text-align: center;
    color: var(--muted);
  }
  svg {
    fill: none;
    stroke: currentColor;
    stroke-width: 1.25;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .strong {
    stroke: var(--accent);
    stroke-width: 3;
  }
  .aa {
    fill: currentColor;
    stroke: none;
    font: 600 28px var(--font-serif);
  }
  p {
    margin: 0;
  }
  .title {
    color: var(--fg);
    font-family: var(--font-serif);
    font-size: 1.1em;
    font-weight: 600;
  }
  .hint {
    max-width: 28em;
  }
</style>
