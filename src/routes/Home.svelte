<script lang="ts">
  import { push } from "svelte-spa-router";
  import { api, errorMessage, type ContinueItem, type HomeView } from "$lib/api";
  import { fmtDate, fmtNumber } from "$lib/format";
  import { toast, toastError } from "$lib/toast.svelte";
  import ContinueCard from "$components/ContinueCard.svelte";
  import MediaCard from "$components/MediaCard.svelte";
  import NoteDialog from "$components/NoteDialog.svelte";
  import Poster from "$components/Poster.svelte";
  import Icon from "$components/Icon.svelte";

  let view = $state<HomeView | null>(null);
  let loading = $state(true);
  let error = $state<string | null>(null);
  let busyId = $state<string | null>(null);

  let noteOpen = $state(false);
  let noteTarget = $state<ContinueItem | null>(null);
  let noteBusy = $state(false);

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
            />
          {/each}
        </div>
      {/if}
    </section>

    <section class="mt-9">
      <div class="flex items-center justify-between mb-3">
        <h2 class="section-title">Recently finished</h2>
        <button class="link-btn" onclick={() => push("/diary")}>View diary</button>
      </div>
      {#if view.recentlyFinished.length === 0}
        <div class="panel p-5 muted text-sm">Nothing finished yet — it will show up here.</div>
      {:else}
        <div class="recent-grid">
          {#each view.recentlyFinished as item (item.id)}
            <div class="recent-item">
              <button
                type="button"
                class="recent-poster-btn"
                aria-label={item.title}
                onclick={() => push(`/media/${encodeURIComponent(item.id)}`)}
              >
                <Poster cover={item.cover} title={item.title} class="rounded-2xl w-full aspect-[2/3]" />
              </button>
              <div class="recent-title">{item.title}</div>
              <div class="recent-meta">
                {#if item.rating != null}★ {fmtNumber(item.rating)}{/if}
                {#if item.rewatch}<span class="rewatch" title="Rewatch">↻</span>{/if}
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

<style>
  .page-title {
    font-size: 28px;
    font-weight: 800;
    letter-spacing: -0.02em;
    margin: 0 0 1rem;
  }
  .section-title {
    font-size: 20px;
    font-weight: 750;
    letter-spacing: -0.01em;
    margin: 0;
  }
  .cont-list {
    display: flex;
    flex-direction: column;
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
  .link-btn {
    background: transparent;
    border: 0;
    color: var(--accent);
    font-size: 13px;
    font-weight: 600;
    padding: 0.2rem 0;
  }
  .link-btn:hover {
    text-decoration: underline;
  }
  .recent-grid {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 1rem 0.8rem;
  }
  @media (min-width: 640px) {
    .recent-grid {
      grid-template-columns: repeat(5, minmax(0, 1fr));
      gap: 1.2rem;
    }
  }
  @media (min-width: 1024px) {
    .recent-grid {
      grid-template-columns: repeat(6, minmax(0, 1fr));
    }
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
    font-size: 13px;
    font-weight: 600;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .recent-meta {
    display: flex;
    align-items: center;
    gap: 0.4rem;
    margin-top: 0.15rem;
    color: var(--muted);
    font-size: 12px;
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
    background: rgba(245, 165, 36, 0.12);
    color: var(--accent);
    margin-bottom: 0.25rem;
  }
  .empty-hero h1 {
    font-size: 30px;
    font-weight: 800;
    letter-spacing: -0.02em;
    margin: 0;
  }
  .empty-hero p {
    color: var(--muted);
    line-height: 1.55;
    margin: 0 0 0.4rem;
  }
</style>
