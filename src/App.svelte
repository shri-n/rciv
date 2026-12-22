<script lang="ts">
  import Router, { push, router } from "svelte-spa-router";
  import { routes } from "./routes";
  import ToastHost from "./components/ToastHost.svelte";
  import Icon from "./components/Icon.svelte";

  let searchText = $state("");
  let searchInput = $state<HTMLInputElement | null>(null);
  let mainEl = $state<HTMLElement | null>(null);
  const path = $derived(router.location);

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

  function submitSearch() {
    const q = searchText.trim();
    if (!q) return;
    push(`/search?q=${encodeURIComponent(q)}`);
    searchText = "";
    searchInput?.blur();
  }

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
</script>

<div class="app-shell">
  <!-- Desktop sidebar -->
  <aside class="sidebar">
    <button type="button" class="brand" onclick={() => push("/")}>rciv</button>

    <form class="search-form" onsubmit={(e) => { e.preventDefault(); submitSearch(); }}>
      <Icon name="search" size={17} class="absolute left-[10px] text-[var(--muted)] pointer-events-none" />
      <input
        bind:this={searchInput}
        bind:value={searchText}
        class="search-input"
        type="text"
        placeholder="Search movies, anime…"
        aria-label="Search"
        autocomplete="off"
        spellcheck="false"
      />
      <kbd>Ctrl K</kbd>
    </form>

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
    </nav>

    <div class="side-foot">
      <div class="foot-line">
        <span class="dot"></span>
        <span>Stored locally</span>
      </div>
      <div class="foot-sub">No sync configured yet</div>
    </div>
  </aside>

  <!-- Mobile / main column -->
  <div class="main-col">
    <header class="mobile-head">
      <button type="button" class="brand small" onclick={() => push("/")}>rciv</button>
      <form class="search-form mobile" onsubmit={(e) => { e.preventDefault(); submitSearch(); }}>
        <Icon name="search" size={17} class="absolute left-[10px] text-[var(--muted)] pointer-events-none" />
        <input
          bind:value={searchText}
          class="search-input"
          type="text"
          placeholder="Search movies, anime…"
          aria-label="Search"
          autocomplete="off"
          spellcheck="false"
        />
      </form>
    </header>

    <main class="main-scroll" bind:this={mainEl}>
      <div class="main-inner">
        <Router {routes} />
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
    width: 100%;
    background: var(--bg);
    overflow: hidden;
  }
  .sidebar {
    width: 248px;
    flex-shrink: 0;
    display: none;
    flex-direction: column;
    padding: 1.5rem 1.15rem 1.25rem;
    border-right: 1px solid rgba(255, 255, 255, 0.045);
    background: #121419;
  }
  .brand {
    background: transparent;
    border: 0;
    color: var(--accent);
    font-size: 26px;
    font-weight: 850;
    letter-spacing: -0.03em;
    padding: 0 0.45rem;
    text-align: left;
    line-height: 1;
  }
  .brand.small {
    font-size: 22px;
    padding: 0;
  }
  .search-form {
    position: relative;
    display: flex;
    align-items: center;
    margin-top: 1.6rem;
    background: var(--panel);
    border: 1px solid rgba(255, 255, 255, 0.055);
    border-radius: 13px;
    padding: 0 0.65rem 0 2.25rem;
    height: 42px;
    transition: border-color 0.15s ease;
  }
  .search-form:focus-within {
    border-color: rgba(245, 165, 36, 0.5);
  }
  .search-form.mobile {
    margin-top: 0;
    flex: 1;
    height: 40px;
    padding-right: 0.4rem;
  }
  .search-input {
    flex: 1;
    min-width: 0;
    background: transparent;
    border: 0;
    outline: none;
    color: var(--text);
    font-size: 13.5px;
    height: 100%;
  }
  .search-input::placeholder {
    color: var(--dim);
  }
  kbd {
    font-family: inherit;
    font-size: 11px;
    color: var(--dim);
    background: #232830;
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
    font-size: 15px;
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
  .side-foot {
    margin-top: auto;
    padding: 0 0.45rem;
    font-size: 12.5px;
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
    font-size: 11.5px;
  }
  .main-col {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    height: 100%;
  }
  .mobile-head {
    display: flex;
    align-items: center;
    gap: 0.9rem;
    padding: 0.85rem 1rem 0.7rem;
    border-bottom: 1px solid rgba(255, 255, 255, 0.045);
  }
  .main-scroll {
    flex: 1;
    overflow-y: auto;
    overflow-x: hidden;
    -webkit-overflow-scrolling: touch;
  }
  .main-inner {
    max-width: 1280px;
    margin: 0 auto;
    padding: 1.15rem 1rem 2.5rem;
  }
  .bottom-nav {
    display: flex;
    align-items: stretch;
    justify-content: space-around;
    border-top: 1px solid rgba(255, 255, 255, 0.07);
    background: #121419;
    padding: 0.4rem 0.25rem calc(0.4rem + env(safe-area-inset-bottom, 0px));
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
    font-size: 11.5px;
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
    .mobile-head,
    .bottom-nav {
      display: none;
    }
    .main-inner {
      padding: 2rem 2.25rem 3rem;
    }
  }
  @media (max-width: 767px) {
    .main-inner {
      padding-bottom: 1.5rem;
    }
  }
</style>
