# AGENTS.md — working on rciv

Read `README.md` for what the app does, `docs/DEVELOPMENT.md` for how to run/test and `design.md`
for the architecture and roadmap. This file is the short list of rules that are easy to get wrong.

## Architecture invariants

- **Rust does everything:** SQLite, migrations, API adapters, sync, roll-ups, stats, key storage.
  The Svelte frontend only renders and calls `invoke` through the typed wrappers in `src/lib/api.ts`.
- **No Tauri plugins** for SQL, HTTP or storage. Don't add `@tauri-apps/plugin-*` or tauri-plugin crates.
- **Frontend never sees SQL, API keys or sync state.** Don't import `@tauri-apps/api/core` outside
  `src/lib/bindings.ts` / `api.ts`.
- API keys live only in the OS keychain via `src-tauri/src/keys.rs`. Never in SQLite, env, code or logs.
- One `rusqlite` `Connection` behind `Mutex` in Tauri state (`Db`). Keep it out of `.await` points in
  async commands (lock, do DB work, drop, do network, re-lock).

## Adding or changing a Tauri command

1. Implement the logic in the right `db/` module (or `keys.rs` / `api/`), not in the command.
2. Add the thin wrapper in `src-tauri/src/commands/mod.rs` (`#[tauri::command]` + `#[specta::specta]`).
3. Register it in `collect_commands![...]` in `src-tauri/src/lib.rs`.
4. Regenerate bindings: `src/lib/bindings.ts` is exported at **runtime** by `run()` in debug builds.
   `cargo build` alone does not regenerate it — run the app once (`npm run tauri dev`, or briefly run
   `src-tauri/target/debug/rciv`). Never hand-edit `bindings.ts`.
5. Add a typed wrapper in `src/lib/api.ts` (`unwrap(commands.foo(...))`).
6. Add a Rust test in `src-tauri/src/tests.rs` covering the new DB behavior.

## Database rules

- Migrations are append-only: add `src-tauri/migrations/00N_name.sql` and register it in the
  `MIGRATIONS` slice in `src-tauri/src/db/mod.rs`. Never edit a migration that has shipped/applied.
- UUID text primary keys; `updated_at` ms timestamps; soft deletes via `deleted_at`. Every query must
  filter `deleted_at IS NULL` unless it is deliberately reading history.
- Media ids are deterministic for API sources: `{source}:{type}:{source_id}` (e.g. `tmdb:tv:1399`);
  custom rows are `custom:{type}:{uuid}`, local seasons `custom:season:{uuid}`.
- `media.data` is a JSON `MediaData` blob (`overview`, `genres`, `externalRating`, `facts`). When
  editing metadata, preserve fields you don't touch (`external_rating`, `facts`).
- **Locally edited media (`media.edited = 1`) must never be overwritten by search/API refreshes.**
  `media::upsert_draft` respects this; `upsert_draft_force` is only for the explicit
  "Reset to imported data" flow (which clears the flag).
- Everything the UI needs is computed by query: progress pointers live in `sessions`, history in
  `events`, collection progress/status in `derive_collection_rollups`. Never denormalize progress or
  derived status onto parent rows.

## Parenting (edges)

- `edges.kind = 'structure'` is show › season (API-imported or locally added seasons only).
  `edges.kind = 'collection'` is a user collection › child; collection parents have `media.type =
  'collection'`.
- Always mutate links through `src-tauri/src/db/links.rs` (`link_child`, `unlink_child`, `add_season`,
  `create_collection_*`) so transactions and the recursive-CTE cycle check stay effective. Don't
  hand-insert edges outside `demo.rs` / tests.
- API-provided seasons can't be unlinked locally (only reset re-syncs them); custom seasons are
  removed with their row when orphaned.

## Frontend conventions

- Svelte 5 runes (`$state`, `$derived`, `$props`, `$effect`); imports use the `$lib` / `$components`
  aliases (configured in `vite.config.ts` + `tsconfig.json`).
- Svelte 6 deprecation warnings are treated as noise to avoid: use
  `class={cond ? "a active" : "a"}` instead of `class:active={cond}`. Keep `npm run check` and
  `npm run build` at **0 errors and 0 warnings**.
- Scoped CSS in a component does NOT style the root of a child component (`Poster`, `Icon`,
  `ProgressBar`, …). Pass Tailwind utility classes for the child root (e.g. `class="w-[46px] h-[66px]"`),
  not a scoped selector.
- Use the shared helpers in `src/lib/format.ts` and `src/lib/toast.svelte.ts`; show backend errors via
  `toastError(e)`.
- `.blurred` for spoiler hiding is a global class in `src/app.css` (toggled from JS class expressions).

## Verify before you finish

```bash
cd src-tauri && cargo test          # backend tests (no warnings)
npm run check                       # svelte-check, must be 0 errors / 0 warnings
npm run build                       # vite production build, clean
```

- Demo data: `RCIV_DEMO=1 npm run tauri dev` (debug only, seeds only when the library has 0 entries).
  Don't commit generated databases, `dist/`, `src-tauri/target/`, `src-tauri/gen/`.
- If you change behaviour or commands, update the relevant docs (`README.md`, `docs/FEATURES.md`,
  `docs/BUILDING.md`, `docs/DEVELOPMENT.md`, `docs/SYNC.md`) alongside the code.

## Deliberately deferred

- Sync is direct HTTP over the LAN (`src-tauri/src/sync/`); deterministic IDs for independently
  created rows are required for merge safety, and ordering must never depend on SQLite `rowid`.
- Letterboxd/MAL/AniList/Goodreads imports, tags UI, smart lists, command palette, Android init.
- Toolchain: Tauri 2.13 needs Rust ≥ 1.92; Node 20+.
