<script lang="ts">
  import { fromDateInput, toDateInput } from "$lib/format";
  import Icon from "$components/Icon.svelte";

  let { value = $bindable("") }: { value?: string } = $props();

  let picker = $state<HTMLInputElement | null>(null);

  // Native date input needs YYYY-MM-DD; the visible field shows YYYY/MM/DD.
  const pickerValue = $derived.by(() => {
    const ms = fromDateInput(value);
    if (ms == null) return "";
    const d = new Date(ms);
    return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
  });

  function openPicker() {
    const el = picker;
    if (!el) return;
    try {
      el.showPicker();
    } catch {
      el.click();
    }
  }

  function picked(e: Event & { currentTarget: HTMLInputElement }) {
    const ms = fromDateInput(e.currentTarget.value);
    if (ms != null) value = toDateInput(ms);
  }
</script>

<div class="date-field">
  <input
    class="input-dark"
    type="text"
    inputmode="numeric"
    placeholder="YYYY/MM/DD"
    autocomplete="off"
    bind:value
  />
  <button type="button" class="pick-btn" aria-label="Open calendar" title="Pick a date" onclick={openPicker}>
    <Icon name="calendar" size={16} />
  </button>
  <input
    bind:this={picker}
    class="native-picker"
    type="date"
    tabindex="-1"
    aria-hidden="true"
    value={pickerValue}
    onchange={picked}
  />
</div>

<style>
  .date-field {
    position: relative;
    display: flex;
    align-items: center;
  }
  .date-field > input[type="text"] {
    padding-right: 2.5rem;
    font-size: 13px;
  }
  .pick-btn {
    position: absolute;
    right: 0.35rem;
    top: 50%;
    transform: translateY(-50%);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 28px;
    height: 28px;
    border: 0;
    border-radius: 8px;
    background: transparent;
    color: var(--muted);
    cursor: pointer;
  }
  .pick-btn:hover {
    color: var(--accent-soft);
    background: rgba(255, 255, 255, 0.05);
  }
  .native-picker {
    position: absolute;
    right: 0.35rem;
    bottom: 0;
    width: 1px;
    height: 1px;
    opacity: 0;
    pointer-events: none;
  }
</style>
