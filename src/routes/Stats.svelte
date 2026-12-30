<script lang="ts">
  import { api, errorMessage, type StatsView } from "$lib/api";
  import { fmtNumber, kindLabel } from "$lib/format";
  import { toast, toastError } from "$lib/toast.svelte";

  const singular: Record<string, string> = {
    movie: "movie",
    tv: "show",
    anime: "anime",
    manga: "manga",
    book: "book",
    game: "game",
    comic: "comic",
    all: "item",
  };
  function typeFact(t: { type: string; label: string; count: number }): string {
    const word = t.count === 1 ? (singular[t.type] ?? kindLabel(t.type).toLowerCase()) : t.label.toLowerCase();
    return `${t.count} ${word}`;
  }
  import Icon from "$components/Icon.svelte";
  import ProgressBar from "$components/ProgressBar.svelte";

  const periods = [
    { id: "week", label: "Week" },
    { id: "month", label: "Month" },
    { id: "year", label: "Year" },
    { id: "all", label: "All" },
    { id: "custom", label: "Custom" },
  ];

  const goalKinds = [
    { id: "all", label: "Anything" },
    { id: "movie", label: "Movies" },
    { id: "tv", label: "TV" },
    { id: "anime", label: "Anime" },
    { id: "manga", label: "Manga" },
    { id: "book", label: "Books" },
    { id: "game", label: "Games" },
  ];

  function isoDate(d: Date): string {
    return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
  }

  const today = new Date();
  const monthAgo = new Date(today.getTime() - 29 * 86_400_000);

  let period = $state("year");
  let fromStr = $state(isoDate(monthAgo));
  let toStr = $state(isoDate(today));
  let customFrom = $state<number | null>(null);
  let customTo = $state<number | null>(null);
  let reloadKey = $state(0);

  let view = $state<StatsView | null>(null);
  let loading = $state(true);
  let error = $state<string | null>(null);

  $effect(() => {
    const p = period;
    const f = customFrom;
    const t = customTo;
    void reloadKey;
    let cancelled = false;
    loading = true;
    api
      .stats(p, p === "custom" ? f : null, p === "custom" ? t : null)
      .then((res) => {
        if (cancelled) return;
        view = res;
        error = null;
      })
      .catch((e) => {
        if (cancelled) return;
        error = errorMessage(e);
      })
      .finally(() => {
        if (!cancelled) loading = false;
      });
    return () => {
      cancelled = true;
    };
  });

  function applyCustom() {
    const f = new Date(`${fromStr}T00:00:00`).getTime();
    const t = new Date(`${toStr}T23:59:59.999`).getTime();
    if (!Number.isFinite(f) || !Number.isFinite(t)) {
      toast("Pick both a start and an end date.", "error");
      return;
    }
    if (f > t) {
      toast("The start date must be before the end date.", "error");
      return;
    }
    customFrom = f;
    customTo = t;
    reloadKey++;
  }

  const maxMonth = $derived(Math.max(1, ...(view?.byMonth ?? []).map((m) => m.count)));
  const maxType = $derived(Math.max(1, ...(view?.byType ?? []).map((t) => t.count)));
  const maxRating = $derived(Math.max(1, ...(view?.ratingDistribution ?? []).map((r) => r.count)));
  const chartTitle = $derived(
    view?.bucket === "day" ? "Finished per day" : view?.bucket === "week" ? "Finished per week" : "Finished per month",
  );

  // --- goals ---------------------------------------------------------------
  let goalKind = $state("book");
  let goalTarget = $state("");
  let goalBusy = $state(false);
  const currentYear = new Date().getFullYear();

  async function saveGoal() {
    const target = parseInt(goalTarget, 10);
    if (!Number.isFinite(target) || target <= 0) {
      toast("Enter a target above 0.", "error");
      return;
    }
    goalBusy = true;
    try {
      await api.setGoal(goalKind, currentYear, target);
      goalTarget = "";
      toast("Goal saved", "success");
      reloadKey++;
    } catch (e) {
      toastError(e);
    } finally {
      goalBusy = false;
    }
  }

  async function removeGoal(id: string) {
    try {
      await api.deleteGoal(id);
      reloadKey++;
    } catch (e) {
      toastError(e);
    }
  }
</script>

<div class="fade-up">
  <div class="stats-head">
    <h1 class="page-title">Stats</h1>
    {#if view}<span class="muted text-sm">{view.rangeLabel}</span>{/if}
  </div>

  <div class="periods">
    {#each periods as p}
      <button type="button" class={period === p.id ? "chip active" : "chip"} onclick={() => (period = p.id)}>
        {p.label}
      </button>
    {/each}
  </div>

  {#if period === "custom"}
    <div class="panel custom-row fade-up">
      <label class="date-field">
        <span>From</span>
        <input class="input-dark" type="date" bind:value={fromStr} />
      </label>
      <label class="date-field">
        <span>To</span>
        <input class="input-dark" type="date" bind:value={toStr} />
      </label>
      <button type="button" class="btn-amber" onclick={applyCustom}>Apply</button>
    </div>
  {/if}

  {#if error}
    <div class="panel p-5 mt-4 text-center text-[var(--danger)]">{error}</div>
  {:else if !view}
    <div class="muted text-center py-10">Loading stats…</div>
  {:else}
    <div class={loading ? "dim" : ""}>
      <div class="stat-cards">
        <div class="panel stat-card">
          <div class="stat-num">{view.finished}</div>
          <div class="stat-label">finished</div>
        </div>
        <div class="panel stat-card">
          <div class="stat-num">{view.avgRating != null ? fmtNumber(view.avgRating, 2) : "—"}</div>
          <div class="stat-label">avg rating</div>
        </div>
        <div class="panel stat-card">
          <div class="stat-num">{Math.round(view.timeHours * 10) / 10}h</div>
          <div class="stat-label">time spent</div>
        </div>
      </div>

      {#if view.byType.length > 0}
        <div class="mini-facts">
          {#each view.byType as t}
            <span class="mini-fact">{typeFact(t)}</span>
          {/each}
          {#if view.pages > 0}<span class="mini-fact">{view.pages.toLocaleString()} pages</span>{/if}
          {#if view.episodes > 0}<span class="mini-fact">{view.episodes} episodes</span>{/if}
        </div>
      {/if}

      <div class="panel chart-panel">
        <h2 class="panel-title">{chartTitle}</h2>
        {#if view.byMonth.length === 0 || view.finished === 0}
          <div class="chart-empty muted">Nothing finished in this period yet.</div>
        {:else}
          <div class="chart" role="img" aria-label={chartTitle}>
            {#each view.byMonth as b (b.key)}
              <div class="bar-col" title={`${b.label}: ${b.count} finished`}>
                <div class="bar-area">
                  <div
                    class={b.count === 0 ? "bar zero" : "bar"}
                    style:height={b.count > 0 ? `${Math.max(5, (b.count / maxMonth) * 100)}%` : "3px"}
                  ></div>
                </div>
                <span class="bar-label">{b.label}</span>
              </div>
            {/each}
          </div>
        {/if}
      </div>

      <div class="lower-grid">
        <div class="panel side-panel">
          <h2 class="panel-title">By type</h2>
          {#if view.byType.length === 0}
            <p class="muted text-sm">No finishes yet.</p>
          {:else}
            <div class="type-rows">
              {#each view.byType as t, i (t.type)}
                <div class="type-row">
                  <div class="type-top">
                    <span>{t.label}</span>
                    <span class="muted">{t.count}</span>
                  </div>
                  <ProgressBar
                    percent={(t.count / maxType) * 100}
                    height={7}
                    color={i % 2 === 0 ? "var(--accent)" : "var(--teal)"}
                  />
                </div>
              {/each}
            </div>
          {/if}
        </div>

        <div class="panel side-panel">
          <h2 class="panel-title">Rating distribution</h2>
          {#if view.byType.length === 0}
            <p class="muted text-sm">Rate something to see this chart.</p>
          {:else}
            <div class="rating-rows">
              {#each [...view.ratingDistribution].reverse() as r (r.stars)}
                <div class="rating-row">
                  <span class="rating-key">{r.stars}★</span>
                  <div class="rating-track">
                    <div class="rating-fill" style:width={`${r.count > 0 ? Math.max(4, (r.count / maxRating) * 100) : 0}%`}></div>
                  </div>
                  <span class="rating-count muted">{r.count}</span>
                </div>
              {/each}
            </div>
          {/if}
          {#if view.topGenres.length > 0}
            <div class="genres">
              {#each view.topGenres as g}
                <span class="genre-chip">{g.name} <span class="muted">{g.count}</span></span>
              {/each}
            </div>
          {/if}
        </div>
      </div>

      <div class="panel goals-panel">
        <div class="flex items-center justify-between gap-3 flex-wrap">
          <h2 class="panel-title" style="margin:0">Goals · {currentYear}</h2>
          <div class="goal-form">
            <select class="input-dark goal-select" bind:value={goalKind} aria-label="Goal type">
              {#each goalKinds as k}
                <option value={k.id}>{k.label}</option>
              {/each}
            </select>
            <input
              class="input-dark goal-input"
              type="number"
              min="1"
              bind:value={goalTarget}
              placeholder="Target"
              aria-label="Goal target"
            />
            <button type="button" class="btn-amber" onclick={saveGoal} disabled={goalBusy}>Set goal</button>
          </div>
        </div>
        {#if view.goals.length === 0}
          <p class="muted text-sm mt-3">No goals yet. Set one above — e.g. 30 books this year.</p>
        {:else}
          <div class="goal-list">
            {#each view.goals as g (g.id)}
              <div class="goal-item">
                <div class="goal-top">
                  <span class="font-semibold text-[15px]">{g.label}</span>
                  <div class="flex items-center gap-2">
                    <span class="muted text-sm">{g.current}/{g.target}</span>
                    <button type="button" class="goal-del" aria-label="Remove goal" onclick={() => removeGoal(g.id)}>
                      <Icon name="x" size={15} />
                    </button>
                  </div>
                </div>
                <ProgressBar percent={g.percent} height={8} class="mt-2" />
              </div>
            {/each}
          </div>
        {/if}
      </div>
    </div>
  {/if}
</div>

<style>
  .stats-head {
    display: flex;
    align-items: baseline;
    gap: 0.8rem;
    flex-wrap: wrap;
  }
  .page-title {
    font-size: 24.5px;
    font-weight: 800;
    letter-spacing: -0.02em;
    margin: 0;
  }
  .periods {
    display: flex;
    gap: 0.5rem;
    flex-wrap: wrap;
    margin-top: 1rem;
  }
  .custom-row {
    display: flex;
    align-items: flex-end;
    gap: 0.7rem;
    padding: 0.9rem 1rem;
    margin-top: 0.8rem;
    flex-wrap: wrap;
  }
  .date-field {
    display: flex;
    flex-direction: column;
    gap: 0.25rem;
    font-size: 10.5px;
    color: var(--muted);
    font-weight: 600;
  }
  .date-field .input-dark {
    padding: 0.5rem 0.7rem;
    font-size: 12px;
    color-scheme: dark;
  }
  .dim {
    opacity: 0.6;
    transition: opacity 0.15s ease;
  }
  .stat-cards {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(170px, 1fr));
    gap: 0.75rem;
    margin-top: 1rem;
  }
  .stat-card {
    padding: 1rem 1.05rem;
  }
  .stat-num {
    color: var(--accent);
    font-size: 24.5px;
    font-weight: 800;
    letter-spacing: -0.02em;
    line-height: 1.1;
    font-variant-numeric: tabular-nums;
  }
  .stat-label {
    color: var(--muted);
    font-size: 11.5px;
    margin-top: 0.25rem;
  }
  .mini-facts {
    display: flex;
    flex-wrap: wrap;
    gap: 0.45rem;
    margin-top: 0.75rem;
  }
  .mini-fact {
    font-size: 10.5px;
    color: var(--muted);
    background: var(--panel);
    border-radius: 999px;
    padding: 0.22rem 0.65rem;
  }
  .chart-panel {
    margin-top: 0.9rem;
    padding: 1.1rem 1.15rem 0.95rem;
  }
  .panel-title {
    font-size: 15px;
    font-weight: 700;
    margin: 0 0 0.9rem;
  }
  .chart-empty {
    height: 120px;
    display: grid;
    place-items: center;
    font-size: 12.5px;
  }
  .chart {
    display: flex;
    align-items: stretch;
    gap: 0.5rem;
    height: 190px;
  }
  .bar-col {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 0.5rem;
  }
  .bar-area {
    flex: 1;
    width: 100%;
    display: flex;
    align-items: flex-end;
    justify-content: center;
  }
  .bar {
    width: 62%;
    max-width: 34px;
    min-width: 8px;
    background: var(--accent);
    border-radius: 4px 4px 3px 3px;
    transition:
      height 0.35s ease,
      background 0.15s ease;
  }
  .bar:hover {
    background: var(--accent-soft);
  }
  .bar.zero {
    background: #2a303a;
    border-radius: 3px;
  }
  .bar-label {
    font-size: 10px;
    color: var(--muted);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    max-width: 100%;
  }
  .lower-grid {
    display: grid;
    grid-template-columns: 1fr;
    gap: 0.9rem;
    margin-top: 0.9rem;
  }
  @media (min-width: 900px) {
    .lower-grid {
      grid-template-columns: 1fr 1fr;
    }
  }
  .side-panel {
    padding: 1.1rem 1.15rem;
  }
  .type-rows {
    display: flex;
    flex-direction: column;
    gap: 0.75rem;
  }
  .type-top {
    display: flex;
    justify-content: space-between;
    font-size: 13px;
    margin-bottom: 0.35rem;
  }
  .rating-rows {
    display: flex;
    flex-direction: column;
    gap: 0.5rem;
  }
  .rating-row {
    display: flex;
    align-items: center;
    gap: 0.6rem;
    font-size: 11.5px;
  }
  .rating-key {
    width: 26px;
    color: var(--muted);
    font-weight: 600;
  }
  .rating-track {
    flex: 1;
    height: 8px;
    background: #2a303a;
    border-radius: 999px;
    overflow: hidden;
  }
  .rating-fill {
    height: 100%;
    background: var(--accent);
    border-radius: 999px;
    transition: width 0.35s ease;
  }
  .rating-count {
    width: 24px;
    text-align: right;
    font-variant-numeric: tabular-nums;
  }
  .genres {
    display: flex;
    flex-wrap: wrap;
    gap: 0.4rem;
    margin-top: 1rem;
  }
  .genre-chip {
    font-size: 11px;
    background: var(--chip);
    border-radius: 999px;
    padding: 0.25rem 0.65rem;
    color: #d5dae2;
  }
  .goals-panel {
    margin-top: 0.9rem;
    padding: 1.1rem 1.15rem;
  }
  .goal-form {
    display: flex;
    gap: 0.45rem;
    align-items: center;
    flex-wrap: wrap;
  }
  .goal-select {
    width: auto;
    padding: 0.5rem 2rem 0.5rem 0.75rem;
    font-size: 12px;
    height: 38px;
    background-color: var(--chip);
    border-color: transparent;
  }
  .goal-input {
    width: 92px;
    padding: 0.5rem 0.7rem;
    font-size: 12px;
    height: 38px;
    background-color: var(--chip);
    border-color: transparent;
  }
  .goal-form .btn-amber {
    padding: 0.5rem 0.9rem;
    font-size: 12px;
  }
  .goal-list {
    display: flex;
    flex-direction: column;
    gap: 0.95rem;
    margin-top: 1rem;
  }
  .goal-top {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 0.75rem;
  }
  .goal-del {
    background: transparent;
    border: 0;
    color: var(--dim);
    padding: 0.2rem;
    border-radius: 6px;
  }
  .goal-del:hover {
    color: var(--danger);
    background: rgba(248, 113, 113, 0.1);
  }
</style>
