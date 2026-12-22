<script lang="ts">
  import { push } from "svelte-spa-router";
  import type { ContinueItem } from "$lib/api";
  import { kindLabel } from "$lib/format";
  import Poster from "./Poster.svelte";
  import ProgressBar from "./ProgressBar.svelte";

  let {
    item,
    busy = false,
    onquick,
    onnote,
  }: {
    item: ContinueItem;
    busy?: boolean;
    onquick: () => void;
    onnote: () => void;
  } = $props();

  function open() {
    push(`/media/${encodeURIComponent(item.card.id)}`);
  }
</script>

<div class="panel cont">
  <button type="button" class="poster-btn" onclick={open} title={item.card.title} aria-label={item.card.title}>
    <Poster cover={item.card.cover} title={item.card.title} class="rounded-xl w-[74px] h-[104px]" />
  </button>
  <div class="flex-1 min-w-0">
    <button type="button" class="title" onclick={open}>{item.card.title}</button>
    <div class="sub">{kindLabel(item.card.type)} · {item.progressLabel}</div>
    <ProgressBar percent={item.card.percent} height={7} class="mt-2.5" />
    <div class="actions">
      <button type="button" class="btn-amber quick" onclick={onquick} disabled={busy}>{item.quickLabel}</button>
      <button type="button" class="btn-ghost" onclick={onnote} disabled={busy}>Note</button>
      {#if item.nextLabel}
        <span class="next">Next: {item.nextLabel}</span>
      {/if}
    </div>
  </div>
</div>

<style>
  .cont {
    display: flex;
    gap: 1.05rem;
    padding: 1rem;
    align-items: center;
  }
  .poster-btn {
    background: transparent;
    border: 0;
    padding: 0;
    flex-shrink: 0;
    border-radius: 12px;
  }
  .title {
    background: transparent;
    border: 0;
    padding: 0;
    color: var(--text);
    font-weight: 750;
    font-size: 19px;
    line-height: 1.2;
    text-align: left;
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    display: block;
  }
  .title:hover {
    color: var(--accent-soft);
  }
  .sub {
    color: var(--muted);
    font-size: 14px;
    margin-top: 0.2rem;
  }
  .actions {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 0.55rem;
    margin-top: 0.85rem;
  }
  .quick {
    min-width: 86px;
  }
  .next {
    color: var(--muted);
    font-size: 13.5px;
    font-weight: 500;
    margin-left: 0.15rem;
  }
</style>
