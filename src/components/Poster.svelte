<script lang="ts">
  import { gradientFor } from "$lib/format";

  let { cover = null, title, class: klass = "" }: { cover?: string | null; title: string; class?: string } = $props();
  let failed = $state(false);

  $effect(() => {
    // reset the error flag whenever the cover URL changes
    void cover;
    failed = false;
  });
</script>

<div class="poster {klass}" style:background={gradientFor(title)}>
  {#if cover && !failed}
    <img src={cover} alt="" loading="lazy" draggable="false" onerror={() => (failed = true)} />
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
  }
  .poster img {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .poster::after {
    content: "";
    position: absolute;
    inset: 0;
    border-radius: inherit;
    box-shadow: inset 0 0 0 1px rgba(255, 255, 255, 0.05);
    pointer-events: none;
  }
</style>
