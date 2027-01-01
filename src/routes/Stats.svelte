<script lang="ts">
  import { push } from "svelte-spa-router";
  import { api, errorMessage, type StatsView } from "$lib/api";
  import {
    fmtNumber,
    fromDateInput,
    kindLabel,
    toDateInput,
    todayInput,
  } from "$lib/format";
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
  import DateField from "$components/DateField.svelte";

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

  const today = new Date();
  const monthAgo = new Date(today.getTime() - 29 * 86_400_000);

  let period = $state("year");
  let fromStr = $state(toDateInput(monthAgo.getTime()));
  let toStr = $state(todayInput());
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
    const f = fromDateInput(fromStr);
    const t = fromDateInput(toStr);
    if (f == null || t == null) {
      toast("Pick both a start and an end date.", "error");
      return;
    }
    const from = new Date(f);
    from.setHours(0, 0, 0, 0);
    const to = new Date(t);
    to.setHours(23, 59, 59, 999);
    if (from.getTime() > to.getTime()) {
      toast("The start date must be before the end date.", "error");
      return;
    }
    customFrom = from.getTime();
    customTo = to.getTime();
    reloadKey++;
  }

  const maxMonth = $derived(Math.max(1, ...(view?.byMonth ?? []).map((m) => m.count)));
  const maxType = $derived(Math.max(1, ...(view?.byType ?? []).map((t) => t.count)));
  const maxRating = $derived(Math.max(1, ...(view?.ratingDistribution ?? []).map((r) => r.count)));
  const maxDecade = $derived(Math.max(1, ...(view?.decades ?? []).map((d) => d.count)));
  const chartTitle = $derived(
    view?.bucket === "day" ? "Finished per day" : view?.bucket === "week" ? "Finished per week" : "Finished per month",
  );

  // --- activity heatmap ----------------------------------------------------
  interface HeatCell {
    key: string;
    date: string;
    count: number;
    label: string;
  }

  const activityMax = $derived(Math.max(1, ...(view?.activity ?? []).map((d) => d.count)));
  const activityTotal = $derived((view?.activity ?? []).reduce((sum, d) => sum + d.count, 0));
  const activeDays = $derived((view?.activity ?? []).filter((d) => d.count > 0).length);
  const activityWeeks = $derived.by(() => {
    const days = view?.activity ?? [];
    if (days.length === 0) return [] as (HeatCell | null)[][];
    const cells: (HeatCell | null)[] = [];
    const first = new Date(`${days[0].date}T00:00:00`);
    for (let i = 0; i < first.getDay(); i++) cells.push(null);
    for (const d of days) {
      const dt = new Date(`${d.date}T00:00:00`);
      cells.push({
        key: d.date,
        date: d.date,
        count: d.count,
        label: dt.toLocaleDateString(undefined, {
          weekday: "short",
          month: "short",
          day: "numeric",
          year: "numeric",
        }),
      });
    }
    while (cells.length % 7 !== 0) cells.push(null);
    const weeks: (HeatCell | null)[][] = [];
    for (let i = 0; i < cells.length; i += 7) weeks.push(cells.slice(i, i + 7));
    return weeks;
  });

  function heatLevel(count: number, max: number): string {
    if (count <= 0) return "l0";
    const ratio = count / Math.max(1, max);
    if (ratio <= 0.25) return "l1";
    if (ratio <= 0.5) return "l2";
    if (ratio <= 0.75) return "l3";
    return "l4";
  }

  // --- previous period comparison -----------------------------------------
  type Delta = { dir: "up" | "down" | "flat"; text: string };

  function pctDelta(cur: number, was: number): Delta {
    if (was === 0 && cur === 0) return { dir: "flat", text: "no change" };
    if (was === 0) return { dir: "up", text: "new" };
    const pct = ((cur - was) / Math.abs(was)) * 100;
    if (Math.abs(pct) < 0.05) return { dir: "flat", text: "0%" };
    const rounded = Math.abs(pct) >= 10 ? Math.round(pct) : Math.round(pct * 10) / 10;
    return { dir: pct > 0 ? "up" : "down", text: `${pct > 0 ? "+" : ""}${rounded}%` };
  }

  function ratingDelta(cur: number | null, was: number | null): Delta {
    if (cur == null || was == null) return { dir: "flat", text: "—" };
    const diff = cur - was;
    if (Math.abs(diff) < 0.005) return { dir: "flat", text: "0.00" };
    return {
      dir: diff > 0 ? "up" : "down",
      text: `${diff > 0 ? "+" : ""}${diff.toFixed(2)}`,
    };
  }

  const finishedDelta = $derived(
    view && view.previous ? pctDelta(view.finished, view.previous.finished) : null,
  );
  const ratingChange = $derived(
    view && view.previous ? ratingDelta(view.avgRating, view.previous.avgRating) : null,
  );
  const timeDelta = $derived(
    view && view.previous ? pctDelta(view.timeHours, view.previous.timeHours) : null,
  );

  // --- derived insights from existing stats --------------------------------
  const completionRate = $derived(
    view && view.library.total > 0
      ? Math.round((view.library.completed / view.library.total) * 100)
      : 0,
  );
  const bucketNoun = $derived(
    view?.bucket === "day" ? "day" : view?.bucket === "week" ? "week" : "month",
  );
  const avgPerBucket = $derived.by(() => {
    const buckets = view?.byMonth ?? [];
    if (buckets.length === 0) return 0;
    return buckets.reduce((sum, b) => sum + b.count, 0) / buckets.length;
  });
  const busiestBucket = $derived.by(() => {
    const buckets = view?.byMonth ?? [];
    let best: { label: string; count: number } | null = null;
    for (const b of buckets) {
      if (b.count > 0 && (!best || b.count > best.count)) best = b;
    }
    return best;
  });
  const avgTimePerFinish = $derived(
    view && view.finished > 0 ? view.timeHours / view.finished : 0,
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

<div class="fade-up stats-page">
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
      <div class="date-field">
        <span>From</span>
        <DateField bind:value={fromStr} />
      </div>
      <div class="date-field">
        <span>To</span>
        <DateField bind:value={toStr} />
      </div>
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
          {#if view.previous && finishedDelta}
            <div class={`stat-delta ${finishedDelta.dir}`}>
              {finishedDelta.text} vs {view.previous.rangeLabel}
            </div>
          {/if}
        </div>
        <div class="panel stat-card">
          <div class="stat-num">{view.avgRating != null ? fmtNumber(view.avgRating, 2) : "—"}</div>
          <div class="stat-label">avg rating</div>
          {#if view.previous && ratingChange}
            <div class={`stat-delta ${ratingChange.dir}`}>
              {ratingChange.text} vs {view.previous.rangeLabel}
            </div>
          {/if}
        </div>
        <div class="panel stat-card">
          <div class="stat-num">{Math.round(view.timeHours * 10) / 10}h</div>
          <div class="stat-label">time spent</div>
          {#if view.previous && timeDelta}
            <div class={`stat-delta ${timeDelta.dir}`}>
              {timeDelta.text} vs {view.previous.rangeLabel}
            </div>
          {/if}
        </div>
      </div>

      {#if view.byType.length > 0}
        <div class="mini-facts">
          {#each view.byType as t}
            <span class="mini-fact">{typeFact(t)}</span>
          {/each}
          {#if view.pages > 0}<span class="mini-fact">{view.pages.toLocaleString()} pages</span>{/if}
          {#if view.episodes > 0}<span class="mini-fact">{view.episodes} episodes</span>{/if}
          {#if view.rewatches > 0}
            <span class="mini-fact">{view.rewatches} rewatch{view.rewatches === 1 ? "" : "es"}</span>
          {/if}
          {#if view.favorites > 0}
            <span class="mini-fact">{view.favorites} favorite{view.favorites === 1 ? "" : "s"}</span>
          {/if}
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

      <div class="panel heatmap-panel">
        <div class="heatmap-head">
          <h2 class="panel-title" style="margin:0">Activity heatmap</h2>
          <span class="muted text-xs">
            {activityTotal} finished · {activeDays} active day{activeDays === 1 ? "" : "s"}
          </span>
        </div>
        {#if view.activity.length === 0}
          <div class="chart-empty muted">No activity in this period yet.</div>
        {:else}
          <div class="heatmap-scroll">
            <div class="heatmap-grid" role="img" aria-label="Daily finishes heatmap">
              {#each activityWeeks as week, wi (wi)}
                <div class="heat-week">
                  {#each week as cell, di (cell?.key ?? `pad-${wi}-${di}`)}
                    {#if cell}
                      <div
                        class={`heat-cell ${heatLevel(cell.count, activityMax)}`}
                        title={`${cell.label}: ${cell.count} finished`}
                      ></div>
                    {:else}
                      <div class="heat-cell blank"></div>
                    {/if}
                  {/each}
                </div>
              {/each}
            </div>
          </div>
          <div class="heatmap-legend">
            <span class="muted text-xs">Less</span>
            <span class="heat-cell l0"></span>
            <span class="heat-cell l1"></span>
            <span class="heat-cell l2"></span>
            <span class="heat-cell l3"></span>
            <span class="heat-cell l4"></span>
            <span class="muted text-xs">More</span>
          </div>
        {/if}
      </div>

      <div class="panel insights-panel">
        <h2 class="panel-title">Highlights</h2>
        <div class="insight-grid">
          <div class="insight">
            <span class="insight-num">{completionRate}%</span>
            <span class="stat-label">completion rate</span>
          </div>
          <div class="insight">
            <span class="insight-num">{fmtNumber(avgPerBucket, 1)}</span>
            <span class="stat-label">avg per {bucketNoun}</span>
          </div>
          <div class="insight">
            <span class="insight-num">{busiestBucket?.label ?? "—"}</span>
            <span class="stat-label">
              busiest {bucketNoun}{busiestBucket ? ` · ${busiestBucket.count}` : ""}
            </span>
          </div>
          <div class="insight">
            <span class="insight-num">
              {avgTimePerFinish > 0 ? `${fmtNumber(avgTimePerFinish, 1)}h` : "—"}
            </span>
            <span class="stat-label">avg time / finish</span>
          </div>
        </div>
      </div>

      <div class="lower-grid">
        <div class="panel side-panel">
          <h2 class="panel-title">Top rated</h2>
          {#if view.topRated.length === 0}
            <p class="muted text-sm">Rate something finished in this period to see this list.</p>
          {:else}
            <div class="rank-list">
              {#each view.topRated as item, i (item.mediaId)}
                <button
                  type="button"
                  class="rank-row"
                  onclick={() => push(`/media/${encodeURIComponent(item.mediaId)}`)}
                >
                  <span class="rank-num">{i + 1}</span>
                  <span class="rank-main">
                    <span class="rank-title" title={item.title}>{item.title}</span>
                    <span class="rank-kind">{kindLabel(item.type)}</span>
                  </span>
                  <span class="rank-value">{item.rating != null ? `${fmtNumber(item.rating, 1)}★` : "—"}</span>
                </button>
              {/each}
            </div>
          {/if}
        </div>

        <div class="panel side-panel">
          <h2 class="panel-title">Most rewatched</h2>
          {#if view.mostRewatched.length === 0}
            <p class="muted text-sm">Finish a title more than once in this period to see it here.</p>
          {:else}
            <div class="rank-list">
              {#each view.mostRewatched as item, i (item.mediaId)}
                <button
                  type="button"
                  class="rank-row"
                  onclick={() => push(`/media/${encodeURIComponent(item.mediaId)}`)}
                >
                  <span class="rank-num">{i + 1}</span>
                  <span class="rank-main">
                    <span class="rank-title" title={item.title}>{item.title}</span>
                    <span class="rank-kind">{kindLabel(item.type)}</span>
                  </span>
                  <span class="rank-value">{item.count}×</span>
                </button>
              {/each}
            </div>
          {/if}
        </div>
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

      <div class="lower-grid">
        <div class="panel side-panel">
          <h2 class="panel-title">Avg rating by genre</h2>
          {#if view.genreRatings.length === 0}
            <p class="muted text-sm">Rate something to see this chart.</p>
          {:else}
            <div class="rating-rows">
              {#each view.genreRatings as g (g.name)}
                <div class="genre-rating-row">
                  <span class="genre-rating-name">{g.name}</span>
                  <div class="rating-track">
                    <div class="rating-fill" style:width={`${Math.max(4, (g.avgRating / 5) * 100)}%`}></div>
                  </div>
                  <span class="genre-rating-count muted">{fmtNumber(g.avgRating, 2)}★</span>
                </div>
              {/each}
            </div>
          {/if}
        </div>

        <div class="panel side-panel">
          <h2 class="panel-title">By release decade</h2>
          {#if view.decades.length === 0}
            <p class="muted text-sm">No release years yet.</p>
          {:else}
            <div class="rating-rows">
              {#each view.decades as d (d.name)}
                <div class="genre-rating-row">
                  <span class="genre-rating-name">{d.name}</span>
                  <div class="rating-track">
                    <div class="rating-fill teal" style:width={`${Math.max(4, (d.count / maxDecade) * 100)}%`}></div>
                  </div>
                  <span class="genre-rating-count muted">{d.count}</span>
                </div>
              {/each}
            </div>
          {/if}
        </div>
      </div>

      {#if view.personalTags.length > 0 || view.tagGroups.length > 0}
        <div class="panel highlights-panel">
          <h2 class="panel-title">Highlights</h2>
          <div class="tag-groups">
            {#if view.personalTags.length > 0}
              <div class="tag-group">
                <h3 class="tag-group-title">Your tags</h3>
                <div class="genres">
                  {#each view.personalTags as t (t.name)}
                    <span class="genre-chip">{t.name} <span class="muted">{t.count}</span></span>
                  {/each}
                </div>
              </div>
            {/if}
            {#each view.tagGroups as g (g.kind)}
              <div class="tag-group">
                <h3 class="tag-group-title">{g.label}</h3>
                <div class="genres">
                  {#each g.items as item (item.name)}
                    <span class="genre-chip">{item.name} <span class="muted">{item.count}</span></span>
                  {/each}
                </div>
              </div>
            {/each}
          </div>
        </div>
      {/if}

      <div class="lower-grid">
        <div class="panel side-panel">
          <h2 class="panel-title">Library</h2>
          <div class="lib-grid">
            <div class="lib-item">
              <span class="lib-num">{view.library.total}</span>
              <span class="stat-label">total</span>
            </div>
            <div class="lib-item">
              <span class="lib-num">{view.library.completed}</span>
              <span class="stat-label">completed</span>
            </div>
            <div class="lib-item">
              <span class="lib-num">{view.library.active}</span>
              <span class="stat-label">active</span>
            </div>
            <div class="lib-item">
              <span class="lib-num">{view.library.planned}</span>
              <span class="stat-label">planned</span>
            </div>
            <div class="lib-item">
              <span class="lib-num">{view.library.paused}</span>
              <span class="stat-label">paused</span>
            </div>
            <div class="lib-item">
              <span class="lib-num">{view.library.dropped}</span>
              <span class="stat-label">dropped</span>
            </div>
            <div class="lib-item">
              <span class="lib-num">{view.library.favorites}</span>
              <span class="stat-label">favorites</span>
            </div>
          </div>
        </div>

        <div class="panel side-panel">
          <h2 class="panel-title">Activity</h2>
          <div class="streak-grid">
            <div class="streak-card">
              <span class="streak-num">{view.currentStreak}</span>
              <span class="stat-label">day streak</span>
            </div>
            <div class="streak-card">
              <span class="streak-num">{view.longestStreak}</span>
              <span class="stat-label">longest streak</span>
            </div>
            <div class="streak-card">
              <span class="streak-num">{view.rewatches}</span>
              <span class="stat-label">rewatches</span>
            </div>
          </div>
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
  .stats-page {
    width: 100%;
    max-width: 820px;
    margin: 0 auto;
  }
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
  .stat-delta {
    margin-top: 0.45rem;
    font-size: 10px;
    font-weight: 600;
    color: var(--muted);
    line-height: 1.3;
  }
  .stat-delta.up {
    color: var(--teal);
  }
  .stat-delta.down {
    color: var(--danger);
  }
  .heatmap-panel,
  .insights-panel {
    margin-top: 0.9rem;
    padding: 1.1rem 1.15rem 0.95rem;
  }
  .heatmap-head {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: 0.75rem;
    flex-wrap: wrap;
    margin-bottom: 0.9rem;
  }
  .heatmap-scroll {
    overflow-x: auto;
    padding-bottom: 0.25rem;
  }
  .heatmap-grid {
    display: flex;
    gap: 3px;
    width: max-content;
  }
  .heat-week {
    display: flex;
    flex-direction: column;
    gap: 3px;
  }
  .heat-cell {
    width: 11px;
    height: 11px;
    border-radius: 3px;
    background: #202630;
  }
  .heat-cell.blank {
    background: transparent;
  }
  .heat-cell.l0 {
    background: #202630;
  }
  .heat-cell.l1 {
    background: rgba(var(--accent-rgb), 0.28);
  }
  .heat-cell.l2 {
    background: rgba(var(--accent-rgb), 0.52);
  }
  .heat-cell.l3 {
    background: rgba(var(--accent-rgb), 0.76);
  }
  .heat-cell.l4 {
    background: var(--accent);
  }
  .heatmap-legend {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 4px;
    margin-top: 0.65rem;
  }
  .heatmap-legend .heat-cell {
    width: 10px;
    height: 10px;
  }
  .insight-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(130px, 1fr));
    gap: 0.75rem;
  }
  .insight {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }
  .insight-num {
    color: var(--accent);
    font-size: 19px;
    font-weight: 800;
    letter-spacing: -0.02em;
    line-height: 1.15;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    font-variant-numeric: tabular-nums;
  }
  .rank-list {
    display: flex;
    flex-direction: column;
    gap: 0.2rem;
  }
  .rank-row {
    display: flex;
    align-items: center;
    gap: 0.6rem;
    width: 100%;
    padding: 0.45rem 0.35rem;
    border: 0;
    border-radius: 9px;
    background: transparent;
    color: var(--text);
    text-align: left;
    transition: background 0.15s ease;
  }
  .rank-row:hover {
    background: rgba(255, 255, 255, 0.045);
  }
  .rank-num {
    width: 18px;
    flex-shrink: 0;
    font-size: 11px;
    font-weight: 700;
    color: var(--dim);
    text-align: center;
    font-variant-numeric: tabular-nums;
  }
  .rank-main {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }
  .rank-title {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: 12.5px;
    font-weight: 550;
  }
  .rank-kind {
    font-size: 10px;
    color: var(--muted);
  }
  .rank-value {
    flex-shrink: 0;
    font-size: 12px;
    font-weight: 650;
    color: var(--accent-soft);
    font-variant-numeric: tabular-nums;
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
  .genre-rating-row {
    display: flex;
    align-items: center;
    gap: 0.6rem;
    font-size: 11.5px;
  }
  .genre-rating-name {
    width: 92px;
    flex-shrink: 0;
    color: var(--text);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .genre-rating-count {
    width: 42px;
    flex-shrink: 0;
    text-align: right;
    font-variant-numeric: tabular-nums;
  }
  .rating-fill.teal {
    background: var(--teal);
  }
  .highlights-panel {
    margin-top: 0.9rem;
    padding: 1.1rem 1.15rem;
  }
  .tag-groups {
    display: grid;
    grid-template-columns: 1fr;
    gap: 0.95rem;
  }
  @media (min-width: 640px) {
    .tag-groups {
      grid-template-columns: 1fr 1fr;
    }
  }
  .tag-group-title {
    font-size: 11px;
    font-weight: 700;
    color: var(--muted);
    text-transform: uppercase;
    letter-spacing: 0.04em;
    margin: 0 0 0.45rem;
  }
  .tag-group .genres {
    margin-top: 0;
  }
  .lib-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(84px, 1fr));
    gap: 0.75rem;
  }
  .streak-grid {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 0.75rem;
  }
  .lib-num,
  .streak-num {
    display: block;
    font-size: 20px;
    font-weight: 800;
    letter-spacing: -0.02em;
    line-height: 1.1;
    color: var(--accent);
    font-variant-numeric: tabular-nums;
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
