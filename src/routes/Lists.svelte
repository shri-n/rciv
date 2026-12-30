<script lang="ts">
  import { push } from "svelte-spa-router";
  import { api, errorMessage, type ListSummary } from "$lib/api";
  import { fmtDate } from "$lib/format";
  import { toast, toastError } from "$lib/toast.svelte";
  import Icon from "$components/Icon.svelte";

  let lists = $state<ListSummary[]>([]);
  let loading = $state(true);
  let error = $state<string | null>(null);
  let showForm = $state(false);
  let name = $state("");
  let description = $state("");
  let ranked = $state(false);
  let pinned = $state(false);
  let query = $state("");
  let busy = $state(false);
  let pinBusy = $state<string | null>(null);
  let confirmDelete = $state<string | null>(null);

  const filtered = $derived.by(() => {
    const q = query.trim().toLowerCase();
    if (!q) return lists;
    return lists.filter(
      (l) => l.name.toLowerCase().includes(q) || (l.description ?? "").toLowerCase().includes(q),
    );
  });

  async function load() {
    try {
      lists = await api.lists();
      error = null;
    } catch (e) {
      error = errorMessage(e);
    } finally {
      loading = false;
    }
  }

  $effect(() => {
    void load();
  });

  async function create() {
    if (!name.trim() || busy) return;
    busy = true;
    try {
      const list = await api.createList(name.trim(), description.trim() || null, ranked, pinned);
      toast("List created", "success");
      push(`/lists/${encodeURIComponent(list.id)}`);
    } catch (e) {
      toastError(e);
    } finally {
      busy = false;
    }
  }

  async function togglePin(l: ListSummary) {
    if (pinBusy) return;
    pinBusy = l.id;
    try {
      await api.setListPinned(l.id, !l.pinned);
      toast(l.pinned ? "List unpinned" : "List pinned", "success");
      await load();
    } catch (e) {
      toastError(e);
    } finally {
      pinBusy = null;
    }
  }

  async function remove(id: string) {
    try {
      await api.deleteList(id);
      confirmDelete = null;
      toast("List deleted", "success");
      await load();
    } catch (e) {
      toastError(e);
    }
  }

  function open(l: ListSummary) {
    push(`/lists/${encodeURIComponent(l.id)}`);
  }
</script>

<div class="fade-up">
  <div class="head">
    <h1 class="page-title">Lists</h1>
    <button type="button" class="btn-amber" onclick={() => (showForm = !showForm)}>
      <Icon name={showForm ? "x" : "plus"} size={17} /> {showForm ? "Cancel" : "New list"}
    </button>
  </div>

  {#if showForm}
    <form class="panel new-form fade-up" onsubmit={(e) => { e.preventDefault(); create(); }}>
      <div class="grid grid-cols-1 sm:grid-cols-2 gap-3">
        <label class="field">
          <span>Name *</span>
          <input class="input-dark" bind:value={name} placeholder="e.g. Comfort watches" autocomplete="off" />
        </label>
        <label class="field">
          <span>Description</span>
          <input class="input-dark" bind:value={description} placeholder="Optional" autocomplete="off" />
        </label>
      </div>
      <div class="form-foot">
        <div class="checks">
          <label class="ranked-check">
            <input type="checkbox" bind:checked={ranked} />
            <span>Ranked list</span>
          </label>
          <label class="ranked-check">
            <input type="checkbox" bind:checked={pinned} />
            <span>Pin to top</span>
          </label>
        </div>
        <button type="submit" class="btn-amber" disabled={busy || !name.trim()}>
          {busy ? "Creating…" : "Create list"}
        </button>
      </div>
    </form>
  {/if}

  {#if error}
    <div class="panel p-5 mt-4 text-center text-[var(--danger)]">{error}</div>
  {:else if loading}
    <div class="muted text-center py-10">Loading lists…</div>
  {:else if lists.length === 0}
    <div class="panel empty mt-4">
      <div class="empty-icon"><Icon name="lists" size={26} /></div>
      <p class="font-semibold text-lg">No lists yet</p>
      <p class="muted text-sm mt-1">Group favourites, ranked rankings, watchlists — anything.</p>
      <button class="btn-amber mt-4" onclick={() => (showForm = true)}>
        <Icon name="plus" size={17} /> New list
      </button>
    </div>
  {:else}
    <div class="search-row">
      <div class="search-box">
        <Icon name="search" size={15} />
        <input
          class="input-dark"
          type="search"
          bind:value={query}
          placeholder="Search lists…"
          aria-label="Search lists"
          autocomplete="off"
        />
      </div>
      {#if query.trim()}
        <span class="muted text-xs">{filtered.length} of {lists.length} lists</span>
      {/if}
    </div>
    {#if filtered.length === 0}
      <div class="panel empty mt-4">
        <p class="font-semibold">No matching lists</p>
        <p class="muted text-sm mt-1">Try a different name or description.</p>
      </div>
    {:else}
      <div class="list-grid">
        {#each filtered as l (l.id)}
          <div class={l.pinned ? "panel list-card pinned" : "panel list-card"}>
            <button type="button" class="list-main" onclick={() => open(l)}>
              <div class="flex items-center gap-2 flex-wrap">
                <h3 class="list-name">{l.name}</h3>
                {#if l.ranked}<span class="ranked-pill">Ranked</span>{/if}
                {#if l.pinned}<span class="pinned-pill">Pinned</span>{/if}
              </div>
              {#if l.description}<p class="list-desc line-clamp-2">{l.description}</p>{/if}
              <div class="list-meta muted">
                <span>{l.count} item{l.count === 1 ? "" : "s"}</span>
                <span>·</span>
                <span>Updated {fmtDate(l.updatedAt, { month: "short", day: "numeric" })}</span>
              </div>
            </button>
            <div class="list-actions">
              {#if confirmDelete === l.id}
                <span class="text-xs muted">Delete?</span>
                <button type="button" class="mini danger" onclick={() => remove(l.id)}>Yes</button>
                <button type="button" class="mini" onclick={() => (confirmDelete = null)}>No</button>
              {:else}
                <button
                  type="button"
                  class={l.pinned ? "icon-btn pin active" : "icon-btn pin"}
                  aria-label={l.pinned ? `Unpin ${l.name}` : `Pin ${l.name}`}
                  title={l.pinned ? "Unpin from top" : "Pin to top"}
                  disabled={pinBusy === l.id}
                  onclick={() => togglePin(l)}
                >
                  <Icon name="bookmark" size={16} />
                </button>
                <button type="button" class="icon-btn" aria-label="Delete list" onclick={() => (confirmDelete = l.id)}>
                  <Icon name="trash" size={16} />
                </button>
              {/if}
            </div>
          </div>
        {/each}
      </div>
    {/if}
  {/if}
</div>

<style>
  .head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 1rem;
  }
  .page-title {
    font-size: 24.5px;
    font-weight: 800;
    letter-spacing: -0.02em;
    margin: 0;
  }
  .new-form {
    margin-top: 1rem;
    padding: 1.1rem;
  }
  .field {
    display: flex;
    flex-direction: column;
    gap: 0.3rem;
    font-size: 11px;
    color: var(--muted);
    font-weight: 600;
  }
  .field .input-dark {
    font-size: 12.5px;
  }
  .form-foot {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 1rem;
    margin-top: 0.9rem;
    flex-wrap: wrap;
  }
  .checks {
    display: flex;
    align-items: center;
    gap: 1rem;
    flex-wrap: wrap;
  }
  .ranked-check {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    font-size: 12px;
    color: #d5dae2;
    cursor: pointer;
  }
  .ranked-check input {
    accent-color: var(--accent);
    width: 16px;
    height: 16px;
  }
  .search-row {
    display: flex;
    align-items: center;
    gap: 0.75rem;
    margin-top: 1.1rem;
  }
  .search-box {
    position: relative;
    flex: 1;
    max-width: 420px;
  }
  .search-box :global(svg) {
    position: absolute;
    left: 0.75rem;
    top: 50%;
    transform: translateY(-50%);
    color: var(--muted);
    pointer-events: none;
  }
  .search-box .input-dark {
    padding: 0.55rem 0.8rem 0.55rem 2.2rem;
    font-size: 12.5px;
    background-color: var(--panel-2);
    border-color: transparent;
  }
  .list-grid {
    display: grid;
    grid-template-columns: 1fr;
    gap: 0.75rem;
    margin-top: 1.2rem;
  }
  @media (min-width: 820px) {
    .list-grid {
      grid-template-columns: 1fr 1fr;
    }
  }
  .list-card {
    display: flex;
    align-items: flex-start;
    gap: 0.5rem;
    padding: 0.4rem 0.5rem 0.4rem 0.25rem;
    transition: background 0.15s ease;
  }
  .list-card:hover {
    background: var(--panel-2);
  }
  .list-card.pinned {
    border-color: rgba(var(--accent-rgb), 0.28);
  }
  .list-main {
    flex: 1;
    min-width: 0;
    text-align: left;
    background: transparent;
    border: 0;
    padding: 0.75rem 0.85rem;
    color: inherit;
  }
  .list-name {
    font-size: 14.5px;
    font-weight: 700;
    margin: 0;
  }
  .ranked-pill {
    font-size: 10px;
    font-weight: 700;
    color: var(--accent);
    background: rgba(var(--accent-rgb), 0.13);
    border-radius: 999px;
    padding: 0.12rem 0.5rem;
  }
  .pinned-pill {
    font-size: 10px;
    font-weight: 700;
    color: var(--teal);
    background: rgba(var(--teal-rgb), 0.14);
    border-radius: 999px;
    padding: 0.12rem 0.5rem;
  }
  .list-desc {
    color: var(--muted);
    font-size: 12px;
    margin: 0.4rem 0 0;
    line-height: 1.45;
  }
  .list-meta {
    display: flex;
    gap: 0.4rem;
    font-size: 11px;
    margin-top: 0.55rem;
  }
  .list-actions {
    display: flex;
    align-items: center;
    gap: 0.25rem;
    padding-top: 0.55rem;
    flex-shrink: 0;
  }
  .icon-btn {
    background: transparent;
    border: 0;
    color: var(--dim);
    padding: 0.4rem;
    border-radius: 8px;
  }
  .icon-btn:hover {
    color: var(--danger);
    background: rgba(248, 113, 113, 0.1);
  }
  .icon-btn.pin:hover {
    color: var(--accent-soft);
    background: rgba(var(--accent-rgb), 0.12);
  }
  .icon-btn.pin.active {
    color: var(--teal);
    background: rgba(var(--teal-rgb), 0.12);
  }
  .icon-btn:disabled {
    opacity: 0.5;
  }
  .mini {
    background: var(--chip);
    border: 0;
    border-radius: 8px;
    padding: 0.25rem 0.55rem;
    font-size: 10.5px;
    color: var(--text);
  }
  .mini.danger {
    background: var(--danger);
    color: #2b0b0b;
    font-weight: 700;
  }
  .empty {
    display: flex;
    flex-direction: column;
    align-items: center;
    text-align: center;
    padding: 2.6rem 1.25rem;
  }
  .empty-icon {
    width: 58px;
    height: 58px;
    border-radius: 18px;
    display: grid;
    place-items: center;
    background: rgba(var(--accent-rgb), 0.12);
    color: var(--accent);
    margin-bottom: 0.9rem;
  }
</style>
