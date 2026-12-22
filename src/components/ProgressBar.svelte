<script lang="ts">
  let { percent, height = 6, color = "var(--accent)", class: klass = "" }: { percent: number; height?: number; color?: string; class?: string } = $props();
  const clamped = $derived(Math.max(0, Math.min(100, percent || 0)));
</script>

<div class="track {klass}" style:height="{height}px">
  <div class="fill" style:width="{clamped}%" style:background={color}></div>
</div>

<style>
  .track {
    width: 100%;
    background: #2a303a;
    border-radius: 999px;
    overflow: hidden;
  }
  .fill {
    height: 100%;
    border-radius: 999px;
    transition: width 0.35s cubic-bezier(0.2, 0.8, 0.2, 1);
    min-width: 0;
  }
</style>
