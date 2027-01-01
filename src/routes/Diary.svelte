<script lang="ts">
  import { push } from "svelte-spa-router";
  import { api, errorMessage, type DiaryItem } from "$lib/api";
  import { eventDetail, eventTitle, fmtDay, fmtWeekday, kindLabel, monthKey, monthLabel, rewatchLabel } from "$lib/format";
  import { toastError } from "$lib/toast.svelte";
  import { diaryState } from "$lib/diaryState.svelte";
  import {
    currentListScrollTop,
    rememberListPosition,
    restoreListScroll,
    takeListPosition,
  } from "$lib/listScroll";
  import Stars from "$components/Stars.svelte";
  import Poster from "$components/Poster.svelte";
  import Icon from "$components/Icon.svelte";

  const PAGE_SIZE = 50;
  let includeProgress = $state(diaryState.includeProgress);
  let items = $state<DiaryItem[]>([]);
  let total = $state(0);
  let loading = $state(true);
  let loadingMore = $state(false);
  let error = $state<string | null>(null);
  let revealed = $state<Record<string, boolean>>({});
  let loadEpoch = 0;
  let rootEl = $state<HTMLElement | null>(null);

  $effect(() => {
    diaryState.includeProgress = includeProgress;
  });

  function filterSignature(): string {
    return JSON.stringify({ includeProgress });
  }

  const initialRestore = takeListPosition("diary", filterSignature());
  let restoreHandled = false;

  $effect(() => {
    const withProgress = includeProgress;
    let restore = null;
    if (!restoreHandled && initialRestore && initialRestore.filterSig === filterSignature()) {
      restore = initialRestore;
    }
    restoreHandled = true;
    const limit = restore ? Math.max(PAGE_SIZE, restore.count) : PAGE_SIZE;
    const epoch = ++loadEpoch;
    let cancelled = false;
    loading = true;
    loadingMore = false;
    api
      .diaryPage(withProgress, limit, 0)
      .then((res) => {
        if (cancelled || epoch !== loadEpoch) return;
        items = res.items;
        total = res.total;
        error = null;
        if (restore) void restoreListScroll(rootEl, "data-diary-id", restore);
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
    if (loading || loadingMore || items.length >= total) return;
    const epoch = loadEpoch;
    loadingMore = true;
    try {
      const res = await api.diaryPage(includeProgress, PAGE_SIZE, items.length);
      if (epoch !== loadEpoch) return;
      items = [...items, ...res.items];
      total = res.total;
    } catch (e) {
      if (epoch === loadEpoch) toastError(e);
    } finally {
      if (epoch === loadEpoch) loadingMore = false;
    }
  }

  const groups = $derived.by(() => {
    const out: { key: string; items: DiaryItem[]; label: string }[] = [];
    for (const it of items) {
      const key = monthKey(it.at);
      let g = out.find((x) => x.key === key);
      if (!g) {
        g = { key, items: [], label: monthLabel(it.at) };
        out.push(g);
      }
      g.items.push(it);
    }
    return out;
  });

  function open(it: DiaryItem) {
    rememberListPosition({
      route: "diary",
      filterSig: filterSignature(),
      itemId: it.id,
      scrollTop: currentListScrollTop(),
      count: items.length,
    });
    push(`/media/${encodeURIComponent(it.mediaId)}`);
  }

  function toggleReveal(id: string) {
    revealed = { ...revealed, [id]: !revealed[id] };
  }

  async function updateRating(it: DiaryItem, value: number | null) {
    const previous = items.filter((x) => x.sessionId === it.sessionId).map((x) => [x.id, x.rating] as const);
    items = items.map((x) => (x.sessionId === it.sessionId ? { ...x, rating: value } : x));
    try {
      await api.saveReview(it.sessionId, value, it.review, it.spoiler);
    } catch (e) {
      const restore = new Map(previous);
      items = items.map((x) => (restore.has(x.id) ? { ...x, rating: restore.get(x.id) ?? null } : x));
      toastError(e);
    }
  }
</script>

<div class="fade-up diary-page" bind:this={rootEl}>
  <div class="diary-head">
    <h1 class="page-title">Diary</h1>
    <button type="button" class={includeProgress ? "chip active" : "chip"} onclick={() => (includeProgress = !includeProgress)}>
      Include progress entries
    </button>
  </div>

  {#if error}
    <div class="panel p-5 text-center mt-5">
      <p class="text-[var(--danger)]">{error}</p>
    </div>
  {:else if loading && items.length === 0}
    <div class="muted text-center py-10">Loading diary…</div>
  {:else if groups.length === 0}
    <div class="panel empty mt-5">
      <div class="empty-icon"><Icon name="diary" size={26} /></div>
      <p class="font-semibold text-lg">Nothing logged yet</p>
      <p class="muted text-sm mt-1">Finish something and it will show up here, grouped by month.</p>
      <button class="btn-amber mt-4" onclick={() => push("/library")}>Open library</button>
    </div>
  {:else}
    <div class={loading ? "dim" : ""}>
      {#each groups as group (group.key)}
        <section class="month-group">
          <h2 class="month-heading">{group.label}</h2>
          <div class="panel diary-panel">
            {#each group.items as it (it.id)}
              <div class="d-item" data-diary-id={it.id}>
                <div class="d-date" aria-label={new Date(it.at).toDateString()}>
                  <span class="d-day">{fmtDay(it.at)}</span>
                  <span class="d-wd">{fmtWeekday(it.at)}</span>
                </div>
                <button type="button" class="d-poster" onclick={() => open(it)} aria-label={it.title}>
                  <Poster cover={it.cover} title={it.title} type={it.type} class="rounded-xl w-[46px] h-[66px]" />
                </button>
                <div class="min-w-0 flex-1">
                  <div class="d-top">
                    <button type="button" class="d-title" onclick={() => open(it)}>{it.title}</button>
                    {#if it.year}<span class="d-year">{it.year}</span>{/if}
                    {#if it.rewatch && it.eventType === "finished"}
                      <span class="rewatch">↻ {rewatchLabel(it.type)}</span>
                    {/if}
                  </div>

                  {#if it.eventType === "finished"}
                    <div class="mt-1">
                      <Stars value={it.rating} editable size="0.95rem" onchange={(v) => updateRating(it, v)} />
                    </div>
                    {#if it.review}
                      <button type="button" class={it.spoiler && !revealed[it.id] ? "d-review d-review-btn blurred" : "d-review d-review-btn"} onclick={() => it.spoiler && toggleReveal(it.id)}>
                        {it.review}
                      </button>
                      {#if it.spoiler && !revealed[it.id]}
                        <button type="button" class="reveal-btn" onclick={() => toggleReveal(it.id)}>Spoiler — tap to reveal</button>
                      {/if}
                    {/if}
                  {:else}
                    <div class="d-event">
                      <span class="ev-type">{eventTitle({ type: it.eventType })}</span>
                      {#if eventDetail({ type: it.eventType, value: it.value, season: it.season, unit: it.unit })}
                        <span class="ev-detail">{eventDetail({ type: it.eventType, value: it.value, season: it.season, unit: it.unit })}</span>
                      {/if}
                    </div>
                    {#if it.note}
                      <p class="d-review d-note">“{it.note}”</p>
                    {/if}
                  {/if}
                </div>
                <span class="d-kind">{kindLabel(it.type)}</span>
              </div>
            {/each}
          </div>
        </section>
      {/each}
      {#if items.length < total}
        <div class="load-more-wrap">
          <button type="button" class="btn-ghost load-more-btn" onclick={loadMore} disabled={loadingMore || loading}>
            {loadingMore ? "Loading…" : `Load more (${items.length} of ${total})`}
          </button>
        </div>
      {/if}
    </div>
  {/if}
</div>

<style>
  .diary-page {
    width: 100%;
    max-width: 820px;
    margin: 0 auto;
  }
  .diary-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 1rem;
    flex-wrap: wrap;
  }
  .page-title {
    font-size: 24.5px;
    font-weight: 800;
    letter-spacing: -0.02em;
    margin: 0;
  }
  .month-group {
    margin-top: 1.6rem;
  }
  .month-heading {
    font-size: 13px;
    font-weight: 700;
    color: var(--muted);
    letter-spacing: 0.01em;
    margin: 0 0 0.6rem 0.25rem;
  }
  .diary-panel {
    padding: 0.35rem 1rem;
  }
  .d-item {
    display: flex;
    align-items: flex-start;
    gap: 0.9rem;
    padding: 0.9rem 0;
    border-bottom: 1px solid rgba(255, 255, 255, 0.05);
  }
  .d-item:last-child {
    border-bottom: 0;
  }
  .d-date {
    width: 34px;
    flex-shrink: 0;
    display: flex;
    flex-direction: column;
    align-items: center;
    padding-top: 0.15rem;
  }
  .d-day {
    font-size: 17.5px;
    font-weight: 750;
    line-height: 1;
  }
  .d-wd {
    font-size: 10px;
    color: var(--muted);
    text-transform: uppercase;
    letter-spacing: 0.05em;
    margin-top: 0.25rem;
  }
  .d-poster {
    background: transparent;
    border: 0;
    padding: 0;
    flex-shrink: 0;
    border-radius: 12px;
  }
  .d-top {
    display: flex;
    align-items: baseline;
    flex-wrap: wrap;
    gap: 0.5rem;
  }
  .d-title {
    background: transparent;
    border: 0;
    padding: 0;
    color: var(--text);
    font-size: 13.5px;
    font-weight: 700;
    text-align: left;
  }
  .d-title:hover {
    color: var(--accent-soft);
  }
  .d-year {
    color: var(--muted);
    font-size: 11.5px;
  }
  .rewatch {
    font-size: 10px;
    font-weight: 700;
    color: var(--accent);
    background: rgba(var(--accent-rgb), 0.13);
    border-radius: 999px;
    padding: 0.1rem 0.5rem;
  }
  .d-review {
    color: var(--text-soft);
    font-size: 12.5px;
    line-height: 1.5;
    margin: 0.45rem 0 0;
    white-space: pre-wrap;
    max-width: 70ch;
  }
  .d-review-btn {
    display: block;
    width: 100%;
    text-align: left;
    background: transparent;
    border: 0;
    padding: 0;
    font-family: inherit;
    cursor: default;
  }
  .d-note {
    font-style: italic;
    color: #c3cad5;
  }
  .reveal-btn {
    background: transparent;
    border: 0;
    color: var(--accent);
    font-size: 10.5px;
    font-weight: 600;
    padding: 0.2rem 0;
  }
  .d-event {
    display: flex;
    gap: 0.5rem;
    align-items: baseline;
    margin-top: 0.35rem;
    font-size: 11.5px;
  }
  .ev-type {
    color: var(--accent-soft);
    font-weight: 650;
  }
  .ev-detail {
    color: var(--muted);
  }
  .d-kind {
    flex-shrink: 0;
    font-size: 10.5px;
    color: var(--dim);
    padding-top: 0.2rem;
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
  .dim {
    opacity: 0.65;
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
  @media (max-width: 560px) {
    .d-kind {
      display: none;
    }
    .diary-panel {
      padding: 0.25rem 0.8rem;
    }
    .d-item {
      gap: 0.65rem;
    }
  }
</style>
