<script lang="ts">
  import { push } from "svelte-spa-router";
  import type { ContinueItem } from "$lib/api";
  import { throughActionLabel } from "$lib/format";
  import Icon from "./Icon.svelte";
  import Poster from "./Poster.svelte";
  import ProgressBar from "./ProgressBar.svelte";

  let {
    item,
    busy = false,
    onquick,
    onnote,
    onthrough,
  }: {
    item: ContinueItem;
    busy?: boolean;
    onquick: () => void;
    onnote: () => void;
    onthrough: () => void;
  } = $props();

  const throughLabel = $derived(throughActionLabel(item.card.type));
  let menuOpen = $state(false);

  function open() {
    push(`/media/${encodeURIComponent(item.card.id)}`);
  }

  function toggleMenu(e: MouseEvent) {
    e.stopPropagation();
    menuOpen = !menuOpen;
  }

  function pick(action: () => void) {
    menuOpen = false;
    action();
  }
</script>

<svelte:window
  onclick={() => (menuOpen = false)}
  onkeydown={(e: KeyboardEvent) => {
    if (e.key === "Escape") menuOpen = false;
  }}
/>

<div class="panel cont">
  <button type="button" class="poster-btn" onclick={open} title={item.card.title} aria-label={item.card.title}>
    <Poster cover={item.card.cover} title={item.card.title} type={item.card.type} class="rounded-2xl w-[96px] h-[144px]" />
  </button>
  <div class="body">
    <button type="button" class="title line-clamp-2" onclick={open} title={item.card.title}>{item.card.title}</button>
    <div class="sub">{item.progressLabel}</div>
    <ProgressBar percent={item.card.percent} height={7} class="mt-2.5" />
    <div class="actions">
      <button type="button" class="quick" onclick={onquick} disabled={busy}>{item.quickLabel}</button>
      <div class="menu-wrap">
        <button
          type="button"
          class="more"
          aria-label="More actions"
          aria-haspopup="menu"
          aria-expanded={menuOpen}
          onclick={toggleMenu}
          disabled={busy}
        >
          ⋯
        </button>
        {#if menuOpen}
          <div class="menu" role="menu">
            <button type="button" role="menuitem" class="menu-item" onclick={() => pick(onnote)} disabled={busy}>
              <Icon name="note" size={14} /> Note
            </button>
            <button type="button" role="menuitem" class="menu-item" onclick={() => pick(onthrough)} disabled={busy}>
              {throughLabel}
            </button>
          </div>
        {/if}
      </div>
    </div>
  </div>
</div>

<style>
  .cont {
    display: flex;
    gap: 1rem;
    padding: 0.9rem;
    align-items: flex-start;
    width: 100%;
    max-width: 100%;
  }
  .poster-btn {
    background: transparent;
    border: 0;
    padding: 0;
    flex-shrink: 0;
    border-radius: 16px;
  }
  .body {
    flex: 1;
    min-width: 0;
    align-self: stretch;
    display: flex;
    flex-direction: column;
  }
  .title {
    background: transparent;
    border: 0;
    padding: 0;
    color: var(--text);
    font-weight: 750;
    font-size: 16px;
    line-height: 1.22;
    text-align: left;
    max-width: 100%;
    min-width: 0;
    overflow-wrap: anywhere;
    cursor: pointer;
  }
  .title:hover {
    color: var(--accent-soft);
  }
  .sub {
    color: var(--muted);
    font-size: 12px;
    margin-top: 0.3rem;
  }
  .actions {
    display: flex;
    align-items: center;
    gap: 0.4rem;
    margin-top: auto;
    padding-top: 0.85rem;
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
  .more:disabled,
  .menu-item:disabled {
    opacity: 0.55;
    cursor: default;
  }
  .menu-wrap {
    position: relative;
    margin-left: auto;
  }
  .more {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 32px;
    height: 30px;
    padding: 0;
    border-radius: 10px;
    border: 1px solid rgba(255, 255, 255, 0.14);
    background: transparent;
    color: var(--muted);
    font-size: 18px;
    font-weight: 700;
    line-height: 1;
    transition:
      color 0.15s ease,
      background 0.15s ease,
      border-color 0.15s ease;
  }
  .more:hover {
    color: var(--text);
    background: rgba(255, 255, 255, 0.06);
    border-color: rgba(255, 255, 255, 0.24);
  }
  .menu {
    position: absolute;
    right: 0;
    bottom: calc(100% + 0.35rem);
    z-index: 20;
    min-width: 156px;
    padding: 0.3rem;
    border-radius: 12px;
    border: 1px solid rgba(255, 255, 255, 0.1);
    background: var(--panel-2);
    box-shadow: 0 14px 34px rgba(0, 0, 0, 0.45);
    display: flex;
    flex-direction: column;
    gap: 0.15rem;
  }
  .menu-item {
    display: flex;
    align-items: center;
    gap: 0.45rem;
    width: 100%;
    padding: 0.42rem 0.55rem;
    border: 0;
    border-radius: 8px;
    background: transparent;
    color: var(--text-soft);
    font-size: 12px;
    font-weight: 550;
    text-align: left;
    white-space: nowrap;
  }
  .menu-item:hover {
    color: var(--text);
    background: rgba(255, 255, 255, 0.07);
  }
</style>
