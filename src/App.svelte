<script lang="ts">
  import Router, { push, router } from "svelte-spa-router";
  import { routes } from "./routes";
  import ToastHost from "./components/ToastHost.svelte";
  import Icon from "./components/Icon.svelte";
  import { trackRoute } from "$lib/nav.svelte";
  import { THEMES, setTheme, themeState } from "$lib/theme.svelte";
  import { syncStore, startSyncEvents, refreshSyncInfo } from "$lib/sync.svelte";
  import { fmtDate } from "$lib/format";

  let searchText = $state("");
  let searchKind = $state("all");
  let searchInput = $state<HTMLInputElement | null>(null);
  let mainEl = $state<HTMLElement | null>(null);
  const path = $derived(router.location);

  $effect(() => {
    const loc = path;
    const qs = router.querystring ?? "";
    trackRoute(qs ? `${loc}?${qs}` : loc);
  });

  const kinds = [
    { id: "all", label: "All" },
    { id: "movie", label: "Movies" },
    { id: "tv", label: "TV Shows" },
    { id: "anime", label: "Anime" },
    { id: "manga", label: "Manga" },
    { id: "book", label: "Books" },
    { id: "game", label: "Games" },
  ];

  const navItems = [
    { href: "/", label: "Home", icon: "home" },
    { href: "/library", label: "Library", icon: "library" },
    { href: "/diary", label: "Diary", icon: "diary" },
    { href: "/stats", label: "Stats", icon: "stats" },
    { href: "/lists", label: "Lists", icon: "lists" },
  ];

  function isActive(href: string): boolean {
    if (href === "/") return path === "/";
    return path === href || path.startsWith(href + "/");
  }

  function buildSearchUrl(q: string, k: string, manual = false): string {
    const p = new URLSearchParams();
    if (q.trim()) p.set("q", q.trim());
    if (k !== "all") p.set("kind", k);
    if (manual) p.set("manual", "1");
    return p.toString() ? `/search?${p.toString()}` : "/search";
  }

  function submitSearch() {
    const q = searchText.trim();
    if (!q) return;
    push(buildSearchUrl(q, searchKind));
    searchInput?.blur();
  }

  function setSearchKind(k: string) {
    searchKind = k;
    if (path !== "/search") return;
    const params = new URLSearchParams(router.querystring ?? "");
    const q = searchText.trim() || (params.get("q") ?? "");
    if (!q) return;
    push(buildSearchUrl(q, k, params.get("manual") === "1"));
  }

  $effect(() => {
    // keep the global search box and type filter in sync with the search URL
    const location = path;
    const qs = router.querystring ?? "";
    if (location !== "/search") return;
    const params = new URLSearchParams(qs);
    searchText = params.get("q") ?? "";
    searchKind = params.get("kind") ?? "all";
  });

  function onWindowKey(e: KeyboardEvent) {
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") {
      e.preventDefault();
      searchInput?.focus();
      searchInput?.select();
    }
  }

  $effect(() => {
    window.addEventListener("keydown", onWindowKey);
    return () => window.removeEventListener("keydown", onWindowKey);
  });

  $effect(() => {
    // scroll to top on navigation
    void path;
    if (mainEl) mainEl.scrollTop = 0;
  });

  $effect(() => {
    void refreshSyncInfo();
    return startSyncEvents();
  });

  const syncSummary = $derived.by(() => {
    const info = syncStore.info;
    if (!info) return "Local library";
    if (info.role === "desktop") {
      const host = info.ip ? `${info.ip}:${info.port}` : `port ${info.port}`;
      return `Sync server · ${host}`;
    }
    const last = info.lastLocalAt;
    return last ? `Last sync ${fmtDate(last)}` : "Not synced with PC yet";
  });
</script>

<div class="app-shell">
  <!-- Desktop sidebar -->
  <aside class="sidebar">
    <button type="button" class="brand" onclick={() => push("/")}>rciv</button>

    <nav class="side-nav" aria-label="Main">
      {#each navItems as item}
        <button type="button" class={isActive(item.href) ? "nav-item active" : "nav-item"} onclick={() => push(item.href)}>
          <Icon name={item.icon} size={19} />
          <span>{item.label}</span>
        </button>
      {/each}
      <div class="nav-sep"></div>
      <button type="button" class={isActive("/settings") ? "nav-item active" : "nav-item"} onclick={() => push("/settings")}>
        <Icon name="settings" size={19} />
        <span>Import / Export</span>
      </button>
      <div class="nav-sep"></div>
      <div class="themes" role="group" aria-label="Theme">
        <div class="themes-title">Themes</div>
        {#each THEMES as t (t.id)}
          <button
            type="button"
            class={themeState.id === t.id ? "theme-item active" : "theme-item"}
            onclick={() => setTheme(t.id)}
            title={t.description}
            aria-pressed={themeState.id === t.id}
          >
            <span
              class="theme-swatch"
              style:background={`linear-gradient(135deg, ${t.bg} 0 42%, ${t.panel} 42% 70%, ${t.accent} 70%)`}
            ></span>
            <span class="theme-name">{t.name}</span>
            {#if themeState.id === t.id}
              <span class="theme-check"><Icon name="check" size={13} /></span>
            {/if}
          </button>
        {/each}
      </div>
    </nav>

    <div class="side-foot">
      <div class="foot-line">
        <span class="dot"></span>
        <span>Stored locally</span>
      </div>
      <div class="foot-sub">{syncSummary}</div>
    </div>
  </aside>

  <!-- Mobile / main column -->
  <div class="main-col">
    <header class="top-head">
      <button type="button" class="brand small mobile-brand" onclick={() => push("/")}>rciv</button>
      <button
        type="button"
        class={isActive("/settings") ? "mobile-settings active" : "mobile-settings"}
        aria-label="Import, export, themes and API keys"
        title="Import / Export"
        onclick={() => push("/settings")}
      >
        <Icon name="settings" size={19} />
      </button>
      <div class="search-area">
        <form class="search-form" onsubmit={(e) => { e.preventDefault(); submitSearch(); }}>
          <Icon name="search" size={19} class="absolute left-[13px] text-[var(--muted)] pointer-events-none" />
          <input
            bind:this={searchInput}
            bind:value={searchText}
            class="search-input"
            type="text"
            placeholder="Search movies, TV shows, anime…"
            aria-label="Search"
            autocomplete="off"
            spellcheck="false"
          />
          <kbd>Ctrl K</kbd>
        </form>
        <div class="kind-chips" role="group" aria-label="Search type">
          {#each kinds as k}
            <button
              type="button"
              class={searchKind === k.id ? "chip active" : "chip"}
              aria-pressed={searchKind === k.id}
              onclick={() => setSearchKind(k.id)}
            >
              {k.label}
            </button>
          {/each}
        </div>
      </div>
    </header>

    <main class="main-scroll" bind:this={mainEl}>
      <div class="main-inner">
        {#key syncStore.version}
          <Router {routes} />
        {/key}
      </div>
    </main>

    <nav class="bottom-nav" aria-label="Main">
      {#each navItems as item}
        <button type="button" class={isActive(item.href) ? "bnav-item active" : "bnav-item"} onclick={() => push(item.href)}>
          <Icon name={item.icon} size={21} />
          <span>{item.label}</span>
        </button>
      {/each}
    </nav>
  </div>

  <ToastHost />
</div>

<style>
  .app-shell {
    display: flex;
    height: 100%;
    height: 100dvh;
    width: 100%;
    background: var(--bg);
    overflow: hidden;
  }
  .sidebar {
    width: 248px;
    flex-shrink: 0;
    display: none;
    flex-direction: column;
    padding: calc(1.5rem + env(safe-area-inset-top, 0px)) 1.15rem 1.25rem
      max(1.15rem, env(safe-area-inset-left, 0px));
    border-right: 1px solid rgba(255, 255, 255, 0.045);
    background: var(--sidebar);
    overflow-y: auto;
  }
  .brand {
    background: transparent;
    border: 0;
    color: var(--accent);
    font-size: 23px;
    font-weight: 850;
    letter-spacing: -0.03em;
    padding: 0 0.45rem;
    text-align: left;
    line-height: 1;
  }
  .brand.small {
    font-size: 19.5px;
    padding: 0;
  }
  .search-form {
    position: relative;
    display: flex;
    align-items: center;
    flex: 1 1 360px;
    max-width: 560px;
    min-width: 240px;
    background: var(--panel);
    border: 1px solid rgba(255, 255, 255, 0.055);
    border-radius: 14px;
    padding: 0 0.75rem 0 2.5rem;
    height: 46px;
    transition: border-color 0.15s ease;
  }
  .search-form:focus-within {
    border-color: rgba(var(--accent-rgb), 0.5);
  }
  .search-input {
    flex: 1;
    min-width: 0;
    background: transparent;
    border: 0;
    outline: none;
    color: var(--text);
    font-size: 13px;
    height: 100%;
  }
  .search-input::placeholder {
    color: var(--dim);
  }
  kbd {
    font-family: inherit;
    font-size: 10px;
    color: var(--dim);
    background: var(--chip);
    border-radius: 6px;
    padding: 2px 6px;
    white-space: nowrap;
  }
  .side-nav {
    display: flex;
    flex-direction: column;
    gap: 0.25rem;
    margin-top: 1.6rem;
  }
  .nav-item {
    display: flex;
    align-items: center;
    gap: 0.75rem;
    padding: 0.68rem 0.8rem;
    border-radius: 11px;
    background: transparent;
    border: 0;
    color: #b9c0cb;
    font-size: 13px;
    font-weight: 500;
    text-align: left;
    transition:
      background 0.15s ease,
      color 0.15s ease;
  }
  .nav-item:hover {
    background: rgba(255, 255, 255, 0.045);
    color: var(--text);
  }
  .nav-item.active {
    background: var(--panel-2);
    color: #fff;
    font-weight: 650;
  }
  .nav-sep {
    height: 1px;
    background: rgba(255, 255, 255, 0.06);
    margin: 0.75rem 0.4rem;
  }
  .themes {
    display: flex;
    flex-direction: column;
    gap: 0.15rem;
    padding: 0 0.15rem;
  }
  .themes-title {
    font-size: 10px;
    font-weight: 700;
    color: var(--dim);
    text-transform: uppercase;
    letter-spacing: 0.08em;
    padding: 0.1rem 0.55rem 0.35rem;
  }
  .theme-item {
    display: flex;
    align-items: center;
    gap: 0.55rem;
    width: 100%;
    padding: 0.35rem 0.55rem;
    border: 0;
    border-radius: 9px;
    background: transparent;
    color: var(--muted);
    font-size: 11.5px;
    font-weight: 550;
    text-align: left;
    transition:
      background 0.15s ease,
      color 0.15s ease;
  }
  .theme-item:hover {
    background: rgba(255, 255, 255, 0.045);
    color: var(--text);
  }
  .theme-item.active {
    background: var(--panel-2);
    color: var(--text);
    font-weight: 650;
  }
  .theme-swatch {
    width: 15px;
    height: 15px;
    border-radius: 5px;
    flex-shrink: 0;
    box-shadow: inset 0 0 0 1px rgba(255, 255, 255, 0.14);
  }
  .theme-name {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .theme-check {
    color: var(--accent);
    display: inline-flex;
    flex-shrink: 0;
  }
  .side-foot {
    margin-top: auto;
    padding: 0 0.45rem;
    font-size: 11px;
    color: var(--muted);
  }
  .foot-line {
    display: flex;
    align-items: center;
    gap: 0.45rem;
  }
  .dot {
    width: 7px;
    height: 7px;
    border-radius: 999px;
    background: var(--teal);
    display: inline-block;
  }
  .foot-sub {
    color: var(--dim);
    margin-top: 0.25rem;
    font-size: 10px;
  }
  .main-col {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    height: 100%;
  }
  .top-head {
    display: flex;
    align-items: center;
    gap: 0.9rem;
    padding: calc(0.85rem + env(safe-area-inset-top, 0px)) max(1rem, env(safe-area-inset-right, 0px))
      0.7rem max(1rem, env(safe-area-inset-left, 0px));
    border-bottom: 1px solid rgba(255, 255, 255, 0.045);
  }
  .search-area {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: row;
    align-items: center;
    flex-wrap: wrap;
    gap: 0.6rem;
  }
  .kind-chips {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.4rem;
    flex-shrink: 0;
  }
  .kind-chips .chip {
    padding: 0.42rem 0.82rem;
    font-size: 0.85rem;
  }
  .mobile-brand {
    align-self: flex-start;
    padding-top: 0.55rem;
  }
  .mobile-settings {
    display: none;
    align-items: center;
    justify-content: center;
    width: 38px;
    height: 38px;
    flex-shrink: 0;
    border: 0;
    border-radius: 12px;
    background: var(--chip);
    color: var(--text-soft);
    transition:
      background 0.15s ease,
      color 0.15s ease;
  }
  .mobile-settings:active {
    background: var(--chip-hover);
  }
  .mobile-settings.active {
    background: rgba(var(--accent-rgb), 0.16);
    color: var(--accent-soft);
  }
  .main-scroll {
    flex: 1;
    overflow-y: auto;
    overflow-x: hidden;
    -webkit-overflow-scrolling: touch;
  }
  .main-inner {
    width: 100%;
    margin: 0 auto;
    padding: 1.15rem max(1rem, env(safe-area-inset-right, 0px)) 2.5rem
      max(1rem, env(safe-area-inset-left, 0px));
  }
  .bottom-nav {
    display: flex;
    align-items: stretch;
    justify-content: space-around;
    border-top: 1px solid rgba(255, 255, 255, 0.07);
    background: var(--sidebar);
    padding: 0.4rem max(0.25rem, env(safe-area-inset-right, 0px))
      calc(0.4rem + env(safe-area-inset-bottom, 0px)) max(0.25rem, env(safe-area-inset-left, 0px));
  }
  .bnav-item {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 0.2rem;
    background: transparent;
    border: 0;
    color: var(--muted);
    font-size: 10px;
    font-weight: 500;
    padding: 0.35rem 0;
    border-radius: 10px;
  }
  .bnav-item.active {
    color: var(--accent);
  }
  @media (min-width: 768px) {
    .sidebar {
      display: flex;
    }
    .bottom-nav,
    .mobile-brand,
    .mobile-settings {
      display: none;
    }
    .top-head {
      padding: 0.85rem 1.75rem 0.75rem;
    }
    .search-area {
      width: 100%;
    }
    .main-inner {
      padding: 1.35rem 1.75rem 2.5rem;
    }
  }
  @media (max-width: 767px) {
    .top-head {
      flex-wrap: wrap;
      align-items: center;
      gap: 0.55rem;
      padding: calc(0.65rem + env(safe-area-inset-top, 0px)) max(1rem, env(safe-area-inset-right, 0px))
        0.65rem max(1rem, env(safe-area-inset-left, 0px));
    }
    .mobile-brand {
      align-self: center;
      padding-top: 0;
      font-size: 18px;
    }
    .mobile-settings {
      display: inline-flex;
      margin-left: auto;
    }
    .search-area {
      order: 3;
      flex: 1 0 100%;
      flex-direction: column;
      align-items: stretch;
      flex-wrap: nowrap;
      gap: 0.5rem;
    }
    .search-form {
      flex: 1 1 auto;
      width: 100%;
      max-width: none;
      min-width: 0;
      height: 42px;
    }
    .search-form kbd {
      display: none;
    }
    .kind-chips {
      width: 100%;
      min-width: 0;
      flex-wrap: nowrap;
      justify-content: flex-start;
      overflow-x: auto;
      overscroll-behavior-x: contain;
      -webkit-overflow-scrolling: touch;
      scrollbar-width: none;
      padding-bottom: 2px;
    }
    .kind-chips::-webkit-scrollbar {
      display: none;
    }
    .kind-chips .chip {
      flex-shrink: 0;
      padding: 0.34rem 0.72rem;
      font-size: 0.8rem;
    }
    .main-inner {
      padding-bottom: calc(1.5rem + env(safe-area-inset-bottom, 0px));
    }
  }
</style>
