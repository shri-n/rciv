<script lang="ts">
  import { api, errorMessage, type KeyStatus } from "$lib/api";
  import { toast, toastError } from "$lib/toast.svelte";
  import Icon from "$components/Icon.svelte";

  let keys = $state<KeyStatus[]>([]);
  let loadingKeys = $state(true);
  let values = $state<Record<string, string>>({});
  let saving = $state<string | null>(null);
  let exporting = $state(false);

  async function loadKeys() {
    try {
      keys = await api.keyStatus();
    } catch (e) {
      toastError(e);
    } finally {
      loadingKeys = false;
    }
  }

  $effect(() => {
    void loadKeys();
  });

  async function saveKey(provider: string) {
    const value = (values[provider] ?? "").trim();
    if (!value) {
      toast("Paste an API key first.", "error");
      return;
    }
    saving = provider;
    try {
      await api.setApiKey(provider, value);
      values = { ...values, [provider]: "" };
      await loadKeys();
      toast("API key saved in the OS keychain", "success");
    } catch (e) {
      toastError(e);
    } finally {
      saving = null;
    }
  }

  async function clearKey(provider: string) {
    saving = provider;
    try {
      await api.clearApiKey(provider);
      await loadKeys();
      toast("API key removed", "success");
    } catch (e) {
      toastError(e);
    } finally {
      saving = null;
    }
  }

  async function downloadExport() {
    if (exporting) return;
    exporting = true;
    try {
      const json = await api.exportJson();
      const blob = new Blob([json], { type: "application/json" });
      const url = URL.createObjectURL(blob);
      const a = document.createElement("a");
      const d = new Date();
      const stamp = `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
      a.href = url;
      a.download = `rciv-backup-${stamp}.json`;
      document.body.appendChild(a);
      a.click();
      a.remove();
      setTimeout(() => URL.revokeObjectURL(url), 2000);
      toast("Backup exported", "success");
    } catch (e) {
      toastError(e);
    } finally {
      exporting = false;
    }
  }
</script>

<div class="fade-up max-w-[820px]">
  <h1 class="page-title">Import / Export</h1>
  <p class="muted text-sm -mt-1">API keys, backups and data sources. Everything is stored on this device.</p>

  <section class="panel section">
    <div class="sec-head">
      <div class="sec-icon"><Icon name="key" size={19} /></div>
      <div>
        <h2>API keys</h2>
        <p>Keys are kept in your operating system’s keychain — never in the database or the repo.</p>
      </div>
    </div>

    {#if loadingKeys}
      <div class="muted text-sm py-3">Checking keychain…</div>
    {:else}
      <div class="keys">
        {#each keys as k (k.provider)}
          <div class="key-row">
            <div class="key-info">
              <div class="flex items-center gap-2 flex-wrap">
                <span class="key-name">{k.label}</span>
                {#if k.configured}
                  <span class="key-status ok"><Icon name="check" size={13} /> Configured</span>
                {:else}
                  <span class="key-status off">Not set</span>
                {/if}
                <span class="key-note">{k.note}</span>
              </div>
              <div class="key-form">
                <input
                  class="input-dark"
                  type="password"
                  placeholder={k.configured ? "Paste a new key to replace the current one" : `Paste your ${k.label} API key`}
                  bind:value={values[k.provider]}
                  autocomplete="off"
                  onkeydown={(e) => {
                    if (e.key === "Enter") saveKey(k.provider);
                  }}
                />
                <button type="button" class="btn-amber" disabled={saving === k.provider} onclick={() => saveKey(k.provider)}>
                  {saving === k.provider ? "Saving…" : "Save"}
                </button>
                {#if k.configured}
                  <button type="button" class="btn-ghost" disabled={saving === k.provider} onclick={() => clearKey(k.provider)}>
                    Clear
                  </button>
                {/if}
              </div>
            </div>
          </div>
        {/each}
      </div>
      <p class="hint">
        AniList, Google Books and Open Library need no key. Create free keys at
        <span class="mono">themoviedb.org</span> (TMDB) and <span class="mono">rawg.io</span> (RAWG).
      </p>
    {/if}
  </section>

  <section class="panel section">
    <div class="sec-head">
      <div class="sec-icon"><Icon name="download" size={19} /></div>
      <div>
        <h2>Backup</h2>
        <p>Download the whole library as a single JSON file. A backup, not a sync substitute.</p>
      </div>
    </div>
    <div class="flex items-center gap-3 flex-wrap mt-3">
      <button type="button" class="btn-amber" onclick={downloadExport} disabled={exporting}>
        <Icon name="download" size={17} /> {exporting ? "Preparing…" : "Export JSON"}
      </button>
      <span class="muted text-sm">Includes media, entries, sessions, events, lists and goals.</span>
    </div>
    <div class="notice">
      <strong>Sync is not set up yet.</strong> The database stays private on this device. Syncthing-based device sync comes later;
      until then use this export to move your library.
    </div>
  </section>

  <section class="panel section">
    <div class="sec-head">
      <div class="sec-icon"><Icon name="library" size={19} /></div>
      <div>
        <h2>Data sources &amp; attribution</h2>
        <p>Metadata is cached locally in SQLite when you search and add titles.</p>
      </div>
    </div>
    <ul class="attr">
      <li><strong>Movies &amp; TV:</strong> TMDB. This product uses the TMDB API but is not endorsed or certified by TMDB.</li>
      <li><strong>Anime &amp; Manga:</strong> AniList GraphQL API.</li>
      <li><strong>Books:</strong> Google Books API, with Open Library as the fallback.</li>
      <li><strong>Games:</strong> RAWG. Game data provided by RAWG.</li>
    </ul>
    <p class="hint">Manual entries are stored as <span class="mono">source = custom</span> and never overwritten by an adapter.</p>
  </section>
</div>

<style>
  .page-title {
    font-size: 24.5px;
    font-weight: 800;
    letter-spacing: -0.02em;
    margin: 0 0 0.3rem;
  }
  .section {
    margin-top: 1rem;
    padding: 1.15rem 1.2rem;
  }
  .sec-head {
    display: flex;
    gap: 0.8rem;
    align-items: flex-start;
  }
  .sec-icon {
    width: 38px;
    height: 38px;
    border-radius: 12px;
    background: rgba(var(--accent-rgb), 0.12);
    color: var(--accent);
    display: grid;
    place-items: center;
    flex-shrink: 0;
  }
  h2 {
    font-size: 15px;
    font-weight: 700;
    margin: 0;
  }
  .sec-head p {
    color: var(--muted);
    font-size: 12px;
    margin: 0.25rem 0 0;
    line-height: 1.45;
  }
  .keys {
    margin-top: 1rem;
    display: flex;
    flex-direction: column;
    gap: 1rem;
  }
  .key-row {
    border-top: 1px solid rgba(255, 255, 255, 0.06);
    padding-top: 0.9rem;
  }
  .key-name {
    font-weight: 700;
    font-size: 13px;
  }
  .key-note {
    color: var(--dim);
    font-size: 11px;
  }
  .key-status {
    display: inline-flex;
    align-items: center;
    gap: 0.25rem;
    font-size: 10px;
    font-weight: 700;
    border-radius: 999px;
    padding: 0.12rem 0.5rem;
    white-space: nowrap;
    flex-shrink: 0;
  }
  .key-status.ok {
    color: #6fd3bf;
    background: rgba(var(--teal-rgb), 0.15);
  }
  .key-status.off {
    color: var(--muted);
    background: var(--chip);
  }
  .key-form {
    display: flex;
    gap: 0.5rem;
    margin-top: 0.6rem;
    flex-wrap: wrap;
  }
  .key-form .input-dark {
    flex: 1;
    min-width: 200px;
    font-size: 12.5px;
    padding-top: 0.55rem;
    padding-bottom: 0.55rem;
  }
  .key-form .btn-amber,
  .key-form .btn-ghost {
    padding: 0.55rem 0.95rem;
    font-size: 12px;
  }
  .hint {
    color: var(--muted);
    font-size: 11.5px;
    line-height: 1.5;
    margin: 0.9rem 0 0;
  }
  .mono {
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
    font-size: 11px;
    color: #d5dae2;
  }
  .notice {
    margin-top: 0.95rem;
    padding: 0.75rem 0.85rem;
    border-radius: 12px;
    background: rgba(var(--accent-rgb), 0.08);
    border: 1px solid rgba(var(--accent-rgb), 0.16);
    font-size: 11.5px;
    color: #e7d8bd;
    line-height: 1.5;
  }
  .attr {
    margin: 0.9rem 0 0;
    padding: 0;
    list-style: none;
    display: flex;
    flex-direction: column;
    gap: 0.5rem;
    font-size: 12px;
    color: var(--text-soft);
    line-height: 1.5;
  }
  .attr strong {
    color: var(--text);
  }
</style>
