<script lang="ts">
  import { push } from "svelte-spa-router";
  import type { Card } from "$lib/api";
  import { fmtNumber, kindLabel, statusLabel } from "$lib/format";
  import Poster from "./Poster.svelte";
  import ProgressBar from "./ProgressBar.svelte";

  let { card, layout = "grid" }: { card: Card; layout?: "grid" | "list" } = $props();

  const sub = $derived.by(() => {
    if (card.status === "active") {
      return `${kindLabel(card.type)} · ${card.progressLabel}`;
    }
    const parts: string[] = [kindLabel(card.type)];
    if (card.rating != null) parts.push(`★ ${fmtNumber(card.rating)}`);
    if (card.status !== "planned") parts.push(statusLabel(card.status));
    else if (card.favorite) parts.push("Planned");
    return parts.join(" · ");
  });

  function open() {
    push(`/media/${encodeURIComponent(card.id)}`);
  }
</script>

{#if layout === "grid"}
  <button type="button" class="card-grid group" onclick={open} title={card.title}>
    <div class="poster-wrap">
      <Poster
        cover={card.cover}
        title={card.title}
        class="w-full aspect-[2/3] rounded-2xl transition duration-200 ease-out group-hover:-translate-y-[3px] group-hover:scale-[1.015] group-hover:shadow-[0_14px_30px_rgba(0,0,0,0.4)]"
      />
      {#if card.favorite}
        <span class="fav" title="Favourite" aria-label="Favourite">♥</span>
      {/if}
    </div>
    <div class="meta">
      <div class="title">{card.title}</div>
      <div class="sub">{sub}</div>
      {#if card.status === "active"}
        <ProgressBar percent={card.percent} height={5} class="mt-1.5" />
      {/if}
    </div>
  </button>
{:else}
  <button type="button" class="card-list group" onclick={open} title={card.title}>
    <Poster cover={card.cover} title={card.title} class="rounded-xl w-[52px] h-[74px]" />
    <div class="min-w-0 flex-1 text-left">
      <div class="flex items-center gap-2">
        <span class="list-title truncate">{card.title}</span>
        {#if card.year}<span class="muted text-xs">{card.year}</span>{/if}
        {#if card.favorite}<span class="text-[#f5a524] text-sm">♥</span>{/if}
      </div>
      <div class="sub mt-0.5">{sub}</div>
      {#if card.status === "active"}
        <ProgressBar percent={card.percent} height={5} class="mt-2 max-w-[260px]" />
      {/if}
    </div>
    <div class="list-right">
      {#if card.rating != null}
        <span class="rating-star">★ {fmtNumber(card.rating)}</span>
      {/if}
      <span class="status-pill" data-status={card.status}>{statusLabel(card.status)}</span>
    </div>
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
  .fav {
    position: absolute;
    top: 8px;
    right: 8px;
    width: 26px;
    height: 26px;
    border-radius: 999px;
    background: rgba(15, 17, 21, 0.72);
    color: var(--accent);
    display: grid;
    place-items: center;
    font-size: 13px;
    backdrop-filter: blur(4px);
  }
  .meta {
    margin-top: 0.65rem;
    min-width: 0;
  }
  .title {
    font-weight: 700;
    font-size: 15px;
    line-height: 1.25;
    color: var(--text);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .sub {
    color: var(--muted);
    font-size: 13px;
    margin-top: 0.2rem;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .card-list {
    display: flex;
    align-items: center;
    gap: 0.9rem;
    width: 100%;
    background: var(--panel);
    border: 1px solid rgba(255, 255, 255, 0.035);
    border-radius: 16px;
    padding: 0.65rem 0.9rem 0.65rem 0.65rem;
    transition: background 0.15s ease;
  }
  .card-list:hover {
    background: var(--panel-2);
  }
  .list-title {
    font-weight: 650;
    font-size: 15px;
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
    font-size: 13px;
  }
  .status-pill {
    font-size: 11.5px;
    font-weight: 600;
    padding: 0.18rem 0.55rem;
    border-radius: 999px;
    background: var(--chip);
    color: #cbd1da;
    white-space: nowrap;
  }
  .status-pill[data-status="active"] {
    background: rgba(245, 165, 36, 0.16);
    color: var(--accent-soft);
  }
  .status-pill[data-status="completed"] {
    background: rgba(55, 179, 154, 0.16);
    color: #6fd3bf;
  }
</style>
