<script lang="ts">
  import { push, router } from "svelte-spa-router";
  import { api, errorMessage, type SearchHit } from "$lib/api";
  import { fmtNumber, kindLabel, trimmed } from "$lib/format";
  import { toast, toastError } from "$lib/toast.svelte";
  import Icon from "$components/Icon.svelte";
  import Poster from "$components/Poster.svelte";

  const kinds = [
    { id: "all", label: "All" },
    { id: "movie", label: "Movie" },
    { id: "tv", label: "TV" },
    { id: "anime", label: "Anime" },
    { id: "manga", label: "Manga" },
    { id: "book", label: "Book" },
    { id: "game", label: "Game" },
  ];

  const qs = $derived(router.querystring ?? "");
  const params = $derived(new URLSearchParams(qs));
  const query = $derived(params.get("q") ?? "");
  const kind = $derived(params.get("kind") ?? "all");
  const manualOpen = $derived(params.get("manual") === "1");

  let qInput = $state("");
  let lastQuery = "";
  $effect(() => {
    if (query !== lastQuery) {
      lastQuery = query;
      qInput = query;
    }
  });

  let hits = $state<SearchHit[]>([]);
  let loading = $state(false);
  let searched = $state(false);
  let error = $state<string | null>(null);
  let addingId = $state<string | null>(null);
  let runId = 0;

  $effect(() => {
    const q = query;
    const k = kind;
    const id = ++runId;
    if (!q.trim()) {
      hits = [];
      searched = false;
      loading = false;
      error = null;
      return;
    }
    loading = true;
    error = null;
    searched = true;
    api
      .search(q, k)
      .then((res) => {
        if (id === runId) hits = res;
      })
      .catch((e) => {
        if (id === runId) {
          error = errorMessage(e);
          hits = [];
        }
      })
      .finally(() => {
        if (id === runId) loading = false;
      });
  });

  function navigate(opts: { q?: string; k?: string; manual?: boolean }) {
    const p = new URLSearchParams();
    const q = opts.q ?? query;
    const k = opts.k ?? kind;
    if (q.trim()) p.set("q", q.trim());
    if (k !== "all") p.set("kind", k);
    if (opts.manual ?? manualOpen) p.set("manual", "1");
    const s = p.toString();
    push(s ? `/search?${s}` : "/search");
  }

  function submit() {
    navigate({ q: qInput });
  }

  function setKind(k: string) {
    navigate({ k, q: qInput });
  }

  async function add(hit: SearchHit) {
    if (addingId) return;
    addingId = hit.mediaId;
    try {
      await api.addMedia(hit.mediaId);
      hits = hits.map((h) => (h.mediaId === hit.mediaId ? { ...h, inLibrary: true } : h));
      toast(`Added “${hit.title}” to your library`, "success");
    } catch (e) {
      toastError(e);
    } finally {
      addingId = null;
    }
  }

  function open(hit: SearchHit) {
    push(`/media/${encodeURIComponent(hit.mediaId)}`);
  }

  // --- manual add -----------------------------------------------------------
  let mTitle = $state("");
  let mKind = $state("book");
  let mYear = $state("");
  let mTotal = $state("");
  let mUnit = $state("");
  let mCover = $state("");
  let mOverview = $state("");
  let mBusy = $state(false);

  const unitPlaceholder = $derived(
    mKind === "movie"
      ? "min"
      : mKind === "book"
        ? "pg"
        : mKind === "game"
          ? "h"
          : mKind === "manga" || mKind === "comic"
            ? "ch"
            : "ep",
  );

  async function submitManual() {
    if (!mTitle.trim() || mBusy) return;
    mBusy = true;
    try {
      const year = parseInt(mYear, 10);
      const total = parseInt(mTotal, 10);
      const id = await api.addCustom({
        title: mTitle.trim(),
        type: mKind,
        year: Number.isFinite(year) ? year : null,
        total: Number.isFinite(total) && total > 0 ? total : null,
        unit: mUnit.trim() || null,
        cover: mCover.trim() || null,
        overview: mOverview.trim() || null,
        genres: [],
      });
      toast("Added to your library", "success");
      push(`/media/${encodeURIComponent(id)}`);
    } catch (e) {
      toastError(e);
    } finally {
      mBusy = false;
    }
  }
</script>

<div class="fade-up">
  <h1 class="page-title">Search</h1>

  <form class="search-row" onsubmit={(e) => { e.preventDefault(); submit(); }}>
    <div class="big-search">
      <Icon name="search" size={19} class="absolute left-[15px] text-[var(--muted)] pointer-events-none" />
      <input
        class="big-input"
        type="text"
        bind:value={qInput}
        placeholder="Search titles… (movies, TV, anime, manga, books, games)"
        aria-label="Search titles"
        autocomplete="off"
        spellcheck="false"
      />
    </div>
    <button type="submit" class="btn-amber">Search</button>
  </form>

  <div class="chips-row">
    {#each kinds as k}
      <button type="button" class={kind === k.id ? "chip active" : "chip"} onclick={() => setKind(k.id)}>
        {k.label}
      </button>
    {/each}
  </div>

  {#if loading}
    <div class="state muted"><span class="spinner"></span> Searching…</div>
  {:else if error}
    <div class="panel error-panel">
      <p class="font-semibold mb-1">Search failed</p>
      <p class="muted text-sm mb-3">{error}</p>
      <div class="flex gap-2 flex-wrap">
        <button class="btn-amber" onclick={() => navigate({ q: query, k: kind })}>Try again</button>
        {#if /key|settings/i.test(error)}
          <button class="btn-ghost" onclick={() => push("/settings")}>
            <Icon name="key" size={16} /> Open Settings
          </button>
        {/if}
      </div>
    </div>
  {:else if searched && hits.length === 0}
    <div class="panel state muted">
      No results for “{query}”{kind !== "all" ? ` in ${kindLabel(kind)}` : ""}. Try another spelling or add it manually below.
    </div>
  {:else if hits.length > 0}
    <div class="result-count muted">{hits.length} result{hits.length === 1 ? "" : "s"}</div>
    <div class="results">
      {#each hits as hit (hit.mediaId)}
        <div class="result panel">
          <button type="button" class="poster-btn" onclick={() => open(hit)} aria-label={hit.title}>
            <Poster cover={hit.cover} title={hit.title} class="rounded-xl w-[60px] h-[88px]" />
          </button>
          <div class="min-w-0 flex-1">
            <button type="button" class="hit-title" onclick={() => open(hit)}>
              {hit.title}
              {#if hit.year}<span class="year">{hit.year}</span>{/if}
            </button>
            <div class="hit-badges">
              <span class="badge">{kindLabel(hit.type)}</span>
              <span class="source">{hit.source}</span>
              {#if hit.externalRating != null}
                <span class="ext">★ {fmtNumber(hit.externalRating)}</span>
              {/if}
              {#if hit.total != null}
                <span class="muted text-[12px]">{hit.total} {hit.unit ?? ""}</span>
              {/if}
            </div>
            {#if hit.overview}
              <p class="hit-overview line-clamp-2">{trimmed(hit.overview, 240)}</p>
            {/if}
          </div>
          <div class="hit-action">
            {#if hit.inLibrary}
              <button type="button" class="btn-ghost in-lib" onclick={() => open(hit)}>
                <Icon name="check" size={16} /> In library
              </button>
            {:else}
              <button type="button" class="btn-amber" disabled={addingId === hit.mediaId} onclick={() => add(hit)}>
                <Icon name="plus" size={16} />
                {addingId === hit.mediaId ? "Adding…" : "Add"}
              </button>
            {/if}
          </div>
        </div>
      {/each}
    </div>
  {:else}
    <div class="search-hint">
      <div class="hint-grid">
        <div class="panel hint">
          <h3>Movies &amp; TV</h3>
          <p>Powered by TMDB. Add a free TMDB API key in Settings.</p>
        </div>
        <div class="panel hint">
          <h3>Anime &amp; Manga</h3>
          <p>Powered by AniList — works out of the box, no key needed.</p>
        </div>
        <div class="panel hint">
          <h3>Books</h3>
          <p>Powered by Google Books — works out of the box.</p>
        </div>
        <div class="panel hint">
          <h3>Games</h3>
          <p>Powered by RAWG. Add a free RAWG API key in Settings.</p>
        </div>
      </div>
    </div>
  {/if}

  <div class="manual">
    <button type="button" class="manual-toggle" onclick={() => navigate({ manual: !manualOpen })}>
      <Icon name={manualOpen ? "chevron-down" : "chevron-right"} size={16} />
      Can’t find it? Add a title manually
    </button>
    {#if manualOpen}
      <form class="panel manual-form fade-up" onsubmit={(e) => { e.preventDefault(); submitManual(); }}>
        <div class="grid grid-cols-1 sm:grid-cols-2 gap-3">
          <label class="field sm:col-span-2">
            <span>Title *</span>
            <input class="input-dark" bind:value={mTitle} placeholder="e.g. A custom box set" autocomplete="off" />
          </label>
          <label class="field">
            <span>Type</span>
            <select class="input-dark" bind:value={mKind}>
              <option value="movie">Movie</option>
              <option value="tv">TV</option>
              <option value="anime">Anime</option>
              <option value="manga">Manga</option>
              <option value="book">Book</option>
              <option value="game">Game</option>
              <option value="comic">Comic</option>
            </select>
          </label>
          <label class="field">
            <span>Year</span>
            <input class="input-dark" type="number" bind:value={mYear} placeholder="2024" />
          </label>
          <label class="field">
            <span>Total {mUnit.trim() || unitPlaceholder}</span>
            <input class="input-dark" type="number" bind:value={mTotal} placeholder="optional" />
          </label>
          <label class="field">
            <span>Unit</span>
            <input class="input-dark" bind:value={mUnit} placeholder={unitPlaceholder} />
          </label>
          <label class="field sm:col-span-2">
            <span>Cover URL</span>
            <input class="input-dark" bind:value={mCover} placeholder="https://…" />
          </label>
          <label class="field sm:col-span-2">
            <span>Description</span>
            <textarea class="input-dark" rows="3" bind:value={mOverview} placeholder="Optional"></textarea>
          </label>
        </div>
        <div class="flex justify-end mt-4">
          <button type="submit" class="btn-amber" disabled={mBusy || !mTitle.trim()}>
            {mBusy ? "Adding…" : "Add to library"}
          </button>
        </div>
      </form>
    {/if}
  </div>
</div>

<style>
  .page-title {
    font-size: 28px;
    font-weight: 800;
    letter-spacing: -0.02em;
    margin: 0 0 1rem;
  }
  .search-row {
    display: flex;
    gap: 0.6rem;
    align-items: stretch;
  }
  .big-search {
    position: relative;
    flex: 1;
    display: flex;
    align-items: center;
  }
  .big-input {
    width: 100%;
    height: 48px;
    padding: 0 1rem 0 2.75rem;
    border-radius: 14px;
    background: var(--panel);
    border: 1px solid rgba(255, 255, 255, 0.06);
    color: var(--text);
    font-size: 15px;
    outline: none;
    transition: border-color 0.15s ease;
  }
  .big-input::placeholder {
    color: var(--dim);
  }
  .big-input:focus {
    border-color: rgba(245, 165, 36, 0.55);
  }
  .chips-row {
    display: flex;
    gap: 0.5rem;
    flex-wrap: wrap;
    margin-top: 0.9rem;
  }
  .state {
    display: flex;
    align-items: center;
    gap: 0.6rem;
    padding: 1.4rem 1.2rem;
    margin-top: 1.1rem;
    background: var(--panel);
    border-radius: var(--radius-lg);
    font-size: 14px;
  }
  .spinner {
    width: 15px;
    height: 15px;
    border-radius: 999px;
    border: 2px solid #333a45;
    border-top-color: var(--accent);
    animation: spin 0.8s linear infinite;
  }
  .error-panel {
    margin-top: 1.1rem;
    padding: 1.1rem 1.2rem;
    border: 1px solid rgba(248, 113, 113, 0.2);
  }
  .result-count {
    font-size: 13px;
    margin: 1.1rem 0 0.55rem;
  }
  .results {
    display: flex;
    flex-direction: column;
    gap: 0.6rem;
  }
  .result {
    display: flex;
    gap: 0.95rem;
    padding: 0.8rem;
    align-items: center;
  }
  .poster-btn {
    background: transparent;
    border: 0;
    padding: 0;
    flex-shrink: 0;
    border-radius: 12px;
  }
  .hit-title {
    background: transparent;
    border: 0;
    padding: 0;
    color: var(--text);
    font-size: 16px;
    font-weight: 700;
    text-align: left;
    line-height: 1.25;
  }
  .hit-title:hover {
    color: var(--accent-soft);
  }
  .year {
    color: var(--muted);
    font-weight: 500;
    font-size: 13px;
    margin-left: 0.4rem;
  }
  .hit-badges {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.5rem;
    margin-top: 0.35rem;
    font-size: 12px;
  }
  .badge {
    background: var(--chip);
    color: #d5dae2;
    border-radius: 999px;
    padding: 0.12rem 0.55rem;
    font-weight: 600;
  }
  .source {
    color: var(--dim);
    text-transform: capitalize;
  }
  .ext {
    color: var(--accent);
    font-weight: 700;
  }
  .hit-overview {
    color: var(--muted);
    font-size: 13px;
    line-height: 1.45;
    margin: 0.45rem 0 0;
  }
  .hit-action {
    flex-shrink: 0;
  }
  .hit-action .btn-amber,
  .hit-action .btn-ghost {
    padding: 0.55rem 0.9rem;
    font-size: 13.5px;
  }
  .in-lib {
    color: #7dd3c0;
    background: rgba(55, 179, 154, 0.12);
  }
  .hint-grid {
    display: grid;
    gap: 0.7rem;
    grid-template-columns: repeat(1, minmax(0, 1fr));
    margin-top: 1.4rem;
  }
  @media (min-width: 640px) {
    .hint-grid {
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }
  }
  .hint {
    padding: 1rem 1.1rem;
  }
  .hint h3 {
    font-size: 14px;
    font-weight: 700;
    margin: 0 0 0.25rem;
  }
  .hint p {
    font-size: 13px;
    color: var(--muted);
    margin: 0;
    line-height: 1.45;
  }
  .manual {
    margin-top: 1.8rem;
  }
  .manual-toggle {
    display: inline-flex;
    align-items: center;
    gap: 0.4rem;
    background: transparent;
    border: 0;
    color: var(--muted);
    font-size: 13.5px;
    font-weight: 600;
    padding: 0.25rem 0;
  }
  .manual-toggle:hover {
    color: var(--text);
  }
  .manual-form {
    margin-top: 0.7rem;
    padding: 1.1rem;
  }
  .field {
    display: flex;
    flex-direction: column;
    gap: 0.3rem;
    font-size: 12.5px;
    color: var(--muted);
    font-weight: 600;
  }
  .field .input-dark {
    font-size: 14px;
  }
  @media (max-width: 639px) {
    .result {
      flex-wrap: wrap;
      align-items: flex-start;
    }
    .hit-action {
      width: 100%;
      display: flex;
      justify-content: flex-end;
    }
  }
</style>
