<script lang="ts">
  import { push } from "svelte-spa-router";
  import type { ContinueItem } from "$lib/api";
  import Icon from "./Icon.svelte";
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
    <Poster cover={item.card.cover} title={item.card.title} type={item.card.type} class="rounded-xl w-[74px] h-[104px]" />
  </button>
  <div class="flex-1 min-w-0">
    <div class="head">
      <button type="button" class="title" onclick={open}>{item.card.title}</button>
      {#if item.nextLabel}
        <span class="next">Next: {item.nextLabel}</span>
      {/if}
    </div>
    <div class="sub">{item.progressLabel}</div>
    <ProgressBar percent={item.card.percent} height={7} class="mt-3" />
    <div class="actions">
      <button type="button" class="quick" onclick={onquick} disabled={busy}>{item.quickLabel}</button>
      <button type="button" class="note-btn" onclick={onnote} disabled={busy}>
        <Icon name="note" size={14} /> Note
      </button>
    </div>
  </div>
</div>

<style>
  .cont {
    display: flex;
    gap: 1.05rem;
    padding: 1rem;
    align-items: center;
    width: 100%;
    max-width: 100%;
  }
  .poster-btn {
    background: transparent;
    border: 0;
    padding: 0;
    flex-shrink: 0;
    border-radius: 12px;
  }
  .head {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: 0.75rem;
    min-width: 0;
  }
  .title {
    background: transparent;
    border: 0;
    padding: 0;
    color: var(--text);
    font-weight: 750;
    font-size: 17.5px;
    line-height: 1.2;
    text-align: left;
    max-width: 100%;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    display: block;
    cursor: pointer;
  }
  .title:hover {
    color: var(--accent-soft);
  }
  .sub {
    color: var(--muted);
    font-size: 12.5px;
    margin-top: 0.2rem;
  }
  .actions {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 0.4rem;
    margin-top: 0.7rem;
  }
  .quick {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    min-width: 82px;
    padding: 0.36rem 0.78rem;
    border-radius: 10px;
    border: 1px solid rgba(var(--accent-rgb), 0.3);
    background: rgba(var(--accent-rgb), 0.15);
    color: var(--accent-soft);
    font-size: 12px;
    font-weight: 650;
    white-space: nowrap;
    transition:
      background 0.15s ease,
      transform 0.1s ease;
  }
  .quick:hover {
    background: rgba(var(--accent-rgb), 0.25);
  }
  .quick:active {
    transform: scale(0.97);
  }
  .quick:disabled,
  .note-btn:disabled {
    opacity: 0.55;
    cursor: default;
  }
  .note-btn {
    display: inline-flex;
    align-items: center;
    gap: 0.32rem;
    padding: 0.36rem 0.5rem;
    border: 0;
    border-radius: 10px;
    background: transparent;
    color: var(--muted);
    font-size: 12px;
    font-weight: 550;
    transition:
      color 0.15s ease,
      background 0.15s ease;
  }
  .note-btn:hover {
    color: var(--text);
    background: rgba(255, 255, 255, 0.05);
  }
  .next {
    color: var(--muted);
    font-size: 12.5px;
    font-weight: 500;
    white-space: nowrap;
    flex-shrink: 0;
  }
</style>
