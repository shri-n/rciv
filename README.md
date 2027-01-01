# rciv

Personal, single-user, Letterboxd-style tracker for **movies, TV, anime, manga, books and games**.
Local-first and native (Tauri 2 + Svelte 5): SQLite, API adapters, progress roll-ups and API-key
storage all live in Rust; the frontend only renders and calls typed `invoke` commands.

> AI coding agents: read [`AGENTS.md`](./AGENTS.md) before changing anything.

## Status

This is the first working slice of the app. The Tauri app builds, launches and every screen talks
to the real Rust/SQLite backend.

**Working now**

- **Storage:** `rusqlite` (bundled SQLite, WAL) + `rusqlite_migration` running `migrations/001_init.sql`
  with the schema from `design.md` (UUID keys, soft deletes, `updated_at`, edges, entries, sessions,
  events, lists, tags, goals, local-only `meta` with a generated device id).
- **Progress model:** one pointer per session plus an event log. `+1`/`+10` quick log, *Watched
  through…*, *Finish season N*, automatic season roll-over, auto-finish at the end, rewatch sessions,
  notes, ratings (0.5–5) and reviews, pause/resume/drop, favourites.
- **Backdating:** *Mark finished* and *Watched through…* accept a date (local noon, defaults to
  today), and any timeline event can get its date changed from *My journey*. Backdated completions
  update the session's `ended_at`, Diary and Stats buckets; editing a `started`/`finished` event keeps
  `started_at`/`ended_at` in sync. `at` is the business date while `updated_at` stays wall-clock for
  sync.
- **Views:** Home (Continue + Recently finished), Search (type chips, cached results, Add,
  manual add fallback), Library (type/status/favourites filters, clicked metadata-tag filter,
  sorting, grid/list), Detail (About with clickable personal tags and imported metadata tags /
  My journey / Review / Children, segmented season bar, **Edit details**, collection membership,
  collection items and season management), Diary
  (grouped by month, optional progress entries, spoiler blur), Stats (week/month/year/all/custom,
  bars, rating distribution, top genres, metadata-tag highlights for people/studios/themes/
  languages/countries/platforms plus personal tags, avg rating by genre, release decades, rewatches,
  favorites, day streaks and a library status snapshot; **Gantt** and **Progress lines** tabs plot each
  media run over time with progress-event markers and normalized completion %, sharing the same period
  filter), Lists (manual, ranked with drag-to-reorder, pinned lists sorted to the
  top, list and item search, add/remove titles), Import / Export (JSON backup + one-time
  legacy MediaVault DB import).
- **Legacy MediaVault import:** **Import / Export → Legacy MediaVault import** imports the old
  MediaVault `mediavault.db` (`media` + `activity_log`) with metadata, posters,
  genres/credits tags, personal tags, seasons as child media + structure edges, ratings, reviews,
  progress, sessions and timeline events. A **Match API sources** pass resolves imported rows to
  real `tmdb` / `anilist` / `rawg` / `openlibrary` ids (cover-derived and API-searched), rekeys
  them to canonical ids and merges their history, so search reports them as in-library and
  refresh/reset work. Any still-local legacy rows are matched by title/year/kind during search.
  Existing rows are skipped, so re-running the import is safe.
- **Local metadata edits:** the detail view's **Edit** button lets you fix anything an adapter got
  wrong — title, year, poster URL (with live preview), total, unit, genres and overview. Edits are
  flagged in `media.edited` (migration `002_media_edits.sql`) so later search/API refreshes don't
  overwrite them; *Reset to imported data* refetches from the original source and clears the flag.
  Editing never changes the `source`, so attribution and reset keep working (manual `custom`
  entries can be edited too, but have nothing to reset to).
- **Sources** (`trait Source { search, get }`, one adapter each):
  - TMDB for movies & TV (requires API key; builds season structure on add; pulls credits, keywords,
    companies, countries, languages, certifications and external ids)
  - AniList GraphQL for anime & manga (no key; pulls studios, staff, characters, voice actors,
    thematic tags and extra scores)
  - Google Books for books (no key), with **Open Library** as automatic fallback (no key)
  - RAWG for games (requires API key; pulls platforms, stores, tags, developers, publishers, ESRB
    and series)
  - Manual `custom` entries
  - API keys are stored in the OS keychain via `keyring`, never in SQLite or the repo. On Android
    the keys are stored with the Android Keystore via `android-native-keyring-store` (keyring's
    desktop store has no Android backend).
- **Imported metadata tags:** full detail lookups save tags in `media_tags` (kind + name), separate
  from personal `tags` / `entry_tags`. The detail view groups them (Genres, Directors, Cast, Studios,
  Platforms, Authors, …) and each tag is clickable, opening the Library filtered to entries with that
  tag (`metaTag` / `metaTagKind` on `LibraryFilter`). Local metadata edits never overwrite non-genre
  imported tags; edited genres update only the `genre` tag kind. **Refresh from source** (Edit dialog)
  pulls the newer rich metadata for existing library entries; Reset restores them after local edits.
- **Personal tags:** a **Tags** action in the detail hero (and the About tab's Personal tags row)
  opens a small picker where you can add comma-separated tags and remove them; tags belong to the
  library entry (`tags` / `entry_tags`) and stay separate from imported metadata tags. Clicking a
  personal tag opens the Library filtered by `personalTag`; the backend command is `set_entry_tags`.
- **Types:** TypeScript types and typed command wrappers are generated from the Rust structs with
  `tauri-specta` into `src/lib/bindings.ts` on every debug build; `src/lib/api.ts` wraps them.
- **Parenting — collections & seasons:** any library title has a **Collection** action on its detail
  page that lists your collections with checkboxes (`3/5` roll-up counts) and lets you create a new
  collection containing it. A collection's **Children** tab adds existing titles from the library or
  creates new child titles (movie/TV/anime/manga/book/game/comic), unlinks them again, and reorders
  items by dragging them. Deleting a title from the library also removes it from its collections.
  TV/anime detail pages get an **Add season** form in **Children** (optional season number, title,
  episodes): seasons are created as custom `season` media rows linked with `structure` edges and
  behave like imported seasons (pointer, *Watched through…*, *Finish season*, auto-advance,
  auto-finish). Locally added seasons can be removed; API seasons are managed by *Reset to imported
  data*. Edges live in `edges` (`kind = 'collection' | 'structure'`, `position`, `chrono_position`),
  linking runs in a transaction and cycles are blocked with a recursive CTE. Backend commands:
  `link_child`, `unlink_child`, `reorder_collection`, `add_season`, `create_collection_with_child`,
  `create_collection_child`, `list_collections`.
- **Collection roll-up:** collection progress (`done/total` of children with entries) and status are
  derived at query time and used on library cards and the detail page. The collection timeline
  aggregates events from its children (recursively through nested collections), labelled with the
  child title. Status rules: all children completed → completed; otherwise any active child or a
  partially finished set → active; then paused → dropped → planned. A manual status override
  (`status_override`) wins over the derived status; progress always stays rolled up. Nothing is
  stored on the parent.

- **HTTP device sync (PC ↔ Android over the LAN):** desktop runs an `axum` server (`POST /sync`,
  default port `47800`, bearer pairing token in the OS keychain) while the app is open; the phone
  uses the Rust `reqwest` client via **Settings → Device sync**. Rows merge with deterministic
  UUIDv5 IDs for independently created rows (entries, tags, collection edges, list items, entry/ media
  tags) and last-write-wins by `updated_at` in one transaction with deferred foreign keys. Every
  table except local `meta` syncs, including all `media` rows and soft deletes. `sync-merged` tells
  open screens to reload. Plain HTTP on trusted networks only; keep both devices on automatic time.
  JSON backup export remains separate (sync is not a backup).

**Not done yet (on purpose)**

- Imports from Letterboxd/MAL/AniList/Goodreads, smart lists, command palette, Android init.
  Tables for lists/goals/tags exist and lists + goals + per-title personal tags are wired.

## Run it

Prerequisites: Node 20+, Rust 1.92+ (Tauri 2.13 requires it), and on Linux the usual Tauri system
packages (`webkit2gtk-4.1`, `gtk3`, `libsoup-3.0`, `librsvg2`, `openssl`, build tools).

```bash
npm install
npm run tauri dev
```

The first launch creates `rciv.db` in the OS app-data directory
(`~/.local/share/dev.rciv.app/` on Linux). The library starts empty — use **Search** to add titles
or the *Add a title manually* form at the bottom of the Search screen.

Want a populated library to play with? Seed sample data on an empty database (debug builds only):

```bash
RCIV_DEMO=1 npm run tauri dev
```

Other commands:

```bash
npm run check        # svelte-check (0 errors/warnings)
npm run build        # build the frontend (dist/)
cd src-tauri && cargo test   # backend tests (progress, seasons, lists, stats, rollups, export, sync, demo data)
npm run tauri build  # release binary + bundles (see Release builds below)
```

### Release builds

App icons come from `mockups/rciv-mark.svg`. After changing the mark, regenerate the desktop and
Android icon sets (this writes `src-tauri/icons/` and, when the Android project exists, the launcher
mipmaps under `src-tauri/gen/android`):

```bash
npx tauri icon mockups/rciv-mark.svg
```

**Desktop release binary (no installer bundles):**

```bash
npm run tauri build -- --no-bundle
# binary: src-tauri/target/release/rciv
```

Use `npm run tauri build` instead if you also want Linux `.deb`/AppImage/etc. bundles under
`src-tauri/target/release/bundle/`.

**Android release APK (arm64, universal APK):**

```bash
npm run tauri android build -- --target aarch64 --apk
# APK: src-tauri/gen/android/app/build/outputs/apk/universal/release/app-universal-release.apk
adb install -r src-tauri/gen/android/app/build/outputs/apk/universal/release/app-universal-release.apk
```

Release notes for Android: unsigned release APKs are produced by default, so the generated
`src-tauri/gen/android/app/build.gradle.kts` is configured to sign release builds with the local
debug keystore (lets `adb install -r` upgrade the debug app in place) and to set
`usesCleartextTraffic=true` so LAN HTTP sync works in release. That file lives under the gitignored
`src-tauri/gen/` directory — re-apply those two settings if you regenerate the Android project. For
store or public distribution, use your own release keystore instead.

**Windows release build (`.exe` + installers):**

Build on a native Windows machine (or a Windows CI runner). Cross-compiling from Linux is not
supported for Tauri desktop apps because of the WebView2/MSVC toolchain.

Prerequisites:
- Node 20+ and Rust ≥ 1.92 with the `stable-x86_64-pc-windows-msvc` toolchain
  (`rustup default stable-msvc`)
- Visual Studio Build Tools with the **Desktop development with C++** workload
- WebView2 Runtime (preinstalled on Windows 10/11; the installer can bundle it)
- Git, and a Developer PowerShell / “x64 Native Tools” prompt if needed

From PowerShell in the repo root:

```powershell
npm install
npm run tauri build
```

Outputs:
- Bare executable: `src-tauri\target\release\rciv.exe`
- Installers: `src-tauri\target\release\bundle\nsis\rciv_0.1.0_x64-setup.exe` (NSIS) and
  `src-tauri\target\release\bundle\msi\rciv_0.1.0_x64_en-US.msi`
- Use `npm run tauri build -- --no-bundle` if you only want `rciv.exe`.

Notes: the build is unsigned by default, so Windows SmartScreen may warn when running or installing
it — code-signing with your own certificate removes that. The desktop app's HTTP sync server, OS
keychain, and SQLite all work on Windows. For automated builds, use a GitHub Actions
`windows-latest` runner.

### Desktop entry on Linux

Install an application-menu entry that launches the release binary with the rciv icon:

```bash
# icons in all hicolor sizes (from the generated icon set)
for pair in "32x32:32x32.png" "64x64:64x64.png" "128x128:128x128.png" "256x256:128x128@2x.png" "512x512:icon.png"; do
  size=${pair%%:*}; src=${pair#*:}
  mkdir -p ~/.local/share/icons/hicolor/$size/apps
  cp "src-tauri/icons/$src" ~/.local/share/icons/hicolor/$size/apps/rciv.png
done
gtk-update-icon-cache -f -t ~/.local/share/icons/hicolor 2>/dev/null || true

cat > ~/.local/share/applications/rciv.desktop <<EOF
[Desktop Entry]
Type=Application
Version=1.0
Name=rciv
GenericName=Media Tracker
Comment=Personal, local-first tracker for movies, TV, anime, manga, books and games
Exec=$PWD/src-tauri/target/release/rciv
Icon=rciv
Terminal=false
Categories=Utility;
Keywords=movie;tv;anime;manga;book;game;tracker;library;
StartupNotify=true
StartupWMClass=rciv
EOF

update-desktop-database ~/.local/share/applications 2>/dev/null || true
kbuildsycoca6 --noincremental 2>/dev/null || true   # KDE menu cache refresh
```

Run these from the repository root so `$PWD` expands to the project path. If the launcher still
shows a stale icon, log out/in or restart the panel.

### Device sync (PC ↔ phone)

1. Open **Import / Export** (Settings) on the desktop. Under **Device sync** you'll see the PC's LAN
   address, port (default `47800`) and pairing token.
2. On the phone, open Settings → Device sync, enter the address, port and token, tap **Save
   connection**, then **Sync now**.
3. The first sync copies the whole library; later syncs send/receive only rows changed since the last
   successful sync. Sync server runs only while the desktop app is open.
4. Plain HTTP, same local network only. If the phone can't connect, allow the port through the
   desktop firewall. On Linux with ufw, prefer restricting it to your LAN subnet rather than opening
   it to every network:
   ```bash
   sudo ufw allow from 192.168.0.0/24 to any port 47800 proto tcp
   ```
   Use your own subnet if it differs. To remove the rule again when you no longer need sync:
   ```bash
   sudo ufw delete allow from 192.168.0.0/24 to any port 47800 proto tcp
   ```
   (If you used the broader `sudo ufw allow 47800/tcp`, remove it with
   `sudo ufw delete allow 47800/tcp`.) Check rules with `sudo ufw status numbered`.
   Never port-forward this port on your router. Keep both devices on automatic time (conflicts
   resolve by device clock).
5. The PC's Device sync section shows the last phone that connected (name and last sync time).

Delete the old `rciv.db` (`~/.local/share/dev.rciv.app/` on Linux) if you used a build from before
deterministic sync IDs existed.

### API keys

- **TMDB** (movies & TV) and **RAWG** (games) need free API keys. Enter them in
  **Import / Export → API keys** (on phones: the ⚙ button in the header); they go to the OS keychain
  (Android Keystore on Android).
- **AniList** (anime & manga), **Google Books** and **Open Library** (books) work without keys.
- If a required key is missing or the keychain cannot be opened, Search shows the error with a
  shortcut to Settings.
- **Export JSON** writes a timestamped `rciv-backup-*.json` to your Downloads folder (or the app's
  backups folder on older Android versions). Themes now also live in **Import / Export → Appearance**
  so they are reachable on mobile. Book search
  falls back to Open Library automatically when Google Books is unavailable/rate-limited.

## Project layout

```
src-tauri/
  migrations/001_init.sql      schema from design.md
  migrations/002_media_edits.sql  media.edited flag for locally corrected metadata
  migrations/003_list_pinned.sql  pinned lists
  migrations/004_media_tags.sql   imported metadata tags (separate from personal tags)
  migrations/005_sessions_created_at.sql  session ordering independent of rowid
  src/
    lib.rs                     Tauri setup, command registration, bindings export, state
    models.rs                  serde + specta models shared with the UI
    keys.rs                    OS keychain helpers
    api/                       Source trait + tmdb, anilist, googlebooks, openlibrary, rawg
    db/                        connection/migrations, media cache, library/detail/diary,
                               progress/sessions/events, links (collections/seasons/cycles),
                               stats/goals, lists, JSON export
    sync/                      HTTP sync protocol, LWW merge engine, desktop axum server, phone client
    commands/mod.rs            thin #[tauri::command] wrappers (one per screen/action)
    tests.rs                   backend tests (cargo test)
    demo.rs                    RCIV_DEMO sample data (debug only)
  capabilities/default.json    core:default only (no sql/http/store plugins)
  tauri.conf.json
src/
  App.svelte                   sidebar (desktop) / bottom tabs (mobile), global search, Ctrl+K
  routes/                      Home, Search, Library, Detail, Diary, Stats, Lists, ListDetail, Settings
  components/                  Poster, Stars, ProgressBar, MediaCard, ContinueCard, dialogs, toasts
  lib/
    bindings.ts                generated by tauri-specta (debug builds)
    api.ts                     typed invoke wrappers + error unwrapping
    format.ts, toast.svelte.ts helpers
  app.css                      Tailwind 4 + DaisyUI 5 custom dark "rciv" theme
```

## Notes and known limitations

- Progress for a show is `position_season` + episode pointer in `sessions`; watched counts across
  seasons are computed from the cached `season` children. Finishing the last episode/season
  auto-completes the entry; manually completing via the status menu counts the whole item.
- Episodes are not materialised as individual `media` rows yet — the structure is show › season
  (episode count), which keeps TMDB adds to one request. Episode-level rows can be added later
  without changing the pointer model.
- Stats time spent is an estimate (runtime minutes, 22 min/episode, 40 pages/hour, 60 min/chapter,
  game playtime hours).
- Ratings are stored 0–5 (half steps) and shown as stars; the rating histogram rounds to the nearest
  star.
- The window is a normal desktop window; responsive layout switches to the mobile-style bottom nav
  below 768px.
