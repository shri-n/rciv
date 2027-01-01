<script lang="ts">
  import { api, type KeyStatus, type LegacyImportSummary, type LegacyRepairSummary, type SyncInfo } from "$lib/api";
  import { fmtDate } from "$lib/format";
  import { syncStore } from "$lib/sync.svelte";
  import { THEMES, setTheme, themeState } from "$lib/theme.svelte";
  import { toast, toastError } from "$lib/toast.svelte";
  import Icon from "$components/Icon.svelte";

  let keys = $state<KeyStatus[]>([]);
  let loadingKeys = $state(true);
  let values = $state<Record<string, string>>({});
  let saving = $state<string | null>(null);
  let exporting = $state(false);
  let legacyPath = $state("");
  let importingLegacy = $state(false);
  let legacyResult = $state<LegacyImportSummary | null>(null);
  let repairingLegacy = $state(false);
  let repairResult = $state<LegacyRepairSummary | null>(null);

  let sync = $state<SyncInfo | null>(null);
  let syncHost = $state("");
  let syncPort = $state("");
  let syncToken = $state("");
  let savingSync = $state(false);
  let syncing = $state(false);
  let regenerating = $state(false);

  async function loadKeys() {
    try {
      keys = await api.keyStatus();
    } catch (e) {
      toastError(e);
    } finally {
      loadingKeys = false;
    }
  }

  async function loadSync(keepForm = false) {
    try {
      const info = await api.syncInfo();
      sync = info;
      if (!keepForm) {
        syncHost = info.peerHost ?? "";
        syncPort = String(info.peerPort ?? info.port);
      }
    } catch (e) {
      toastError(e);
    }
  }

  $effect(() => {
    void loadKeys();
    void loadSync();
  });

  $effect(() => {
    // Refresh the PC's "connected phone" / last sync info when the other device syncs.
    const version = syncStore.version;
    if (version > 0) void loadSync(true);
  });

  async function savePeer() {
    const port = Number.parseInt(syncPort, 10);
    if (!syncHost.trim()) {
      toast("Enter the PC's address first.", "error");
      return;
    }
    if (!Number.isInteger(port) || port < 1 || port > 65535) {
      toast("Enter a valid port (1–65535).", "error");
      return;
    }
    if (!syncToken.trim()) {
      toast("Paste the pairing token shown on the PC.", "error");
      return;
    }
    savingSync = true;
    try {
      await api.syncSetPeer(syncHost, port, syncToken);
      syncToken = "";
      await loadSync(true);
      toast("PC connection saved", "success");
    } catch (e) {
      toastError(e);
    } finally {
      savingSync = false;
    }
  }

  async function runSync() {
    if (syncing) return;
    syncing = true;
    try {
      const outcome = await api.syncNow();
      await loadSync(true);
      toast(`Synced — sent ${outcome.sent}, received ${outcome.merged}`, "success");
    } catch (e) {
      toastError(e);
    } finally {
      syncing = false;
    }
  }

  async function clearPeer() {
    savingSync = true;
    try {
      await api.syncClearPeer();
      syncHost = "";
      syncToken = "";
      await loadSync();
      toast("Sync connection removed", "success");
    } catch (e) {
      toastError(e);
    } finally {
      savingSync = false;
    }
  }

  async function regenerateToken() {
    if (regenerating) return;
    regenerating = true;
    try {
      await api.syncRegenerateToken();
      await loadSync(true);
      toast("Pairing token regenerated — update the phone", "success");
    } catch (e) {
      toastError(e);
    } finally {
      regenerating = false;
    }
  }

  async function copyToken() {
    if (!sync?.token) return;
    try {
      await navigator.clipboard.writeText(sync.token);
      toast("Pairing token copied", "success");
    } catch {
      toast("Could not copy — select the token and copy it manually.", "error");
    }
  }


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

  async function importLegacy() {
    if (importingLegacy) return;
    importingLegacy = true;
    legacyResult = null;
    try {
      const result = await api.importLegacyMediavault(legacyPath.trim() || null);
      legacyResult = result;
      const skipped = result.skipped > 0 ? `, skipped ${result.skipped}` : "";
      toast(
        `Imported ${result.imported} titles${skipped} (${result.seasons} seasons, ${result.sessions} runs, ${result.events} events)`,
        "success",
      );
    } catch (e) {
      toastError(e);
    } finally {
      importingLegacy = false;
    }
  }

  async function repairLegacy() {
    if (repairingLegacy) return;
    repairingLegacy = true;
    repairResult = null;
    try {
      const result = await api.repairLegacySources(null);
      repairResult = result;
      toast(
        `Matched ${result.matched} of ${result.total} legacy titles to API sources` +
          (result.unmatched > 0 ? `, ${result.unmatched} unmatched` : "") +
          (result.failed > 0 ? `, ${result.failed} failed` : ""),
        result.failed > 0 ? "error" : "success",
      );
    } catch (e) {
      toastError(e);
    } finally {
      repairingLegacy = false;
    }
  }

  async function downloadExport() {
    if (exporting) return;
    exporting = true;
    try {
      const savedTo = await api.exportJsonFile();
      toast(`Backup saved to ${savedTo}`, "success");
    } catch (e) {
      toastError(e);
    } finally {
      exporting = false;
    }
  }
</script>

<div class="fade-up max-w-[820px]">
  <h1 class="page-title">Settings</h1>
  <p class="muted text-sm -mt-1">API keys, backups, themes and data sources. Everything is stored on this device.</p>

  <section class="panel section">
    <div class="sec-head">
      <div class="sec-icon"><Icon name="palette" size={19} /></div>
      <div>
        <h2>Appearance</h2>
        <p>Choose a color theme. It applies instantly and is remembered on this device.</p>
      </div>
    </div>
    <div class="theme-grid" role="group" aria-label="Theme">
      {#each THEMES as t (t.id)}
        <button
          type="button"
          class={themeState.id === t.id ? "theme-option active" : "theme-option"}
          onclick={() => setTheme(t.id)}
          title={t.description}
          aria-pressed={themeState.id === t.id}
        >
          <span
            class="theme-swatch"
            style:background={`linear-gradient(135deg, ${t.bg} 0 42%, ${t.panel} 42% 70%, ${t.accent} 70%)`}
          ></span>
          <span class="theme-copy">
            <span class="theme-option-name">{t.name}</span>
            <span class="theme-desc">{t.description}</span>
          </span>
          {#if themeState.id === t.id}
            <span class="theme-check"><Icon name="check" size={15} /></span>
          {/if}
        </button>
      {/each}
    </div>
  </section>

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
      <div class="sec-icon"><Icon name="refresh" size={19} /></div>
      <div>
        <h2>Device sync</h2>
        <p>Sync your library directly between this PC and your phone over the local network (plain HTTP, trusted networks only).</p>
      </div>
    </div>

    {#if !sync}
      <div class="muted text-sm py-3">Checking sync settings…</div>
    {:else if sync.role === "desktop"}
      <div class="sync-grid">
        <div class="sync-row">
          <span class="sync-label">This PC's address</span>
          <span class="mono sync-value">{sync.ip ?? "No LAN address found"}</span>
        </div>
        <div class="sync-row">
          <span class="sync-label">Port</span>
          <span class="mono sync-value">{sync.port}</span>
        </div>
        <div class="sync-row">
          <span class="sync-label">Pairing token</span>
          <code class="token-box">{sync.token ?? "Unavailable — check the OS keychain"}</code>
        </div>
      </div>
      <div class="flex items-center gap-2 flex-wrap mt-3">
        <button type="button" class="btn-amber" onclick={copyToken} disabled={!sync.token}>
          Copy token
        </button>
        <button type="button" class="btn-ghost" onclick={regenerateToken} disabled={regenerating}>
          {regenerating ? "Regenerating…" : "Regenerate token"}
        </button>
      </div>
      <div class="sync-device">
        {#if sync.lastDevice}
          <span class="key-status ok"><Icon name="check" size={13} /> Connected phone</span>
          <span class="sync-device-name">{sync.lastDevice.name}</span>
          <span class="muted text-sm">
            {sync.lastDevice.lastSeenAt ? `Last synced ${fmtDate(sync.lastDevice.lastSeenAt)}` : "Seen" }
          </span>
        {:else}
          <span class="key-status off">No phone connected yet</span>
          <span class="muted text-sm">The phone appears here after its first successful sync.</span>
        {/if}
      </div>
      <p class="hint">
        The sync server runs while this app is open. On the phone, enter <span class="mono">{sync.ip ?? "this PC's IP"}:{sync.port}</span>
        and the token above, then tap <strong>Sync now</strong>. If the phone cannot connect, allow port {sync.port} through this PC's firewall.
        Sync schema v{sync.schemaVersion}. Keep both devices on automatic time — conflicts are resolved by each device's clock.
      </p>
    {:else}
      <div class="sync-form">
        <label class="sync-field">
          <span class="sync-label">PC address</span>
          <input
            class="input-dark"
            type="text"
            placeholder="e.g. 192.168.1.20"
            bind:value={syncHost}
            autocomplete="off"
            autocapitalize="off"
            spellcheck="false"
          />
        </label>
        <label class="sync-field narrow">
          <span class="sync-label">Port</span>
          <input class="input-dark" type="number" min="1" max="65535" bind:value={syncPort} />
        </label>
      </div>
      <div class="key-form">
        <input
          class="input-dark"
          type="password"
          placeholder={sync.peerConfigured ? "Paste a new token to replace the saved one" : "Pairing token shown on the PC"}
          bind:value={syncToken}
          autocomplete="off"
          onkeydown={(e) => {
            if (e.key === "Enter") savePeer();
          }}
        />
        <button type="button" class="btn-ghost" onclick={savePeer} disabled={savingSync}>
          {savingSync ? "Saving…" : "Save connection"}
        </button>
        {#if sync.peerConfigured}
          <button type="button" class="btn-ghost" onclick={clearPeer} disabled={savingSync}>Remove</button>
        {/if}
      </div>
      <div class="sync-actions">
        <button type="button" class="btn-amber" onclick={runSync} disabled={syncing || !sync.peerConfigured}>
          <Icon name="refresh" size={17} /> {syncing ? "Syncing…" : "Sync now"}
        </button>
        <span class="muted text-sm">
          {#if sync.lastLocalAt}
            Last sync: {fmtDate(sync.lastLocalAt)}
          {:else}
            Never synced with the PC
          {/if}
        </span>
      </div>
      <div class="sync-device">
        {#if sync.peerConfigured}
          <span class="key-status ok"><Icon name="check" size={13} /> Connected server</span>
          <span class="sync-device-name">{sync.peerHost}:{sync.peerPort ?? sync.port}</span>
          <span class="muted text-sm">Sync schema v{sync.schemaVersion}</span>
        {:else}
          <span class="key-status off">No server connected</span>
          <span class="muted text-sm">Open Settings on the PC to see its address, port and pairing token.</span>
        {/if}
      </div>
    {/if}
    <div class="notice">
      <strong>Trusted networks only.</strong> Sync traffic is unencrypted plain HTTP. The pairing token is stored in the OS keychain.
    </div>
  </section>

  <section class="panel section">
    <div class="sec-head">
      <div class="sec-icon"><Icon name="library" size={19} /></div>
      <div>
        <h2>Legacy MediaVault import</h2>
        <p>One-time import of titles, ratings, reviews, seasons, tags and history from the old MediaVault app.</p>
      </div>
    </div>
    <div class="legacy-form">
      <label class="sync-field legacy-field">
        <span class="sync-label">Old MediaVault database path</span>
        <input
          class="input-dark"
          type="text"
          placeholder="Leave empty for ~/.config/mediavault/mediavault.db"
          bind:value={legacyPath}
          autocomplete="off"
          autocapitalize="off"
          spellcheck="false"
        />
      </label>
      <button type="button" class="btn-amber" onclick={importLegacy} disabled={importingLegacy}>
        <Icon name="download" size={17} /> {importingLegacy ? "Importing…" : "Import MediaVault DB"}
      </button>
      <button type="button" class="btn-ghost" onclick={repairLegacy} disabled={repairingLegacy}>
        <Icon name="refresh" size={17} /> {repairingLegacy ? "Matching sources…" : "Match API sources"}
      </button>
    </div>
    {#if legacyResult}
      <div class="notice">
        Imported {legacyResult.imported} titles, {legacyResult.seasons} seasons, {legacyResult.sessions} runs and {legacyResult.events} events.
        {#if legacyResult.skipped > 0}
          Skipped {legacyResult.skipped} already imported or unsupported entries.
        {/if}
      </div>
    {/if}
    {#if repairResult}
      <div class="notice">
        Matched {repairResult.matched} of {repairResult.total} legacy titles to API sources
        ({repairResult.unmatched} unmatched, {repairResult.failed} failed).
      </div>
    {/if}
    <p class="hint">
      Imported titles are stored as local <span class="mono">custom</span> entries and keep their original metadata, progress, ratings and reviews.
      The import is idempotent — running it again skips titles already imported. Export a backup first if you want a snapshot of the current library.
    </p>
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
      Backups stay on this device. Use <strong>Device sync</strong> above to keep the PC and phone library in step; a JSON backup is still useful before big changes or app updates.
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
  .theme-grid {
    margin-top: 1rem;
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(210px, 1fr));
    gap: 0.5rem;
  }
  .theme-option {
    display: flex;
    align-items: center;
    gap: 0.7rem;
    width: 100%;
    min-width: 0;
    padding: 0.65rem 0.7rem;
    border: 1px solid rgba(255, 255, 255, 0.05);
    border-radius: 13px;
    background: var(--panel-2);
    color: var(--text-soft);
    text-align: left;
    transition:
      border-color 0.15s ease,
      background 0.15s ease;
  }
  .theme-option:hover {
    background: var(--chip);
  }
  .theme-option.active {
    border-color: rgba(var(--accent-rgb), 0.55);
    background: rgba(var(--accent-rgb), 0.1);
    color: var(--text);
  }
  .theme-swatch {
    width: 30px;
    height: 30px;
    border-radius: 9px;
    flex-shrink: 0;
    box-shadow: inset 0 0 0 1px rgba(255, 255, 255, 0.14);
  }
  .theme-copy {
    display: flex;
    flex-direction: column;
    gap: 0.1rem;
    min-width: 0;
    flex: 1;
  }
  .theme-option-name {
    font-size: 12.5px;
    font-weight: 650;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .theme-desc {
    font-size: 10.5px;
    color: var(--muted);
    line-height: 1.3;
  }
  .theme-check {
    color: var(--accent);
    display: inline-flex;
    flex-shrink: 0;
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
    flex: 1 1 200px;
    min-width: 0;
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
  .legacy-form {
    margin-top: 1rem;
    display: flex;
    align-items: flex-end;
    gap: 0.6rem;
    flex-wrap: wrap;
  }
  .legacy-field {
    flex: 1 1 280px;
  }
  .legacy-form .btn-amber {
    padding: 0.55rem 0.95rem;
    font-size: 12px;
  }
  .sync-grid {
    margin-top: 1rem;
    display: flex;
    flex-direction: column;
    gap: 0.65rem;
  }
  .sync-row {
    display: flex;
    align-items: center;
    gap: 0.75rem;
    flex-wrap: wrap;
  }
  .sync-label {
    font-size: 11.5px;
    font-weight: 600;
    color: var(--muted);
    min-width: 126px;
  }
  .sync-value {
    color: var(--text);
    font-size: 12.5px;
  }
  .token-box {
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
    font-size: 11px;
    color: #d5dae2;
    background: var(--panel-2);
    border: 1px solid rgba(255, 255, 255, 0.06);
    border-radius: 9px;
    padding: 0.45rem 0.6rem;
    word-break: break-all;
    flex: 1 1 260px;
  }
  .sync-form {
    margin-top: 1rem;
    display: flex;
    gap: 0.65rem;
    flex-wrap: wrap;
  }
  .sync-field {
    display: flex;
    flex-direction: column;
    gap: 0.3rem;
    flex: 1 1 220px;
    min-width: 0;
  }
  .sync-field.narrow {
    flex: 0 1 110px;
  }
  .sync-field .input-dark {
    font-size: 12.5px;
    padding-top: 0.55rem;
    padding-bottom: 0.55rem;
  }
  .sync-device {
    display: flex;
    align-items: center;
    gap: 0.55rem;
    flex-wrap: wrap;
    margin-top: 0.9rem;
    padding: 0.65rem 0.75rem;
    border-radius: 11px;
    background: var(--panel-2);
    border: 1px solid rgba(255, 255, 255, 0.05);
  }
  .sync-device-name {
    font-size: 12.5px;
    font-weight: 650;
    color: var(--text);
  }
  .sync-actions {
    display: flex;
    align-items: center;
    gap: 0.75rem;
    flex-wrap: wrap;
    margin-top: 0.9rem;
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
