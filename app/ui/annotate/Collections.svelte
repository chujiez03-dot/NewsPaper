<!-- 主题本：保存的筛选条件。点一个就按它筛选。 -->
<script lang="ts">
  import { fromSaved, isEmpty, sameFilter, type Filter } from "./overview.ts";
  import type { Collection } from "./types.ts";

  let {
    collections,
    filter,
    deleted,
    apply,
    save,
    remove,
  }: {
    collections: Collection[];
    filter: Filter;
    deleted: boolean;
    apply: (filter: Filter) => void;
    /** 把当前条件存成主题本；成功返回 true */
    save: (name: string) => Promise<boolean>;
    remove: (id: number) => void;
  } = $props();

  let name = $state<string | null>(null);
  /** 删除要点两次 */
  let armed = $state<number | null>(null);

  const active = $derived(
    deleted ? undefined : collections.find((c) => sameFilter(fromSaved(c.filter), filter)),
  );
  $effect(() => {
    void active;
    armed = null;
  });

  async function submit(e: SubmitEvent) {
    e.preventDefault();
    if (name?.trim() && (await save(name))) name = null;
  }
  const focus = (node: HTMLElement) => node.focus();
</script>

<div class="row" role="group" aria-label="主题本">
  <span class="label">主题本</span>
  {#each collections as c (c.id)}
    <button aria-pressed={active?.id === c.id} onclick={() => apply(fromSaved(c.filter))}>
      {c.name}
    </button>
  {/each}
  {#if name !== null}
    <form class="row" onsubmit={submit}>
      <input bind:value={name} maxlength="20" placeholder="主题本名字" aria-label="主题本名字" use:focus />
      <button class="primary" type="submit" disabled={!name.trim()}>保存</button>
      <button type="button" onclick={() => (name = null)}>取消</button>
    </form>
  {:else if active}
    <button
      onclick={() => {
        if (armed === active.id) remove(active.id);
        else armed = active.id;
      }}
    >
      {armed === active.id ? `再点一次删除「${active.name}」` : "删除这个主题本"}
    </button>
  {:else}
    <button disabled={deleted || isEmpty(filter)} onclick={() => (name = "")}>
      把当前筛选存为主题本
    </button>
  {/if}
</div>

<style>
  .row {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    align-items: center;
  }
  .label {
    color: var(--muted);
  }
  [aria-pressed="true"] {
    border: 2px solid var(--accent);
    color: var(--accent);
  }
  input {
    min-height: 44px;
    font: inherit;
  }
</style>
