<script lang="ts">
  import { gradientFor, kindLabel } from "$lib/format";

  let {
    cover = null,
    title,
    type = null,
    class: klass = "",
  }: { cover?: string | null; title: string; type?: string | null; class?: string } = $props();
  let failed = $state(false);

  const missing = $derived(!cover || failed);
  const badge = $derived(type ? kindLabel(type) : "");
  const initial = $derived(title.trim().charAt(0).toUpperCase() || "?");

  const BADGE_TONES: Record<string, { fg: string }> = {
    movie: { fg: "#dbeafe" },
    tv: { fg: "#ccfbf1" },
    anime: { fg: "#f3e8ff" },
    manga: { fg: "#fce7f3" },
    book: { fg: "#fef3c7" },
    game: { fg: "#dcfce7" },
    comic: { fg: "#ffedd5" },
    collection: { fg: "#f1f5f9" },
    season: { fg: "#f1f5f9" },
  };
  const DEFAULT_TONE = { fg: "#e2e8f0" };
  const tone = $derived((type && BADGE_TONES[type]) || DEFAULT_TONE);

  $effect(() => {
    // reset the error flag whenever the cover URL changes
    void cover;
    failed = false;
  });
</script>

<div class="poster {klass}" style:background={missing ? gradientFor(title, type) : undefined}>
  {#if !missing}
    <img class="backdrop" src={cover} alt="" aria-hidden="true" loading="lazy" draggable="false" />
    <img class="cover" src={cover} alt="" loading="lazy" draggable="false" onerror={() => (failed = true)} />
  {:else}
    <div class="fallback" aria-hidden="true">
      <span class="initial">{initial}</span>
    </div>
  {/if}
  {#if badge}
    <span class="type-badge" style:color={tone.fg}>{badge}</span>
  {/if}
</div>

<style>
  .poster {
    position: relative;
    overflow: hidden;
    flex-shrink: 0;
    background-size: cover;
    background-position: center;
    background-color: #20242c;
    container-type: inline-size;
  }
  .poster img {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
  }
  .poster img.backdrop {
    z-index: 0;
    object-fit: cover;
    filter: blur(16px) saturate(1.15);
    transform: scale(1.15);
    opacity: 0.6;
  }
  .poster img.cover {
    z-index: 1;
    object-fit: contain;
  }
  .poster::before {
    content: "";
    position: absolute;
    inset: 0;
    z-index: 2;
    background: linear-gradient(to bottom, rgba(0, 0, 0, 0.55) 0%, transparent 28%);
    pointer-events: none;
  }
  .poster::after {
    content: "";
    position: absolute;
    inset: 0;
    z-index: 4;
    border-radius: inherit;
    box-shadow: inset 0 0 0 1px rgba(255, 255, 255, 0.05);
    pointer-events: none;
  }
  .fallback {
    position: absolute;
    inset: 0;
    z-index: 1;
    display: flex;
    align-items: center;
    justify-content: center;
  }
  .initial {
    color: rgba(226, 232, 240, 0.5);
    font-weight: 750;
    line-height: 1;
    font-size: clamp(16px, 38cqw, 64px);
    letter-spacing: -0.03em;
  }
  .type-badge {
    position: absolute;
    top: 6%;
    left: 6%;
    z-index: 3;
    max-width: 88%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    font-weight: 700;
    font-size: clamp(7px, 12cqw, 10px);
    line-height: 1.2;
    padding: 0.2em 0.5em;
    border-radius: 5px;
    background: rgba(8, 10, 14, 0.68);
    border: 1px solid rgba(255, 255, 255, 0.12);
    backdrop-filter: blur(4px);
  }
</style>
