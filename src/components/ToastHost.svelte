<script lang="ts">
  import { dismissToast, toasts } from "$lib/toast.svelte";
  import Icon from "./Icon.svelte";
</script>

{#if toasts.length > 0}
  <div class="toast-host" aria-live="polite">
    {#each toasts as t (t.id)}
      <div class="toast-item {t.kind} fade-up">
        <span class="dot"></span>
        <span class="msg">{t.message}</span>
        <button class="close" aria-label="Dismiss" onclick={() => dismissToast(t.id)}>
          <Icon name="x" size={15} />
        </button>
      </div>
    {/each}
  </div>
{/if}

<style>
  .toast-host {
    position: fixed;
    z-index: 100;
    right: 1.25rem;
    bottom: 1.25rem;
    display: flex;
    flex-direction: column;
    gap: 0.5rem;
    max-width: min(420px, calc(100vw - 2rem));
    pointer-events: none;
  }
  .toast-item {
    pointer-events: auto;
    display: flex;
    align-items: flex-start;
    gap: 0.6rem;
    background: var(--chip);
    border: 1px solid rgba(255, 255, 255, 0.08);
    border-radius: 14px;
    padding: 0.7rem 0.8rem 0.7rem 0.9rem;
    box-shadow: 0 12px 32px rgba(0, 0, 0, 0.45);
    font-size: 0.9rem;
    line-height: 1.35;
  }
  .dot {
    width: 8px;
    height: 8px;
    border-radius: 999px;
    margin-top: 0.35rem;
    background: var(--accent);
    flex-shrink: 0;
  }
  .toast-item.error .dot {
    background: var(--danger);
  }
  .toast-item.success .dot {
    background: var(--teal);
  }
  .msg {
    flex: 1;
    color: #eef0f3;
    word-break: break-word;
  }
  .close {
    background: transparent;
    border: 0;
    color: var(--muted);
    padding: 0.1rem;
    border-radius: 6px;
    flex-shrink: 0;
  }
  .close:hover {
    color: var(--text);
  }
  @media (max-width: 767px) {
    .toast-host {
      left: max(1rem, env(safe-area-inset-left, 0px));
      right: max(1rem, env(safe-area-inset-right, 0px));
      bottom: calc(5.5rem + env(safe-area-inset-bottom, 0px));
      max-width: none;
    }
  }
</style>
