<script lang="ts">
  import type { Snippet } from "svelte";
  import type { HTMLButtonAttributes } from "svelte/elements";

  let {
    variant = "default",
    size = "sm",
    class: klass = "",
    type = "button",
    children,
    ...rest
  }: HTMLButtonAttributes & {
    variant?: "default" | "accent" | "danger";
    size?: "sm" | "md";
    children?: Snippet;
  } = $props();
</script>

<button type={type} class="outline-btn {variant} {size} {klass}" {...rest}>
  {@render children?.()}
</button>

<style>
  .outline-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 0.35rem;
    background: transparent;
    color: var(--text-soft);
    border: 1px solid rgba(255, 255, 255, 0.16);
    border-radius: 10px;
    font-family: inherit;
    font-weight: 600;
    line-height: 1.2;
    white-space: nowrap;
    cursor: pointer;
    transition:
      background 0.15s ease,
      color 0.15s ease,
      border-color 0.15s ease,
      transform 0.1s ease;
  }
  .outline-btn.sm {
    padding: 0.3rem 0.62rem;
    font-size: 11px;
  }
  .outline-btn.md {
    padding: 0.45rem 0.7rem;
    font-size: 12px;
  }
  .outline-btn:hover {
    color: var(--text);
    background: rgba(255, 255, 255, 0.06);
    border-color: rgba(255, 255, 255, 0.26);
  }
  .outline-btn:active {
    transform: scale(0.97);
  }
  .outline-btn.accent {
    color: var(--accent-soft);
    border-color: rgba(var(--accent-rgb), 0.34);
    background: rgba(var(--accent-rgb), 0.08);
  }
  .outline-btn.accent:hover {
    color: var(--accent-soft);
    background: rgba(var(--accent-rgb), 0.17);
    border-color: rgba(var(--accent-rgb), 0.48);
  }
  .outline-btn.danger {
    color: #f0b0b0;
    border-color: rgba(248, 113, 113, 0.28);
    background: rgba(248, 113, 113, 0.07);
  }
  .outline-btn.danger:hover {
    color: #fecaca;
    background: rgba(248, 113, 113, 0.17);
    border-color: rgba(248, 113, 113, 0.42);
  }
  .outline-btn:disabled {
    opacity: 0.5;
    cursor: default;
    transform: none;
  }
</style>
