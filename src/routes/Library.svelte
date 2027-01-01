<script lang="ts">
  import { push, router } from "svelte-spa-router";
  import { api, errorMessage, type Card, type LibraryFilter } from "$lib/api";
  import { tagKindLabel } from "$lib/format";
  import { toastError } from "$lib/toast.svelte";
  import { libraryState } from "$lib/libraryState.svelte";
  import {
    currentListScrollTop,
    rememberListPosition,
    restoreListScroll,
    takeListPosition,
  } from "$lib/listScroll";
  import Icon from "$components/Icon.svelte";
  import MediaCard from "$components/MediaCard.svelte";
  import SearchableSelect from "$components/SearchableSelect.svelte";

  const kinds = [
    { id: "all", label: "All types" },
    { id: "movie", label: "Movies" },
    { id: "tv", label: "TV Shows" },
    { id: "anime", label: "Anime" },
    { id: "manga", label: "Manga" },
    { id: "book", label: "Books" },
    { id: "game", label: "Games" },
    { id: "collection", label: "Collections" },
  ];
  const statuses = [
    { id: "any", label: "Status: Any" },
    { id: "active", label: "Active" },
    { id: "planned", label: "Planned" },
    { id: "paused", label: "Paused" },
    { id: "completed", label: "Finished" },
    { id: "dropped", label: "Dropped" },
  ];
  const sorts = [
    { id: "recent", label: "Recently updated" },
    { id: "finished", label: "Date finished" },
    { id: "added", label: "Date added" },
    { id: "title", label: "Title A–Z" },
    { id: "rating", label: "Rating" },
    { id: "year", label: "Year" },
    { id: "progress", label: "Progress" },
  ];

  let kind = $state(libraryState.kind);
  let status = $state(libraryState.status);
  let sort = $state(libraryState.sort);
  let view = $state<"grid" | "list">(libraryState.view);
  let favOnly = $state(libraryState.favOnly);
  let q = $state(libraryState.q);
  let collectionId = $state(libraryState.collectionId ?? "");
  let metaTag = $state<string | null>(libraryState.metaTag);
  let metaTagKind = $state<string | null>(libraryState.metaTagKind);
  let personalTag = $state(libraryState.personalTag ?? "");
  let lastQuery = "";
  let lastPersonalTag: string | null = null;

  let collectionOptions = $state<{ value: string; label: string; hint?: string }[]>([
    { value: "", label: "All collections" },
  ]);
  let personalTagOptions = $state<{ value: string; label: string }[]>([
    { value: "", label: "All personal tags" },
  ]);

  let rootEl = $state<HTMLElement | null>(null);

  $effect(() => {
    libraryState.kind = kind;
    libraryState.status = status;
    libraryState.sort = sort;
    libraryState.view = view;
    libraryState.favOnly = favOnly;
    libraryState.q = q;
    libraryState.collectionId = collectionId || null;
    libraryState.metaTag = metaTag;
    libraryState.metaTagKind = metaTagKind;
    libraryState.personalTag = personalTag || null;
  });

  $effect(() => {
    let cancelled = false;
    api
      .listCollections(null)
      .then((cols) => {
        if (cancelled) return;
        collectionOptions = [
          { value: "", label: "All collections" },
          ...cols.map((c) => ({
            value: c.id,
            label: c.name,
            hint: `${c.done}/${c.total}`,
          })),
        ];
      })
      .catch(() => {});
    api
      .listPersonalTags()
      .then((tags) => {
        if (cancelled) return;
        personalTagOptions = [
          { value: "", label: "All personal tags" },
          ...tags.map((t) => ({ value: t, label: t })),
        ];
      })
      .catch(() => {});
    return () => {
      cancelled = true;
    };
  });

  const PAGE_SIZE = 60;
  let cards = $state<Card[]>([]);
  let total = $state(0);
  let loading = $state(true);
  let loadingMore = $state(false);
  let error = $state<string | null>(null);
  let loadEpoch = 0;

  const hasFilters = $derived(
    kind !== "all" ||
      status !== "any" ||
      favOnly ||
      q.trim() !== "" ||
      !!collectionId ||
      !!metaTag ||
      !!personalTag,
  );

  $effect(() => {
    const qs = router.querystring ?? "";
    if (qs === lastQuery) return;
    lastQuery = qs;
    if (!qs) return;
    const params = new URLSearchParams(qs);
    const nextTag = params.get("tag");
    const nextKind = params.get("tagKind");
    const nextPersonal = params.get("personalTag");
    metaTag = nextTag;
    metaTagKind = nextTag && nextKind ? nextKind : null;
    personalTag = nextPersonal ?? "";
    if (nextTag || nextPersonal) {
      kind = "all";
      status = "any";
      favOnly = false;
      q = "";
    }
  });

  $effect(() => {
    const value = personalTag;
    if (value === lastPersonalTag) return;
    lastPersonalTag = value;
    // Drop the one-shot ?personalTag=... URL once the select takes over.
    if (router.querystring) push("/library");
  });

  function currentFilter(): LibraryFilter {
    return {
      kind: kind === "all" ? null : kind,
      status: status === "any" ? null : status,
      favorite: favOnly ? true : null,
      q: q.trim() || null,
      sort,
      list: null,
      collectionId: collectionId || null,
      tag: personalTag || null,
      metaTag,
      metaTagKind,
    };
  }

  function filterSignature(): string {
    return JSON.stringify({ ...currentFilter(), view });
  }

  const initialRestore = takeListPosition("library", filterSignature());
  let restoreHandled = false;

  function rememberOpen(card: Card) {
    rememberListPosition({
      route: "library",
      filterSig: filterSignature(),
      itemId: card.id,
      scrollTop: currentListScrollTop(),
      count: cards.length,
    });
  }

  $effect(() => {
    const f = currentFilter();
    const sig = filterSignature();
    let restore = null;
    if (!restoreHandled && initialRestore && initialRestore.filterSig === sig) {
      restore = initialRestore;
    }
    restoreHandled = true;
    const limit = restore ? Math.max(PAGE_SIZE, restore.count) : PAGE_SIZE;
    const epoch = ++loadEpoch;
    let cancelled = false;
    loading = true;
    loadingMore = false;
    api
      .libraryPage(f, limit, 0)
      .then((res) => {
        if (cancelled || epoch !== loadEpoch) return;
        cards = res.items;
        total = res.total;
        error = null;
        if (restore) void restoreListScroll(rootEl, "data-media-id", restore);
      })
      .catch((e) => {
        if (cancelled || epoch !== loadEpoch) return;
        error = errorMessage(e);
      })
      .finally(() => {
        if (!cancelled && epoch === loadEpoch) loading = false;
      });
    return () => {
      cancelled = true;
    };
  });

  async function loadMore() {
    if (loading || loadingMore || cards.length >= total) return;
    const epoch = loadEpoch;
    loadingMore = true;
    try {
      const res = await api.libraryPage(currentFilter(), PAGE_SIZE, cards.length);
      if (epoch !== loadEpoch) return;
      cards = [...cards, ...res.items];
      total = res.total;
    } catch (e) {
      if (epoch === loadEpoch) toastError(e);
    } finally {
      if (epoch === loadEpoch) loadingMore = false;
    }
  }

  function clearFilters() {
    kind = "all";
    status = "any";
    favOnly = false;
    q = "";
    collectionId = "";
    metaTag = null;
    metaTagKind = null;
    personalTag = "";
    if (router.querystring) push("/library");
  }

  function clearTag() {
    metaTag = null;
    metaTagKind = null;
    if (router.querystring) push("/library");
  }
</script>

<div class="fade-up" bind:this={rootEl}>
  <div class="lib-head">
    <div class="flex items-baseline gap-3">
      <h1 class="page-title">Library</h1>
      <span class="count muted">{total} item{total === 1 ? "" : "s"}</span>
    </div>
    <div class="view-toggle">
      <button type="button" class={view === "grid" ? "vt-btn active" : "vt-btn"} onclick={() => (view = "grid")} title="Grid view">
        <Icon name="grid" size={16} /> <span class="hidden sm:inline">Grid</span>
      </button>
      <button type="button" class={view === "list" ? "vt-btn active" : "vt-btn"} onclick={() => (view = "list")} title="List view">
        <Icon name="listview" size={16} /> <span class="hidden sm:inline">List</span>
      </button>
    </div>
  </div>

  <div class="lib-controls">
    <div class="toolbar">
      <select class="input-dark tool-select" bind:value={kind} aria-label="Filter by type">
        {#each kinds as k}
          <option value={k.id}>{k.label}</option>
        {/each}
      </select>
      <button type="button" class={favOnly ? "chip fav-chip active" : "chip fav-chip"} onclick={() => (favOnly = !favOnly)} title="Favorites only">
        <span class="heart">♥</span> Favorites
      </button>
      <select class="input-dark tool-select" bind:value={status} aria-label="Filter by status">
        {#each statuses as s}
          <option value={s.id}>{s.label}</option>
        {/each}
      </select>
      <SearchableSelect
        bind:value={collectionId}
        options={collectionOptions}
        placeholder="All collections"
        ariaLabel="Filter by collection"
        class="lib-tool-search"
      />
      <SearchableSelect
        bind:value={personalTag}
        options={personalTagOptions}
        placeholder="All personal tags"
        ariaLabel="Filter by personal tag"
        class="lib-tool-search"
      />
      <select class="input-dark tool-select" bind:value={sort} aria-label="Sort by">
        {#each sorts as s}
          <option value={s.id}>Sort: {s.label}</option>
        {/each}
      </select>
      <div class="lib-search">
        <span class="search-ico"><Icon name="search" size={15} /></span>
        <input
          class="input-dark search-input"
          type="search"
          bind:value={q}
          placeholder="Search library…"
          aria-label="Search library"
          autocomplete="off"
        />
      </div>
    </div>
    {#if metaTag}
      <div class="tag-filter-bar">
        <span class="muted text-xs">{metaTagKind ? tagKindLabel(metaTagKind) : "Imported tag"}</span>
        <span class="chip active">{metaTag}</span>
        <button type="button" class="chip" onclick={clearTag}>Clear tag</button>
      </div>
    {/if}
  </div>

  {#if error}
    <div class="panel p-5 mt-4 text-center">
      <p class="text-[var(--danger)] mb-2">{error}</p>
      <p class="muted text-sm">The library could not be loaded.</p>
    </div>
  {:else if !loading && cards.length === 0}
    {#if hasFilters}
      <div class="panel empty-state mt-5">
        <p class="font-semibold">No items match these filters</p>
        <p class="muted text-sm mt-1">Try a different type or clear the filters.</p>
        <button class="btn-ghost mt-4" onclick={clearFilters}>Clear filters</button>
      </div>
    {:else}
      <div class="panel empty-state mt-5">
        <p class="font-semibold">Your library is empty</p>
        <p class="muted text-sm mt-1">Search TMDB, AniList, Google Books or RAWG to add your first title.</p>
        <button class="btn-amber mt-4" onclick={() => push("/search")}>
          <Icon name="search" size={17} /> Search titles
        </button>
      </div>
    {/if}
  {:else}
    <div class={["items-area", view, loading && cards.length > 0 ? "dim" : ""].join(" ")}>
      {#each cards as card (card.id)}
        <MediaCard {card} layout={view} onopen={rememberOpen} />
      {/each}
    </div>
    {#if cards.length < total}
      <div class="load-more-wrap">
        <button type="button" class="btn-ghost load-more-btn" onclick={loadMore} disabled={loadingMore || loading}>
          {loadingMore ? "Loading…" : `Load more (${cards.length} of ${total})`}
        </button>
      </div>
    {/if}
  {/if}
</div>

<style>
  .page-title {
    font-size: 24.5px;
    font-weight: 800;
    letter-spacing: -0.02em;
    margin: 0;
  }
  .lib-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 1rem;
    flex-wrap: wrap;
  }
  .lib-controls {
    margin-top: 0.9rem;
  }
  .tag-filter-bar {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 0.5rem;
    margin-top: 0.65rem;
  }
  .count {
    font-size: 12.5px;
  }
  .view-toggle {
    display: inline-flex;
    background: var(--chip);
    border-radius: 999px;
    padding: 3px;
    gap: 2px;
  }
  .vt-btn {
    display: inline-flex;
    align-items: center;
    gap: 0.35rem;
    background: transparent;
    border: 0;
    color: var(--muted);
    font-size: 11.5px;
    font-weight: 600;
    border-radius: 999px;
    padding: 0.38rem 0.8rem;
  }
  .vt-btn.active {
    background: var(--accent);
    color: var(--on-accent);
  }
  .toolbar {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem;
    align-items: center;
  }
  .fav-chip .heart {
    color: var(--accent);
  }
  .fav-chip.active .heart {
    color: var(--on-accent);
  }
  .tool-select {
    width: auto;
    max-width: 100%;
    min-width: 0;
    height: 38px;
    padding-top: 0;
    padding-bottom: 0;
    padding-left: 0.85rem;
    font-size: 12px;
    background-color: var(--chip);
    border-color: transparent;
  }
  .fade-up :global(.searchable-select.lib-tool-search) {
    flex: 0 1 170px;
    width: 170px;
    min-width: 120px;
  }
  .fade-up :global(.searchable-select.lib-tool-search .field input) {
    height: 38px;
    padding-top: 0;
    padding-bottom: 0;
    font-size: 12px;
    background-color: var(--chip);
    border-color: transparent;
  }
  .lib-search {
    position: relative;
    display: flex;
    align-items: center;
    margin-left: auto;
    min-width: 0;
  }
  .search-ico {
    position: absolute;
    left: 0.75rem;
    display: inline-flex;
    align-items: center;
    color: var(--muted);
    pointer-events: none;
  }
  .search-input {
    width: 210px;
    max-width: 100%;
    height: 38px;
    padding: 0 0.8rem 0 2.1rem;
    font-size: 12px;
    background-color: var(--chip);
    border-color: transparent;
  }
  .items-area {
    margin-top: 1.15rem;
  }
  .items-area.grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(176px, 1fr));
    align-items: start;
    row-gap: 18px;
    column-gap: 0.55rem;
  }
  @media (max-width: 520px) {
    .items-area.grid {
      grid-template-columns: repeat(auto-fill, minmax(146px, 1fr));
      row-gap: 14px;
      column-gap: 0.45rem;
    }
  }
  .items-area.list {
    display: flex;
    flex-direction: column;
    gap: 0.55rem;
  }
  .items-area.dim {
    opacity: 0.65;
    transition: opacity 0.15s ease;
  }
  .load-more-wrap {
    display: flex;
    justify-content: center;
    margin-top: 1.4rem;
    padding-bottom: 0.4rem;
  }
  .load-more-btn {
    min-width: 190px;
    justify-content: center;
  }
  .empty-state {
    display: flex;
    flex-direction: column;
    align-items: center;
    text-align: center;
    padding: 2.4rem 1.25rem;
  }
  @media (max-width: 639px) {
    .toolbar {
      display: grid;
      grid-template-columns: repeat(2, minmax(0, 1fr));
      gap: 0.5rem;
    }
    .tool-select {
      width: 100%;
    }
    .fade-up :global(.searchable-select.lib-tool-search) {
      flex: 1 1 auto;
      width: 100%;
    }
    .fav-chip {
      height: 38px;
      justify-content: center;
      padding-top: 0;
      padding-bottom: 0;
      font-size: 12px;
    }
    .lib-search {
      grid-column: 1 / -1;
      margin-left: 0;
      width: 100%;
    }
    .search-input {
      width: 100%;
    }
  }
</style>
