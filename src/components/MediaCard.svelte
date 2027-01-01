<script lang="ts">
  import { push } from "svelte-spa-router";
  import type { Card } from "$lib/api";
  import { fmtNumber, statusColor, statusLabel } from "$lib/format";
  import Poster from "./Poster.svelte";
  import ProgressBar from "./ProgressBar.svelte";

  let {
    card,
    layout = "grid",
    onopen,
  }: { card: Card; layout?: "grid" | "list"; onopen?: (card: Card) => void } = $props();

  const statusText = $derived(
    card.status === "active" ? card.progressLabel : statusLabel(card.status),
  );

  function open() {
    onopen?.(card);
    push(`/media/${encodeURIComponent(card.id)}`);
  }
</script>

{#if layout === "grid"}
  <button type="button" class="card-grid group" data-media-id={card.id} onclick={open} title={card.title}>
    <div class="poster-wrap">
      {#if card.type === "collection"}
        <span class="stack-layer deep" aria-hidden="true"></span>
        <span class="stack-layer" aria-hidden="true"></span>
      {/if}
      <Poster
        cover={card.cover}
        title={card.title}
        type={card.type}
        class="w-full aspect-[2/3] rounded-2xl transition duration-200 ease-out group-hover:-translate-y-[3px] group-hover:scale-[1.015] group-hover:shadow-[0_14px_30px_rgba(0,0,0,0.4)]"
      />
      {#if card.status === "active"}
        <div class="poster-progress" aria-hidden="true">
          <ProgressBar percent={card.percent} height={4} />
        </div>
      {/if}
      {#if card.favorite}
        <span class="fav" title="Favourite" aria-label="Favourite">♥</span>
      {/if}
    </div>
    <div class="meta">
      <div class="title">{card.title}</div>
      <div class="sub">
        {#if card.rating != null}
          <span class="rating">★ {fmtNumber(card.rating)}</span>
        {/if}
        {#if card.rating != null && statusText}
          <span class="sep">·</span>
        {/if}
        {#if statusText}
          <span class="status-dot" style:background={statusColor(card.status)}></span>
          <span class="sub-text">{statusText}</span>
        {/if}
      </div>
    </div>
  </button>
{:else}
  <button type="button" class="card-list group" data-media-id={card.id} onclick={open} title={card.title}>
    <Poster cover={card.cover} title={card.title} type={card.type} class="rounded-xl w-[52px] h-[74px]" />
    <div class="min-w-0 flex-1 text-left">
      <div class="flex items-center gap-2">
        <span class="list-title truncate">{card.title}</span>
        {#if card.year}<span class="muted text-xs">{card.year}</span>{/if}
        {#if card.favorite}<span class="text-[var(--accent)] text-sm">♥</span>{/if}
      </div>
      {#if card.status === "active"}
        <div class="sub mt-0.5">
          <span class="status-dot" style:background={statusColor(card.status)}></span>
          <span class="sub-text">{card.progressLabel}</span>
        </div>
      {/if}
    </div>
    <div class="list-right">
      {#if card.rating != null}
        <span class="rating-star">★ {fmtNumber(card.rating)}</span>
      {/if}
      <span class="status-pill" data-status={card.status}>{statusLabel(card.status)}</span>
    </div>
    {#if card.status === "active"}
      <div class="list-progress" aria-hidden="true">
        <ProgressBar percent={card.percent} height={4} />
      </div>
    {/if}
  </button>
{/if}

<style>
  .card-grid {
    display: flex;
    flex-direction: column;
    width: 100%;
    text-align: left;
    min-width: 0;
    background: transparent;
    border: 0;
    padding: 0;
  }
  .poster-wrap {
    position: relative;
    width: 100%;
  }
  .poster-wrap :global(.poster) {
    position: relative;
    z-index: 1;
  }
  .stack-layer {
    position: absolute;
    top: -5px;
    left: 9%;
    right: 9%;
    height: 18px;
    border-radius: 11px 11px 6px 6px;
    background: color-mix(in srgb, var(--panel-2) 68%, #ffffff 32%);
    border-top: 1px solid rgba(255, 255, 255, 0.24);
    border-left: 1px solid rgba(255, 255, 255, 0.08);
    border-right: 1px solid rgba(255, 255, 255, 0.08);
    pointer-events: none;
  }
  .stack-layer.deep {
    top: -9px;
    left: 18%;
    right: 18%;
    height: 16px;
    background: color-mix(in srgb, var(--panel-2) 84%, #ffffff 16%);
    border-top-color: rgba(255, 255, 255, 0.18);
    opacity: 0.9;
  }
  .poster-progress {
    position: absolute;
    left: 0;
    right: 0;
    bottom: 0;
    z-index: 2;
    overflow: hidden;
    border-radius: 0 0 1rem 1rem;
    background: rgba(15, 17, 21, 0.45);
  }
  .poster-progress :global(.track) {
    border-radius: 0;
    background: rgba(15, 17, 21, 0.45);
  }
  .fav {
    position: absolute;
    top: 8px;
    right: 8px;
    z-index: 2;
    width: 26px;
    height: 26px;
    border-radius: 999px;
    background: rgba(15, 17, 21, 0.72);
    color: var(--accent);
    display: grid;
    place-items: center;
    font-size: 11.5px;
    backdrop-filter: blur(4px);
  }
  .meta {
    margin-top: 0.4rem;
    min-width: 0;
  }
  .title {
    font-weight: 700;
    font-size: 13px;
    line-height: 1.25;
    color: var(--text);
    overflow: hidden;
    display: -webkit-box;
    line-clamp: 2;
    -webkit-line-clamp: 2;
    -webkit-box-orient: vertical;
  }
  .sub {
    display: flex;
    align-items: center;
    gap: 0.28rem;
    min-width: 0;
    color: var(--muted);
    font-size: 11.5px;
    margin-top: 0.25rem;
    overflow: hidden;
    white-space: nowrap;
  }
  .rating {
    color: var(--accent);
    font-weight: 650;
    flex-shrink: 0;
  }
  .sep {
    color: var(--dim);
    flex-shrink: 0;
  }
  .status-dot {
    width: 6px;
    height: 6px;
    border-radius: 999px;
    flex-shrink: 0;
    opacity: 0.9;
  }
  .sub-text {
    overflow: hidden;
    text-overflow: ellipsis;
    min-width: 0;
  }
  .card-list {
    position: relative;
    display: flex;
    align-items: center;
    gap: 0.9rem;
    width: 100%;
    overflow: hidden;
    background: var(--panel);
    border: 1px solid rgba(255, 255, 255, 0.035);
    border-radius: 16px;
    padding: 0.65rem 0.9rem 0.65rem 0.65rem;
    transition: background 0.15s ease;
  }
  .card-list:hover {
    background: var(--panel-2);
  }
  .list-progress {
    position: absolute;
    left: 0;
    right: 0;
    bottom: 0;
    z-index: 1;
  }
  .list-progress :global(.track) {
    border-radius: 0;
    background: rgba(15, 17, 21, 0.45);
  }
  .list-title {
    font-weight: 650;
    font-size: 13px;
    color: var(--text);
  }
  .list-right {
    display: flex;
    flex-direction: column;
    align-items: flex-end;
    gap: 0.3rem;
    flex-shrink: 0;
  }
  .rating-star {
    color: var(--accent);
    font-weight: 700;
    font-size: 11.5px;
  }
  .status-pill {
    display: inline-flex;
    align-items: center;
    gap: 0.3rem;
    font-size: 10px;
    font-weight: 600;
    padding: 0.18rem 0.55rem;
    border-radius: 999px;
    background: var(--chip);
    color: var(--text-soft);
    white-space: nowrap;
  }
  .status-pill[data-status="active"] {
    background: rgba(var(--accent-rgb), 0.16);
    color: var(--accent-soft);
  }
  .status-pill[data-status="completed"] {
    background: rgba(var(--teal-rgb), 0.16);
    color: #6fd3bf;
  }
</style>
