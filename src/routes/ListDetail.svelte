<script lang="ts">
  import { push } from "svelte-spa-router";
  import { api, errorMessage, type Card, type ListDetail } from "$lib/api";
  import { fmtDate } from "$lib/format";
  import { toast, toastError } from "$lib/toast.svelte";
  import Icon from "$components/Icon.svelte";
  import MediaCard from "$components/MediaCard.svelte";

  let { params = {} as Record<string, string> } = $props();
  const listId = $derived(decodeURIComponent(params.id ?? ""));

  let detail = $state<ListDetail | null>(null);
  let libraryCards = $state<Card[]>([]);
  let loading = $state(true);
  let error = $state<string | null>(null);
  let selected = $state("");
  let busy = $state(false);
  let confirmDelete = $state(false);
  let dragMediaId = $state<string | null>(null);
  let dragOverMediaId = $state<string | null>(null);
  let reorderBusy = $state(false);

  const available = $derived(
    libraryCards.filter((c) => !(detail?.items ?? []).some((i) => i.id === c.id)),
  );
  const isRanked = $derived(detail?.list.ranked ?? false);

  async function load() {
    try {
      detail = await api.listDetail(listId);
      error = null;
    } catch (e) {
      error = errorMessage(e);
    } finally {
      loading = false;
    }
  }

  $effect(() => {
    const id = listId;
    let cancelled = false;
    loading = true;
    api
      .listDetail(id)
      .then((res) => {
        if (!cancelled) {
          detail = res;
          error = null;
        }
      })
      .catch((e) => {
        if (!cancelled) error = errorMessage(e);
      })
      .finally(() => {
        if (!cancelled) loading = false;
      });
    api
      .library({ kind: null, status: null, favorite: null, q: null, sort: "title", list: null, tag: null })
      .then((res) => {
        if (!cancelled) libraryCards = res;
      })
      .catch(() => {});
    return () => {
      cancelled = true;
    };
  });

  async function addSelected() {
    if (!selected || busy) return;
    busy = true;
    try {
      await api.addToList(listId, selected);
      selected = "";
      await load();
    } catch (e) {
      toastError(e);
    } finally {
      busy = false;
    }
  }

  async function removeItem(mediaId: string) {
    try {
      await api.removeFromList(listId, mediaId);
      await load();
    } catch (e) {
      toastError(e);
    }
  }

  function cellClass(card: Card): string {
    let cls = "cell";
    if (isRanked) cls += " ranked reorderable";
    if (dragMediaId === card.id) cls += " dragging";
    if (dragOverMediaId === card.id) cls += " drag-over";
    return cls;
  }

  function startDrag(e: DragEvent, mediaId: string) {
    if (!isRanked || reorderBusy) {
      e.preventDefault();
      return;
    }
    dragMediaId = mediaId;
    dragOverMediaId = null;
    if (e.dataTransfer) {
      e.dataTransfer.effectAllowed = "move";
      e.dataTransfer.setData("text/plain", mediaId);
    }
  }

  function overCard(e: DragEvent, mediaId: string) {
    if (!dragMediaId || dragMediaId === mediaId || reorderBusy) return;
    e.preventDefault();
    if (e.dataTransfer) e.dataTransfer.dropEffect = "move";
    dragOverMediaId = mediaId;
  }

  function leaveCard(mediaId: string) {
    if (dragOverMediaId === mediaId) dragOverMediaId = null;
  }

  async function dropCard(e: DragEvent, targetId: string) {
    e.preventDefault();
    const sourceId = dragMediaId;
    dragMediaId = null;
    dragOverMediaId = null;
    if (!sourceId || sourceId === targetId || reorderBusy) return;
    await moveItem(sourceId, targetId);
  }

  function endDrag() {
    dragMediaId = null;
    dragOverMediaId = null;
  }

  async function moveItem(sourceId: string, targetId: string) {
    if (!detail || reorderBusy) return;
    const items = detail.items;
    const ids = items.map((c) => c.id);
    const from = ids.indexOf(sourceId);
    const to = ids.indexOf(targetId);
    if (from < 0 || to < 0 || from === to) return;
    const nextIds = [...ids];
    const [moved] = nextIds.splice(from, 1);
    nextIds.splice(to, 0, moved);
    const byId = new Map(items.map((c) => [c.id, c]));
    detail = { ...detail, items: nextIds.map((id) => byId.get(id)!).filter(Boolean) };
    reorderBusy = true;
    try {
      await api.reorderList(listId, nextIds);
      await load();
    } catch (e) {
      toastError(e);
      await load();
    } finally {
      reorderBusy = false;
    }
  }

  async function removeList() {
    if (busy) return;
    busy = true;
    try {
      await api.deleteList(listId);
      toast("List deleted", "success");
      push("/lists");
    } catch (e) {
      toastError(e);
    } finally {
      busy = false;
    }
  }
</script>

<div class="fade-up">
  <button type="button" class="back" onclick={() => push("/lists")}>
    <Icon name="arrow-left" size={16} /> Lists
  </button>

  {#if error}
    <div class="panel p-5 mt-3 text-center text-[var(--danger)]">{error}</div>
  {:else if loading && !detail}
    <div class="muted text-center py-10">Loading list…</div>
  {:else if detail}
    <div class="head">
      <div class="min-w-0">
        <div class="flex items-center gap-2 flex-wrap">
          <h1 class="page-title">{detail.list.name}</h1>
          {#if detail.list.ranked}<span class="ranked-pill">Ranked</span>{/if}
        </div>
        {#if detail.list.description}<p class="desc">{detail.list.description}</p>{/if}
        <div class="muted text-sm mt-1">
          {detail.items.length} item{detail.items.length === 1 ? "" : "s"} · updated {fmtDate(detail.list.updatedAt)}
          {#if isRanked && detail.items.length > 1}
            <span> · drag items to change their rank</span>
          {/if}
        </div>
      </div>
      <div class="head-actions">
        {#if confirmDelete}
          <span class="muted text-sm">Delete this list?</span>
          <button type="button" class="btn-ghost danger" onclick={removeList} disabled={busy}>Delete</button>
          <button type="button" class="btn-ghost" onclick={() => (confirmDelete = false)}>Cancel</button>
        {:else}
          <button type="button" class="btn-ghost" onclick={() => (confirmDelete = true)}>
            <Icon name="trash" size={16} /> Delete
          </button>
        {/if}
      </div>
    </div>

    <div class="panel add-row">
      <select class="input-dark add-select" bind:value={selected} aria-label="Choose a title from your library">
        <option value="">Add a title from your library…</option>
        {#each available as c (c.id)}
          <option value={c.id}>{c.title}{c.year ? ` (${c.year})` : ""}</option>
        {/each}
      </select>
      <button type="button" class="btn-amber" disabled={!selected || busy} onclick={addSelected}>
        <Icon name="plus" size={16} /> Add
      </button>
    </div>

    {#if detail.items.length === 0}
      <div class="panel empty mt-4">
        <p class="font-semibold">This list is empty</p>
        <p class="muted text-sm mt-1">Pick a title from your library above to add it.</p>
        <button class="btn-ghost mt-4" onclick={() => push("/library")}>Open library</button>
      </div>
    {:else}
      <div class="grid">
        {#each detail.items as card, idx (card.id)}
          <div
            role="listitem"
            class={cellClass(card)}
            draggable={isRanked}
            ondragstart={(e: DragEvent) => startDrag(e, card.id)}
            ondragover={(e: DragEvent) => overCard(e, card.id)}
            ondragleave={() => leaveCard(card.id)}
            ondrop={(e: DragEvent) => dropCard(e, card.id)}
            ondragend={endDrag}
          >
            {#if isRanked}
              <span class="rank" aria-label={`Rank ${idx + 1}`}>{idx + 1}</span>
            {/if}
            <MediaCard {card} />
            <button type="button" class="remove" aria-label={`Remove ${card.title} from list`} onclick={() => removeItem(card.id)}>
              <Icon name="x" size={14} />
            </button>
          </div>
        {/each}
      </div>
    {/if}
  {/if}
</div>

<style>
  .back {
    display: inline-flex;
    align-items: center;
    gap: 0.35rem;
    background: transparent;
    border: 0;
    color: var(--muted);
    font-size: 12px;
    font-weight: 600;
    padding: 0.2rem 0;
  }
  .back:hover {
    color: var(--text);
  }
  .head {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 1rem;
    margin-top: 0.6rem;
    flex-wrap: wrap;
  }
  .page-title {
    font-size: 24.5px;
    font-weight: 800;
    letter-spacing: -0.02em;
    margin: 0;
  }
  .ranked-pill {
    font-size: 10px;
    font-weight: 700;
    color: var(--accent);
    background: rgba(var(--accent-rgb), 0.13);
    border-radius: 999px;
    padding: 0.15rem 0.55rem;
  }
  .desc {
    color: var(--muted);
    font-size: 12.5px;
    margin: 0.45rem 0 0;
    max-width: 62ch;
    line-height: 1.5;
  }
  .head-actions {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    flex-wrap: wrap;
  }
  .btn-ghost.danger {
    background: var(--danger);
    color: #2b0b0b;
    font-weight: 700;
  }
  .add-row {
    display: flex;
    gap: 0.5rem;
    padding: 0.7rem;
    margin-top: 1.1rem;
    align-items: center;
    flex-wrap: wrap;
  }
  .add-select {
    flex: 1;
    min-width: 180px;
    font-size: 12.5px;
    padding-top: 0.55rem;
    padding-bottom: 0.55rem;
    background-color: var(--panel-2);
    border-color: transparent;
  }
  .add-row .btn-amber {
    padding: 0.55rem 0.95rem;
    font-size: 12px;
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(150px, 1fr));
    align-items: start;
    row-gap: 30px;
    column-gap: 0.9rem;
    margin-top: 1.3rem;
  }
  @media (max-width: 520px) {
    .grid {
      grid-template-columns: repeat(auto-fill, minmax(128px, 1fr));
      row-gap: 26px;
      column-gap: 0.75rem;
    }
  }
  .cell {
    position: relative;
    min-width: 0;
  }
  .cell.reorderable {
    cursor: grab;
    border-radius: 14px;
  }
  .cell.dragging {
    opacity: 0.45;
  }
  .cell.drag-over {
    outline: 2px dashed rgba(var(--accent-rgb), 0.7);
    outline-offset: 4px;
  }
  .rank {
    position: absolute;
    top: 6px;
    left: 6px;
    z-index: 2;
    min-width: 26px;
    height: 26px;
    padding: 0 0.4rem;
    border-radius: 999px;
    display: grid;
    place-items: center;
    background: rgba(15, 17, 21, 0.82);
    color: var(--accent-soft);
    font-size: 12px;
    font-weight: 750;
    font-variant-numeric: tabular-nums;
    backdrop-filter: blur(4px);
    pointer-events: none;
  }
  .remove {
    position: absolute;
    top: 6px;
    left: 6px;
    width: 26px;
    height: 26px;
    border-radius: 999px;
    border: 0;
    display: grid;
    place-items: center;
    background: rgba(15, 17, 21, 0.78);
    color: #fff;
    opacity: 0;
    transition:
      opacity 0.15s ease,
      background 0.15s ease;
    backdrop-filter: blur(4px);
    z-index: 2;
  }
  .cell.ranked .remove {
    left: auto;
    right: 6px;
  }
  .cell:hover .remove,
  .remove:focus-visible {
    opacity: 1;
  }
  .remove:hover {
    background: var(--danger);
    color: #2b0b0b;
  }
  .empty {
    display: flex;
    flex-direction: column;
    align-items: center;
    text-align: center;
    padding: 2.4rem 1.25rem;
  }
</style>
