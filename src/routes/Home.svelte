<script lang="ts">
  import { push } from "svelte-spa-router";
  import {
    api,
    errorMessage,
    type ContinueItem,
    type Detail,
    type HomeView,
    type SeasonProgress,
  } from "$lib/api";
  import {
    fmtDate,
    fmtNumber,
    fromDateInput,
    rewatchLabel,
    throughActionLabel,
    todayInput,
  } from "$lib/format";
  import { toast, toastError } from "$lib/toast.svelte";
  import ContinueCard from "$components/ContinueCard.svelte";
  import DateField from "$components/DateField.svelte";
  import NoteDialog from "$components/NoteDialog.svelte";
  import OutlineButton from "$components/OutlineButton.svelte";
  import Poster from "$components/Poster.svelte";
  import Icon from "$components/Icon.svelte";

  let view = $state<HomeView | null>(null);
  let loading = $state(true);
  let error = $state<string | null>(null);
  let busyId = $state<string | null>(null);

  let noteOpen = $state(false);
  let noteTarget = $state<ContinueItem | null>(null);
  let noteBusy = $state(false);

  let throughOpen = $state(false);
  let throughTarget = $state<ContinueItem | null>(null);
  let throughDetail = $state<Detail | null>(null);
  let throughLoading = $state(false);
  let tSeason = $state(1);
  let tValue = $state(1);
  let tDate = $state(todayInput());
  let tBusy = $state(false);

  const throughSeasons = $derived(throughDetail?.progress?.seasons ?? []);
  const throughSeasonInfo = $derived(throughSeasons.find((s) => s.season === tSeason) ?? null);
  const throughUnit = $derived(
    throughDetail?.media.unit ?? throughTarget?.card.unit ?? "units",
  );
  const throughTotal = $derived(
    throughDetail?.media.total ??
      throughDetail?.progress?.total ??
      throughTarget?.card.total ??
      null,
  );
  const throughLabel = $derived(throughActionLabel(throughTarget?.card.type));

  async function load() {
    try {
      error = null;
      view = await api.home();
    } catch (e) {
      error = errorMessage(e);
    } finally {
      loading = false;
    }
  }

  $effect(() => {
    void load();
  });

  async function quick(item: ContinueItem) {
    if (busyId) return;
    busyId = item.card.id;
    try {
      if (item.quickAction === "finish") {
        await api.setStatus(item.card.id, "completed");
        toast(`Marked ${item.card.title} as watched`, "success");
      } else {
        await api.logProgress(
          item.sessionId,
          item.card.position + item.quickStep,
          item.card.positionSeason,
          null,
          null,
        );
      }
      await load();
    } catch (e) {
      toastError(e);
      await load();
    } finally {
      busyId = null;
    }
  }

  function openNote(item: ContinueItem) {
    noteTarget = item;
    noteOpen = true;
  }

  async function saveNote(text: string) {
    if (!noteTarget) return;
    noteBusy = true;
    try {
      await api.addNote(noteTarget.sessionId, text, null);
      noteOpen = false;
      toast("Note saved", "success");
      await load();
    } catch (e) {
      toastError(e);
    } finally {
      noteBusy = false;
    }
  }

  function nextSeasonValue(s: SeasonProgress): number {
    const next = s.position + 1;
    return Math.max(1, Math.min(next, s.total ?? next));
  }

  function chooseThroughSeason(s: SeasonProgress) {
    tSeason = s.season;
    tValue = nextSeasonValue(s);
  }

  async function openThrough(item: ContinueItem) {
    throughTarget = item;
    throughDetail = null;
    throughLoading = true;
    tDate = todayInput();
    tSeason = item.card.positionSeason ?? 1;
    const fallbackNext = item.card.position + 1;
    tValue = Math.max(
      0,
      Math.min(fallbackNext, item.card.total ?? fallbackNext),
    );
    throughOpen = true;
    try {
      const d = await api.detail(item.card.id);
      if (!throughOpen || throughTarget?.sessionId !== item.sessionId) return;
      throughDetail = d;
      const seasons = d.progress?.seasons ?? [];
      if (seasons.length > 0) {
        const cur =
          seasons.find((s) => s.season === d.progress?.currentSeason) ??
          seasons.find((s) => s.current) ??
          seasons[0];
        chooseThroughSeason(cur);
      } else {
        const pos = d.session?.position ?? item.card.position;
        const total = d.media.total ?? d.progress?.total ?? null;
        const next = pos + 1;
        tValue = Math.max(0, Math.min(next, total ?? next));
      }
    } catch (e) {
      if (throughOpen && throughTarget?.sessionId === item.sessionId) toastError(e);
    } finally {
      if (throughTarget?.sessionId === item.sessionId) throughLoading = false;
    }
  }

  async function saveThrough() {
    if (!throughTarget || tBusy) return;
    if (!Number.isFinite(tValue) || tValue < 0) {
      toast("Enter a valid number.", "error");
      return;
    }
    const at = fromDateInput(tDate);
    if (at == null) {
      toast("Choose a valid date.", "error");
      return;
    }
    tBusy = true;
    try {
      await api.logProgress(
        throughTarget.sessionId,
        Math.floor(tValue),
        throughSeasons.length > 0 ? tSeason : null,
        null,
        at,
      );
      throughOpen = false;
      toast("Progress updated", "success");
      await load();
    } catch (e) {
      toastError(e);
    } finally {
      tBusy = false;
    }
  }
</script>

{#if loading && !view}
  <div class="pt-10 text-center muted">Loading your library…</div>
{:else if error && !view}
  <div class="panel p-6 text-center">
    <p class="text-[var(--danger)] mb-3">{error}</p>
    <button class="btn-amber" onclick={() => { loading = true; load(); }}>Try again</button>
  </div>
{:else if view && view.libraryCount === 0}
  <div class="empty-hero fade-up">
    <div class="hero-icon"><Icon name="library" size={30} /></div>
    <h1>Start your library</h1>
    <p>
      Track the movies, shows, anime, manga, books and games you love. Everything stays on this
      device.
    </p>
    <div class="flex flex-wrap justify-center gap-2.5">
      <button class="btn-amber" onclick={() => push("/search")}>
        <Icon name="search" size={17} /> Search titles
      </button>
      <button class="btn-ghost" onclick={() => push("/search?manual=1")}>
        <Icon name="plus" size={17} /> Add manually
      </button>
    </div>
  </div>
{:else if view}
  <div class="fade-up">
    <section>
      <h1 class="page-title">Continue</h1>
      {#if view.continueItems.length === 0}
        <div class="panel empty-cont">
          <p class="muted">Nothing in progress right now.</p>
          <button class="btn-ghost" onclick={() => push("/library")}>Open library</button>
        </div>
      {:else}
        <div class="cont-list">
          {#each view.continueItems as item (item.card.id)}
            <ContinueCard
              {item}
              busy={busyId === item.card.id}
              onquick={() => quick(item)}
              onnote={() => openNote(item)}
              onthrough={() => openThrough(item)}
            />
          {/each}
        </div>
      {/if}
    </section>

    <section class="mt-9">
      <div class="flex items-center justify-between mb-3">
        <h2 class="section-title">Recently finished</h2>
        <OutlineButton onclick={() => push("/diary")}>View diary</OutlineButton>
      </div>
      {#if view.recentlyFinished.length === 0}
        <div class="panel p-5 muted text-sm">Nothing finished yet — it will show up here.</div>
      {:else}
        <div class="recent-row">
          {#each view.recentlyFinished as item (item.id)}
            <div class="recent-item">
              <button
                type="button"
                class="recent-poster-btn"
                aria-label={item.title}
                onclick={() => push(`/media/${encodeURIComponent(item.id)}`)}
              >
                <Poster cover={item.cover} title={item.title} type={item.type} class="rounded-2xl w-full aspect-[2/3]" />
              </button>
              <div class="recent-title">{item.title}</div>
              <div class="recent-meta">
                {#if item.rating != null}★ {fmtNumber(item.rating)}{/if}
                {#if item.rewatch}<span class="rewatch" title={rewatchLabel(item.type)}>↻</span>{/if}
                {#if item.finishedAt}<span class="ml-auto">{fmtDate(item.finishedAt, { month: "short", day: "numeric" })}</span>{/if}
              </div>
            </div>
          {/each}
        </div>
      {/if}
    </section>
  </div>
{/if}

<NoteDialog
  open={noteOpen}
  title={noteTarget ? `Note on ${noteTarget.card.title}` : "Add note"}
  placeholder="A thought, a quote, where you left off…"
  busy={noteBusy}
  onsave={saveNote}
  onclose={() => (noteOpen = false)}
/>

{#if throughOpen && throughTarget}
  <!-- svelte-ignore a11y_click_events_have_key_events a11y_no_noninteractive_element_interactions -->
  <div class="overlay" role="presentation" onclick={() => (throughOpen = false)} onkeydown={(e: KeyboardEvent) => { if (e.key === "Escape") throughOpen = false; }}>
    <div class="dialog panel fade-up" role="dialog" aria-modal="true" tabindex="-1" onclick={(e: MouseEvent) => e.stopPropagation()}>
      <div class="dialog-head">
        <h3>{throughLabel}</h3>
        <button type="button" class="icon-btn" aria-label="Close" onclick={() => (throughOpen = false)}>
          <Icon name="x" size={18} />
        </button>
      </div>
      <p class="muted text-sm dialog-desc">Sets your progress pointer to here. Everything before it counts as done.</p>

      {#if throughLoading}
        <p class="muted text-sm dialog-desc">Loading progress…</p>
      {:else}
        {#if throughSeasons.length > 0}
          <div class="dialog-label">Season</div>
          <div class="season-picker">
            {#each throughSeasons as s (s.season)}
              <button type="button" class={tSeason === s.season ? "chip active" : "chip"} onclick={() => chooseThroughSeason(s)}>
                S{s.season}
              </button>
            {/each}
          </div>
          <div class="dialog-label">
            Episode {throughSeasonInfo?.total ? `(of ${throughSeasonInfo.total})` : ""}
          </div>
          <input class="input-dark" type="number" min="0" max={throughSeasonInfo?.total ?? undefined} bind:value={tValue} />
          {#if throughSeasonInfo?.total}
            <button type="button" class="btn-ghost mt-2 full" onclick={() => (tValue = throughSeasonInfo!.total!)}>
              Finish season {tSeason} ({throughSeasonInfo.total} episodes)
            </button>
          {/if}
        {:else}
          <div class="dialog-label">
            Progress ({throughUnit}){throughTotal ? ` of ${throughTotal}` : ""}
          </div>
          <input class="input-dark" type="number" min="0" max={throughTotal ?? undefined} bind:value={tValue} />
        {/if}

        <div class="dialog-label">Date</div>
        <DateField bind:value={tDate} />
      {/if}

      <div class="dialog-foot">
        <button type="button" class="btn-ghost" onclick={() => (throughOpen = false)}>Cancel</button>
        <button type="button" class="btn-amber" onclick={saveThrough} disabled={tBusy || throughLoading}>
          {tBusy ? "Saving…" : "Save"}
        </button>
      </div>
    </div>
  </div>
{/if}

<style>
  .page-title {
    font-size: 24.5px;
    font-weight: 800;
    letter-spacing: -0.02em;
    margin: 0 0 1rem;
  }
  .section-title {
    font-size: 17.5px;
    font-weight: 750;
    letter-spacing: -0.01em;
    margin: 0;
  }
  .cont-list {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(300px, 1fr));
    gap: 0.8rem;
  }
  .empty-cont {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 1rem;
    padding: 1rem 1.2rem;
    flex-wrap: wrap;
  }
  .recent-row {
    display: grid;
    grid-auto-flow: column;
    grid-auto-columns: 100px;
    gap: 0.75rem;
    overflow-x: auto;
    overscroll-behavior-x: contain;
    -webkit-overflow-scrolling: touch;
    padding-bottom: 0.3rem;
  }
  .recent-item {
    min-width: 0;
  }
  .recent-poster-btn {
    display: block;
    width: 100%;
    padding: 0;
    background: transparent;
    border: 0;
  }
  .recent-poster-btn :global(.poster) {
    transition:
      transform 0.2s ease,
      box-shadow 0.2s ease;
  }
  .recent-poster-btn:hover :global(.poster) {
    transform: translateY(-3px);
    box-shadow: 0 12px 26px rgba(0, 0, 0, 0.4);
  }
  .recent-title {
    margin-top: 0.5rem;
    font-size: 11.5px;
    font-weight: 600;
    line-height: 1.3;
    overflow-wrap: anywhere;
  }
  .recent-meta {
    display: flex;
    align-items: center;
    gap: 0.4rem;
    margin-top: 0.15rem;
    color: var(--muted);
    font-size: 10.5px;
    min-height: 16px;
  }
  .rewatch {
    color: var(--accent);
  }
  .empty-hero {
    max-width: 520px;
    margin: 8vh auto 0;
    text-align: center;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 1rem;
  }
  .hero-icon {
    width: 68px;
    height: 68px;
    border-radius: 22px;
    display: grid;
    place-items: center;
    background: rgba(var(--accent-rgb), 0.12);
    color: var(--accent);
    margin-bottom: 0.25rem;
  }
  .empty-hero h1 {
    font-size: 26.5px;
    font-weight: 800;
    letter-spacing: -0.02em;
    margin: 0;
  }
  .empty-hero p {
    color: var(--muted);
    line-height: 1.55;
    margin: 0 0 0.4rem;
  }
  .overlay {
    position: fixed;
    inset: 0;
    z-index: 80;
    background: rgba(6, 8, 11, 0.66);
    backdrop-filter: blur(3px);
    display: grid;
    place-items: center;
    padding: max(1rem, env(safe-area-inset-top, 0px)) max(1rem, env(safe-area-inset-right, 0px))
      max(1rem, env(safe-area-inset-bottom, 0px)) max(1rem, env(safe-area-inset-left, 0px));
  }
  .dialog {
    width: min(440px, 100%);
    background: var(--panel);
    padding: 1.1rem;
    box-shadow: 0 24px 60px rgba(0, 0, 0, 0.5);
  }
  .dialog-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin-bottom: 0.4rem;
  }
  .dialog h3 {
    font-size: 15px;
    font-weight: 700;
    margin: 0;
  }
  .icon-btn {
    background: transparent;
    border: 0;
    color: var(--muted);
    padding: 0.25rem;
    border-radius: 8px;
  }
  .icon-btn:hover {
    color: var(--text);
    background: var(--chip);
  }
  .dialog-desc {
    margin: 0 0 0.9rem;
    line-height: 1.45;
  }
  .dialog-label {
    font-size: 10.5px;
    font-weight: 650;
    color: var(--muted);
    text-transform: uppercase;
    letter-spacing: 0.05em;
    margin: 0.8rem 0 0.4rem;
  }
  .season-picker {
    display: flex;
    flex-wrap: wrap;
    gap: 0.4rem;
  }
  .dialog .input-dark {
    font-size: 13px;
  }
  .full {
    width: 100%;
  }
  .dialog-foot {
    display: flex;
    justify-content: flex-end;
    gap: 0.5rem;
    margin-top: 1rem;
  }
</style>
