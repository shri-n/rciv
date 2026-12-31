<script lang="ts">
  import Icon from "./Icon.svelte";

  let {
    open = false,
    title = "Add note",
    placeholder = "Write a note…",
    initial = "",
    busy = false,
    onsave,
    onclose,
  }: {
    open?: boolean;
    title?: string;
    placeholder?: string;
    initial?: string;
    busy?: boolean;
    onsave: (text: string) => void;
    onclose: () => void;
  } = $props();

  let text = $state("");
  let wasOpen = false;

  $effect(() => {
    if (open && !wasOpen) {
      text = initial;
      wasOpen = true;
    }
    if (!open) wasOpen = false;
  });

  function submit() {
    const t = text.trim();
    if (!t || busy) return;
    onsave(t);
  }
</script>

{#if open}
  <div class="overlay" role="presentation" onclick={onclose}>
    <div
      class="dialog panel fade-up"
      role="dialog"
      aria-modal="true"
      tabindex="-1"
      onclick={(e: MouseEvent) => e.stopPropagation()}
      onkeydown={(e: KeyboardEvent) => {
        if (e.key === "Escape") onclose();
        if (e.key === "Enter" && (e.metaKey || e.ctrlKey)) submit();
      }}
    >
      <div class="head">
        <h3>{title}</h3>
        <button type="button" class="icon-btn" aria-label="Close" onclick={onclose}>
          <Icon name="x" size={18} />
        </button>
      </div>
      <!-- svelte-ignore a11y_autofocus -->
      <textarea
        class="input-dark"
        rows="4"
        bind:value={text}
        {placeholder}
        autofocus
      ></textarea>
      <div class="foot">
        <button type="button" class="btn-ghost" onclick={onclose}>Cancel</button>
        <button type="button" class="btn-amber" onclick={submit} disabled={busy || !text.trim()}>
          {busy ? "Saving…" : "Save"}
        </button>
      </div>
    </div>
  </div>
{/if}

<style>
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
    width: min(460px, 100%);
    max-height: calc(100dvh - 2rem);
    overflow-y: auto;
    background: var(--panel);
    padding: 1.1rem;
    box-shadow: 0 24px 60px rgba(0, 0, 0, 0.5);
  }
  .head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin-bottom: 0.75rem;
  }
  h3 {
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
  textarea {
    resize: vertical;
    min-height: 96px;
    line-height: 1.5;
  }
  .foot {
    display: flex;
    justify-content: flex-end;
    gap: 0.5rem;
    margin-top: 0.85rem;
  }
</style>
