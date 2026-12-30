<script lang="ts">
  import {
    api,
    errorMessage,
    type StatsView,
    type TimelinePoint,
    type TimelineView,
  } from "$lib/api";
  import {
    eventDetail,
    eventTitle,
    fmtDate,
    fmtNumber,
    fromDateInput,
    kindLabel,
    statusColor,
    toDateInput,
    todayInput,
    trimmed,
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

  let tab = $state<"overview" | "gantt" | "lines">("overview");
  let timeline = $state<TimelineView | null>(null);
  let timelineLoading = $state(false);
  let timelineError = $state<string | null>(null);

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

  $effect(() => {
    if (tab === "overview") return;
    const p = period;
    const f = customFrom;
    const t = customTo;
    void reloadKey;
    let cancelled = false;
    timelineLoading = true;
    timelineError = null;
    api
      .timeline(p, p === "custom" ? f : null, p === "custom" ? t : null)
      .then((res) => {
        if (cancelled) return;
        timeline = res;
      })
      .catch((e) => {
        if (cancelled) return;
        timelineError = errorMessage(e);
      })
      .finally(() => {
        if (!cancelled) timelineLoading = false;
      });
    return () => {
      cancelled = true;
    };
  });

  // --- timeline charts -----------------------------------------------------
  function timePos(at: number, start: number, end: number): number {
    const span = Math.max(1, end - start);
    return Math.min(100, Math.max(0, ((at - start) / span) * 100));
  }

  function fmtTick(ms: number, span: number): string {
    const d = new Date(ms);
    if (span > 300 * 86_400_000) {
      return new Intl.DateTimeFormat("en-US", { month: "short", year: "2-digit" }).format(d);
    }
    if (span > 2 * 86_400_000) {
      return new Intl.DateTimeFormat("en-US", { month: "short", day: "numeric" }).format(d);
    }
    return new Intl.DateTimeFormat("en-US", { weekday: "short", hour: "numeric" }).format(d);
  }

  function pointTip(p: TimelinePoint): string {
    const bits = [fmtDate(p.at)];
    const label = eventTitle(p);
    const detail = eventDetail(p);
    bits.push(detail ? `${label} · ${detail}` : label);
    if (p.percent != null) bits.push(`${Math.round(p.percent)}%`);
    if (p.note) bits.push(`“${trimmed(p.note, 80)}”`);
    return bits.join(" — ");
  }

  const timelineTicks = $derived.by(() => {
    const tl = timeline;
    if (!tl) return [] as { pos: number; label: string }[];
    const start = tl.rangeStart;
    const end = tl.rangeEnd;
    const span = Math.max(1, end - start);
    const count = 5;
    const out: { pos: number; label: string }[] = [];
    for (let i = 0; i <= count; i++) {
      const at = start + (span * i) / count;
      out.push({ pos: (i / count) * 100, label: fmtTick(at, span) });
    }
    return out;
  });

  interface GanttBar {
    key: string;
    title: string;
    kind: string;
    number: number;
    rewatch: boolean;
    color: string;
    left: number;
    width: number;
    tooltip: string;
    dots: { key: string; pos: number; title: string; kind: string }[];
  }

  const ganttBars = $derived.by(() => {
    const tl = timeline;
    if (!tl) return [] as GanttBar[];
    const now = Date.now();
    const bars: GanttBar[] = [];
    for (const row of tl.rows) {
      for (const s of row.sessions) {
        const points = s.points;
        const startRaw = s.startedAt ?? points[0]?.at ?? tl.rangeStart;
        let endRaw: number;
        if (s.endedAt != null) endRaw = s.endedAt;
        else if (s.status === "active") endRaw = Math.max(now, points[points.length - 1]?.at ?? startRaw);
        else endRaw = points[points.length - 1]?.at ?? startRaw;
        if (endRaw < startRaw) endRaw = startRaw;
        if (endRaw < tl.rangeStart || startRaw > tl.rangeEnd) continue;
        const clippedStart = Math.max(startRaw, tl.rangeStart);
        const clippedEnd = Math.min(Math.max(endRaw, startRaw), tl.rangeEnd);
        const left = timePos(clippedStart, tl.rangeStart, tl.rangeEnd);
        const right = timePos(clippedEnd, tl.rangeStart, tl.rangeEnd);
        const width = Math.max(0.8, Math.min(100 - left, right - left));
        const inRange = points.filter((p) => p.at >= tl.rangeStart && p.at <= tl.rangeEnd);
        const step = Math.max(1, Math.ceil(inRange.length / 60));
        const shown = inRange.filter((p, i) => p.type === "finished" || i % step === 0);
        bars.push({
          key: `${row.mediaId}:${s.id}`,
          title: row.title,
          kind: row.type,
          number: s.number,
          rewatch: s.rewatch,
          color: statusColor(s.status),
          left,
          width,
          tooltip: `${row.title} — ${fmtDate(startRaw)} → ${s.endedAt != null ? fmtDate(s.endedAt) : "ongoing"} (${s.status})`,
          dots: shown.map((p, i) => ({
            key: `${s.id}:${i}:${p.at}`,
            pos: timePos(p.at, tl.rangeStart, tl.rangeEnd),
            title: pointTip(p),
            kind: p.type,
          })),
        });
      }
    }
    return bars;
  });

  interface LineSeries {
    key: string;
    title: string;
    kind: string;
    number: number;
    rewatch: boolean;
    color: string;
    path: string;
    circles: { key: string; x: number; y: number; tip: string }[];
    lastPercent: number;
    lastAt: number;
  }

  const LINE_COLORS = [
    "#fb7a4a",
    "#34d399",
    "#60a5fa",
    "#f472b6",
    "#fbbf24",
    "#a78bfa",
    "#22d3ee",
    "#f87171",
    "#a3e635",
    "#e879f9",
  ];
  const SVG_W = 800;
  const SVG_H = 300;
  const PAD_L = 38;
  const PAD_R = 14;
  const PAD_T = 14;
  const PAD_B = 28;
  const CHART_W = SVG_W - PAD_L - PAD_R;
  const CHART_H = SVG_H - PAD_T - PAD_B;

  function chartX(at: number, start: number, end: number): number {
    return PAD_L + (timePos(at, start, end) / 100) * CHART_W;
  }
  function chartY(pct: number): number {
    return PAD_T + (1 - Math.min(100, Math.max(0, pct)) / 100) * CHART_H;
  }

  const lineSeries = $derived.by(() => {
    const tl = timeline;
    if (!tl) return [] as LineSeries[];
    const start = tl.rangeStart;
    const end = tl.rangeEnd;
    const raw: LineSeries[] = [];
    let idx = 0;
    for (const row of tl.rows) {
      for (const s of row.sessions) {
        const valid = s.points.filter((p): p is TimelinePoint & { percent: number } => p.percent != null);
        if (valid.length === 0) continue;
        if (!valid.some((p) => p.at >= start && p.at < end)) continue;
        const pts: { at: number; percent: number }[] = [];
        const before = [...valid].reverse().find((p) => p.at < start);
        if (before) pts.push({ at: start, percent: before.percent });
        for (const p of valid) {
          if (p.at >= start && p.at <= end) pts.push({ at: p.at, percent: p.percent });
        }
        pts.sort((a, b) => a.at - b.at);
        const dedup: { at: number; percent: number }[] = [];
        for (const p of pts) {
          const last = dedup[dedup.length - 1];
          if (last && last.at === p.at) dedup[dedup.length - 1] = p;
          else dedup.push(p);
        }
        if (dedup.length === 0) continue;
        const coords = dedup.map((p) => ({
          at: p.at,
          percent: p.percent,
          x: chartX(p.at, start, end),
          y: chartY(p.percent),
        }));
        const path = coords
          .map((c, i) => `${i === 0 ? "M" : "L"}${c.x.toFixed(1)} ${c.y.toFixed(1)}`)
          .join(" ");
        raw.push({
          key: `${row.mediaId}:${s.id}`,
          title: row.title,
          kind: row.type,
          number: s.number,
          rewatch: s.rewatch,
          color: LINE_COLORS[idx % LINE_COLORS.length],
          path,
          circles: coords.map((c, i) => ({
            key: `${row.mediaId}:${s.id}:${i}`,
            x: c.x,
            y: c.y,
            tip: `${row.title} — ${fmtDate(c.at)} — ${Math.round(c.percent)}%`,
          })),
          lastPercent: dedup[dedup.length - 1].percent,
          lastAt: dedup[dedup.length - 1].at,
        });
        idx++;
      }
    }
    return raw.sort((a, b) => b.lastAt - a.lastAt);
  });
  const visibleLines = $derived(lineSeries.slice(0, 12));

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

  <div class="view-tabs">
    <button
      type="button"
      class={tab === "overview" ? "view-tab active" : "view-tab"}
      onclick={() => (tab = "overview")}
    >
      Overview
    </button>
    <button
      type="button"
      class={tab === "gantt" ? "view-tab active" : "view-tab"}
      onclick={() => (tab = "gantt")}
    >
      Gantt
    </button>
    <button
      type="button"
      class={tab === "lines" ? "view-tab active" : "view-tab"}
      onclick={() => (tab = "lines")}
    >
      Progress lines
    </button>
  </div>

  {#if tab === "overview"}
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
  {:else if timelineError}
    <div class="panel p-5 mt-4 text-center text-[var(--danger)]">{timelineError}</div>
  {:else if !timeline}
    <div class="muted text-center py-10">Loading timeline…</div>
  {:else if timeline.rows.length === 0}
    <div class="panel p-5 mt-4 text-center muted">No activity in this period yet.</div>
  {:else if tab === "gantt"}
    <div class={timelineLoading ? "dim" : ""}>
      <div class="panel chart-panel">
        <div class="chart-head">
          <h2 class="panel-title">Media timeline</h2>
          <span class="muted text-sm">{timeline.rangeLabel} · {fmtDate(timeline.rangeStart)} – {fmtDate(timeline.rangeEnd)}</span>
        </div>
        <p class="muted text-xs chart-hint">
          Bars span each run's start to finish (or today for active titles); dots are progress events.
        </p>
        <div class="gantt-scroll">
          <div class="gantt">
            <div class="gantt-header">
              <div class="gantt-label-col"></div>
              <div class="gantt-track-col gantt-track-head">
                {#each timelineTicks as t}
                  <span
                    class="gantt-tick"
                    style={`left:${t.pos}%;transform:translateX(${t.pos === 0 ? "0" : t.pos === 100 ? "-100%" : "-50%"})`}
                  >
                    {t.label}
                  </span>
                {/each}
              </div>
            </div>
            {#each ganttBars as bar (bar.key)}
              <div class="gantt-row">
                <div class="gantt-label-col">
                  <span class="gantt-title" title={bar.title}>{bar.title}</span>
                  {#if bar.rewatch}<span class="gantt-badge">↻ {bar.number}</span>{/if}
                  <span class="gantt-kind">{kindLabel(bar.kind)}</span>
                </div>
                <div class="gantt-track-col">
                  <div
                    class="gantt-bar"
                    style={`left:${bar.left}%;width:${bar.width}%;background:${bar.color}`}
                    title={bar.tooltip}
                  ></div>
                  {#each bar.dots as d (d.key)}
                    <span
                      class={d.kind === "finished" ? "gantt-dot finished" : "gantt-dot"}
                      style={`left:${d.pos}%`}
                      title={d.title}
                    ></span>
                  {/each}
                </div>
              </div>
            {/each}
          </div>
        </div>
      </div>
    </div>
  {:else}
    <div class={timelineLoading ? "dim" : ""}>
      <div class="panel chart-panel">
        <div class="chart-head">
          <h2 class="panel-title">Progress over time</h2>
          <span class="muted text-sm">{timeline.rangeLabel}</span>
        </div>
        {#if visibleLines.length === 0}
          <div class="chart-empty muted">No titles with a known total and progress in this period yet.</div>
        {:else}
          <svg class="line-chart" viewBox={`0 0 ${SVG_W} ${SVG_H}`} role="img" aria-label="Progress over time">
            {#each [0, 25, 50, 75, 100] as pct}
              <line x1={PAD_L} x2={SVG_W - PAD_R} y1={chartY(pct)} y2={chartY(pct)} class="grid-line" />
              <text x={PAD_L - 8} y={chartY(pct) + 3} text-anchor="end" class="axis-label">{pct}%</text>
            {/each}
            {#each timelineTicks as t}
              <line
                x1={PAD_L + (t.pos / 100) * CHART_W}
                x2={PAD_L + (t.pos / 100) * CHART_W}
                y1={PAD_T}
                y2={PAD_T + CHART_H}
                class="grid-line vertical"
              />
              <text
                x={PAD_L + (t.pos / 100) * CHART_W}
                y={PAD_T + CHART_H + 18}
                text-anchor={t.pos === 0 ? "start" : t.pos === 100 ? "end" : "middle"}
                class="axis-label"
              >
                {t.label}
              </text>
            {/each}
            {#each visibleLines as s (s.key)}
              <path d={s.path} fill="none" stroke={s.color} stroke-width="2" class="series-line" />
              {#each s.circles as c (c.key)}
                <circle cx={c.x} cy={c.y} r="2.6" fill={s.color} class="series-dot">
                  <title>{c.tip}</title>
                </circle>
              {/each}
            {/each}
          </svg>
          {#if lineSeries.length > visibleLines.length}
            <p class="muted text-xs mt-2">
              Showing the {visibleLines.length} most recently active of {lineSeries.length} titles.
            </p>
          {/if}
          <div class="line-legend">
            {#each visibleLines as s (s.key)}
              <div class="legend-row">
                <span class="legend-swatch" style={`background:${s.color}`}></span>
                <span class="legend-title" title={s.title}>{s.title}</span>
                {#if s.rewatch}<span class="gantt-badge">↻ {s.number}</span>{/if}
                <span class="muted text-xs">{kindLabel(s.kind)}</span>
                <span class="legend-pct">{Math.round(s.lastPercent)}%</span>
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
  .view-tabs {
    display: inline-flex;
    gap: 0.25rem;
    padding: 0.25rem;
    margin-top: 1rem;
    border-radius: 999px;
    background: var(--panel);
  }
  .view-tab {
    background: transparent;
    border: 0;
    color: var(--muted);
    font-size: 12px;
    font-weight: 600;
    padding: 0.4rem 0.85rem;
    border-radius: 999px;
  }
  .view-tab.active {
    background: rgba(var(--accent-rgb), 0.16);
    color: var(--accent-soft);
  }
  .chart-head {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: 0.75rem;
    flex-wrap: wrap;
    margin-bottom: 0.35rem;
  }
  .chart-head .panel-title {
    margin: 0;
  }
  .chart-hint {
    margin: 0 0 0.8rem;
  }
  .gantt-scroll {
    overflow-x: auto;
    padding-bottom: 0.25rem;
  }
  .gantt {
    min-width: 640px;
  }
  .gantt-header,
  .gantt-row {
    display: flex;
    align-items: stretch;
  }
  .gantt-header {
    height: 24px;
  }
  .gantt-row {
    min-height: 36px;
    border-top: 1px solid rgba(255, 255, 255, 0.05);
  }
  .gantt-label-col {
    width: 176px;
    flex-shrink: 0;
    display: flex;
    align-items: center;
    gap: 0.35rem;
    padding-right: 0.55rem;
    overflow: hidden;
    font-size: 12px;
  }
  .gantt-title {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .gantt-badge {
    flex-shrink: 0;
    font-size: 9.5px;
    font-weight: 700;
    color: var(--accent);
    background: rgba(var(--accent-rgb), 0.13);
    border-radius: 999px;
    padding: 0.05rem 0.38rem;
  }
  .gantt-kind {
    flex-shrink: 0;
    font-size: 10px;
    color: var(--dim);
  }
  .gantt-track-col {
    position: relative;
    flex: 1;
    min-width: 0;
    background-image: linear-gradient(to right, rgba(255, 255, 255, 0.05) 1px, transparent 1px);
    background-size: 25% 100%;
  }
  .gantt-track-head {
    background-image: none;
    border-bottom: 1px solid rgba(255, 255, 255, 0.07);
  }
  .gantt-tick {
    position: absolute;
    top: 4px;
    font-size: 10px;
    color: var(--muted);
    white-space: nowrap;
  }
  .gantt-bar {
    position: absolute;
    top: 50%;
    transform: translateY(-50%);
    height: 14px;
    border-radius: 5px;
    opacity: 0.78;
  }
  .gantt-dot {
    position: absolute;
    top: 50%;
    width: 7px;
    height: 7px;
    margin-left: -3.5px;
    margin-top: -3.5px;
    border-radius: 999px;
    background: #e8edf2;
    border: 1.5px solid #10151d;
    z-index: 2;
  }
  .gantt-dot.finished {
    background: #34d399;
  }
  .line-chart {
    display: block;
    width: 100%;
    height: auto;
    margin-top: 0.4rem;
  }
  .grid-line {
    stroke: rgba(255, 255, 255, 0.07);
    stroke-width: 1;
    vector-effect: non-scaling-stroke;
  }
  .grid-line.vertical {
    stroke: rgba(255, 255, 255, 0.045);
  }
  .axis-label {
    fill: var(--muted);
    font-size: 10px;
  }
  .series-line {
    stroke-width: 2;
    stroke-linejoin: round;
    stroke-linecap: round;
    vector-effect: non-scaling-stroke;
    opacity: 0.85;
  }
  .series-dot {
    stroke: #10151d;
    stroke-width: 1;
    vector-effect: non-scaling-stroke;
  }
  .line-legend {
    display: flex;
    flex-direction: column;
    gap: 0.3rem;
    margin-top: 0.75rem;
    max-height: 190px;
    overflow-y: auto;
  }
  .legend-row {
    display: flex;
    align-items: center;
    gap: 0.45rem;
    font-size: 11.5px;
    min-width: 0;
  }
  .legend-swatch {
    width: 10px;
    height: 10px;
    border-radius: 3px;
    flex-shrink: 0;
  }
  .legend-title {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .legend-pct {
    flex-shrink: 0;
    width: 36px;
    text-align: right;
    color: var(--muted);
    font-variant-numeric: tabular-nums;
  }
</style>
