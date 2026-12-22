<script lang="ts">
  let {
    value = null,
    editable = false,
    size = "1.05rem",
    onchange,
    label = true,
  }: {
    value?: number | null;
    editable?: boolean;
    size?: string;
    onchange?: (v: number | null) => void;
    label?: boolean;
  } = $props();

  let hover = $state<number | null>(null);
  const shown = $derived(hover ?? value ?? 0);
  const pct = $derived(Math.max(0, Math.min(100, (shown / 5) * 100)));
</script>

<div class="stars-wrap" style:font-size={size}>
  <div
    class="stars"
    role={editable ? "slider" : "img"}
    aria-label="Rating"
    aria-valuemin={editable ? 0 : undefined}
    aria-valuemax={editable ? 5 : undefined}
    aria-valuenow={editable ? (value ?? 0) : undefined}
    onmouseleave={() => (hover = null)}
  >
    <span class="layer base" aria-hidden="true">★★★★★</span>
    <span class="layer fill" style:width="{pct}%" aria-hidden="true">★★★★★</span>
    {#if editable}
      <div class="hits">
        {#each Array(10) as _, i}
          <button
            type="button"
            class="hit"
            aria-label={`Rate ${(i + 1) / 2} out of 5`}
            onmouseenter={() => (hover = (i + 1) / 2)}
            onfocus={() => (hover = (i + 1) / 2)}
            onblur={() => (hover = null)}
            onclick={() => onchange?.((i + 1) / 2)}
          ></button>
        {/each}
      </div>
    {/if}
  </div>
  {#if editable && value != null && label}
    <span class="value">{value.toFixed(1)}</span>
    <button type="button" class="clear" aria-label="Clear rating" onclick={() => onchange?.(null)}>×</button>
  {:else if !editable && label && value != null}
    <span class="value">{value % 1 === 0 ? value : value.toFixed(1)}</span>
  {/if}
</div>

<style>
  .stars-wrap {
    display: inline-flex;
    align-items: center;
    gap: 0.45rem;
    line-height: 1;
  }
  .stars {
    position: relative;
    display: inline-block;
    white-space: nowrap;
    line-height: 1;
    letter-spacing: 0.06em;
  }
  .layer {
    display: inline-block;
    white-space: nowrap;
  }
  .base {
    color: #3a414d;
  }
  .fill {
    position: absolute;
    left: 0;
    top: 0;
    overflow: hidden;
    color: var(--accent);
    pointer-events: none;
  }
  .hits {
    position: absolute;
    inset: 0;
    display: flex;
    cursor: pointer;
  }
  .hit {
    flex: 1;
    background: transparent;
    border: 0;
    padding: 0;
    cursor: pointer;
  }
  .value {
    color: var(--muted);
    font-size: 0.8rem;
    font-weight: 600;
    font-variant-numeric: tabular-nums;
  }
  .clear {
    color: var(--muted);
    background: transparent;
    border: 0;
    font-size: 0.95rem;
    line-height: 1;
    padding: 0 0.15rem;
  }
  .clear:hover {
    color: var(--text);
  }
</style>
