<script lang="ts">
  import Icon from "$components/Icon.svelte";

  export type SearchOption = { value: string; label: string; hint?: string };
  export type SearchChoice = SearchOption & { created?: boolean; text?: string };

  let {
    value = $bindable(""),
    options,
    placeholder = "Search…",
    ariaLabel = "Search options",
    class: className = "",
    creatable = false,
    createPrefix = "Create",
    onchoose,
  }: {
    value?: string;
    options: SearchOption[];
    placeholder?: string;
    ariaLabel?: string;
    class?: string;
    creatable?: boolean;
    createPrefix?: string;
    onchoose?: (choice: SearchChoice) => void;
  } = $props();

  const listId = $props.id();

  let open = $state(false);
  let query = $state("");
  let activeIndex = $state(-1);
  let root = $state<HTMLDivElement | null>(null);
  let input = $state<HTMLInputElement | null>(null);
  let listEl = $state<HTMLDivElement | null>(null);

  const selected = $derived(options.find((o) => o.value === value) ?? null);

  const filtered = $derived.by((): SearchChoice[] => {
    const raw = query.trim();
    const q = raw.toLowerCase();
    // While the field still displays the selected title, offer every choice.
    const list: SearchChoice[] =
      !q || q === (selected?.label.toLowerCase() ?? "")
        ? [...options]
        : options.filter(
            (o) => o.label.toLowerCase().includes(q) || (o.hint ?? "").toLowerCase().includes(q),
          );
    if (
      creatable &&
      raw &&
      !options.some(
        (o) => o.label.trim().toLowerCase() === q || o.value.toLowerCase() === q,
      )
    ) {
      list.push({
        value: `__create__:${raw}`,
        label: `${createPrefix} “${raw}”`,
        hint: "New",
        created: true,
        text: raw,
      });
    }
    return list;
  });

  // Keep the closed field showing the selected title.
  $effect(() => {
    if (!open) {
      query = selected?.label ?? "";
    }
  });

  $effect(() => {
    if (!open) return;
    const onPointerDown = (e: PointerEvent) => {
      if (root && !root.contains(e.target as Node)) close();
    };
    document.addEventListener("pointerdown", onPointerDown);
    return () => document.removeEventListener("pointerdown", onPointerDown);
  });

  $effect(() => {
    if (!open || activeIndex < 0) return;
    const el = listEl?.querySelector<HTMLElement>(`[data-index="${activeIndex}"]`);
    el?.scrollIntoView({ block: "nearest" });
  });

  function close() {
    open = false;
    activeIndex = -1;
    query = selected?.label ?? "";
  }

  function choose(option: SearchChoice) {
    value = option.value;
    open = false;
    activeIndex = -1;
    query = option.created ? "" : option.label;
    input?.blur();
    onchoose?.(option);
  }

  function openList() {
    if (open) return;
    open = true;
    const idx = options.findIndex((o) => o.value === value);
    activeIndex = idx >= 0 ? idx : options.length ? 0 : -1;
  }

  function onFocus() {
    openList();
    input?.select();
  }

  function onInput(e: Event & { currentTarget: HTMLInputElement }) {
    query = e.currentTarget.value;
    if (!open) open = true;
    const match = options.find((o) => o.value === value && o.label === query);
    if (!match) value = "";
    activeIndex = filtered.length ? 0 : -1;
  }

  function onKeydown(e: KeyboardEvent) {
    if (e.key === "ArrowDown") {
      e.preventDefault();
      if (!open) {
        openList();
      } else if (filtered.length) {
        activeIndex = activeIndex < filtered.length - 1 ? activeIndex + 1 : 0;
      }
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      if (!open) {
        openList();
      } else if (filtered.length) {
        activeIndex = activeIndex > 0 ? activeIndex - 1 : filtered.length - 1;
      }
    } else if (e.key === "Enter") {
      if (open) {
        e.preventDefault();
        const pick = filtered[activeIndex] ?? (filtered.length === 1 ? filtered[0] : undefined);
        if (pick) choose(pick);
      }
    } else if (e.key === "Escape") {
      if (open) {
        e.preventDefault();
        close();
      }
    }
  }

  function toggle() {
    if (open) {
      close();
    } else {
      input?.focus();
    }
  }
</script>

<div
  class="searchable-select {className}"
  bind:this={root}
  onfocusout={(e: FocusEvent) => {
    const next = e.relatedTarget as Node | null;
    if (!next || !root?.contains(next)) close();
  }}
>
  <div class="field">
    <input
      bind:this={input}
      class="input-dark"
      type="text"
      role="combobox"
      aria-autocomplete="list"
      aria-expanded={open}
      aria-controls={listId}
      aria-activedescendant={open && activeIndex >= 0 ? `${listId}-${activeIndex}` : undefined}
      aria-label={ariaLabel}
      {placeholder}
      autocomplete="off"
      spellcheck="false"
      value={query}
      oninput={onInput}
      onfocus={onFocus}
      onkeydown={onKeydown}
    />
    <button type="button" class="select-toggle" tabindex="-1" aria-label="Toggle options" onclick={toggle}>
      <Icon name="chevron-down" size={15} />
    </button>
  </div>

  {#if open}
    <div class="menu" role="listbox" id={listId} bind:this={listEl}>
      {#if filtered.length === 0}
        <div class="empty">No matches</div>
      {:else}
        {#each filtered as option, i (option.value)}
          <button
            type="button"
            id={`${listId}-${i}`}
            data-index={i}
            role="option"
            aria-selected={option.value === value}
            class={i === activeIndex ? "option active" : option.value === value ? "option selected" : "option"}
            onmousedown={(e) => e.preventDefault()}
            onmouseenter={() => (activeIndex = i)}
            onclick={() => choose(option)}
          >
            <span class="label">{option.label}</span>
            {#if option.hint}<span class="hint">{option.hint}</span>{/if}
          </button>
        {/each}
      {/if}
    </div>
  {/if}
</div>

<style>
  .searchable-select {
    position: relative;
    flex: 1 1 180px;
    width: 100%;
    min-width: 0;
  }
  .field {
    position: relative;
    display: flex;
    align-items: center;
  }
  .field input {
    padding: 0.55rem 2.1rem 0.55rem 0.8rem;
    font-size: 12.5px;
  }
  .select-toggle {
    position: absolute;
    right: 0.3rem;
    top: 50%;
    transform: translateY(-50%);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 28px;
    height: 28px;
    padding: 0;
    border: 0;
    border-radius: 8px;
    background: transparent;
    color: var(--muted);
    cursor: pointer;
  }
  .select-toggle:hover {
    color: var(--text);
    background: rgba(255, 255, 255, 0.05);
  }
  .menu {
    position: absolute;
    top: calc(100% + 0.3rem);
    left: 0;
    right: 0;
    width: 100%;
    min-width: 100%;
    max-width: 100%;
    box-sizing: border-box;
    z-index: 40;
    max-height: 260px;
    overflow-y: auto;
    padding: 0.3rem;
    background: var(--panel-2);
    border: 1px solid var(--line);
    border-radius: 12px;
    box-shadow: 0 18px 40px rgba(0, 0, 0, 0.45);
    display: flex;
    flex-direction: column;
    gap: 1px;
  }
  .option {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.6rem;
    width: 100%;
    min-width: 0;
    box-sizing: border-box;
    padding: 0.5rem 0.6rem;
    border: 0;
    border-radius: 8px;
    background: transparent;
    color: var(--text);
    font-size: 12.5px;
    text-align: left;
    cursor: pointer;
  }
  .option.active {
    background: rgba(var(--accent-rgb), 0.14);
    color: var(--accent-soft);
  }
  .option.selected .label {
    font-weight: 650;
  }
  .label {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .hint {
    flex-shrink: 0;
    color: var(--dim);
    font-size: 11px;
  }
  .empty {
    padding: 0.6rem;
    color: var(--muted);
    font-size: 12px;
    text-align: center;
  }
</style>
