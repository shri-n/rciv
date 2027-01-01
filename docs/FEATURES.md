# Features

Detailed behaviour for rciv's current feature set.

## Progress model

One pointer per session plus an event log. Supports `+1`/`+10` quick log, *Watched through…*,
*Finish season N*, automatic season roll-over, auto-finish at the end, rewatch sessions, notes,
ratings (0.5–5) and reviews, pause/resume/drop, and favourites.

## Backdating and event editing

*Mark finished* and *Watched through…* accept a date (local noon, defaults to today), and any
timeline event can get its date changed from *My journey*. Progress events can be edited
(value/date) and notes can be edited (text/date); any event can be deleted. Editing or removing an
event recalculates the session pointer, start/finish dates and status, and only the latest
session's status is reflected on the entry. Timeline order follows each event's action creation
time (`events.created_at`) while `at` is the business/display date and `updated_at` stays
wall-clock for sync. Backdated completions update the session's `ended_at`, Diary and Stats
buckets; editing a `started`/`finished` event keeps `started_at`/`ended_at` in sync.

## Views

- **Home:** Continue + Recently finished.
- **Search:** type chips, cached results, Add, manual add fallback.
- **Library:** type/status/favourites filters, searchable collection and personal-tag selects,
  clicked metadata-tag filter, sorting, grid/list; returning from a detail view restores the
  previously opened item's scroll position.
- **Detail:** About with clickable personal tags and imported metadata tags / My journey / Review /
  Children, segmented season bar, **Edit details**, collection membership, collection items and
  season management.
- **Diary:** grouped by month, optional progress entries, spoiler blur, remembers the open item
  when returning from a detail view.
- **Stats:** week/month/year/all/custom periods, previous-period deltas, finish bars, daily
  activity heatmap, top-rated and most-rewatched titles, rating distribution, top genres,
  metadata-tag highlights for people/studios/themes/languages/countries/platforms plus personal
  tags, avg rating by genre, release decades, rewatches, favorites, day streaks, derived
  highlights such as completion rate/avg per bucket/busiest period, and a library status snapshot.
- **Lists:** manual, ranked with drag-to-reorder, pinned lists sorted to the top, list and item
  search, add/remove titles.
- **Import / Export:** JSON backup.

## Metadata editing

The detail view's **Edit** button lets you fix anything an adapter got wrong — title, year, poster
URL (with live preview), total, unit, genres and overview. Edits are flagged in `media.edited`
(migration `002_media_edits.sql`) so later search/API refreshes don't overwrite them; *Reset to
imported data* refetches from the original source and clears the flag. Editing never changes the
`source`, so attribution and reset keep working (manual `custom` entries can be edited too, but
have nothing to reset to).

## Sources

`trait Source { search, get }`, one adapter each:

- **TMDB** for movies & TV (requires API key; builds season structure on add; pulls credits,
  keywords, companies, countries, languages, certifications and external ids)
- **AniList** GraphQL for anime & manga (no key; pulls studios, staff, characters, voice actors,
  thematic tags and extra scores)
- **Google Books** for books (no key), with **Open Library** as automatic fallback (no key)
- **RAWG** for games (requires API key; pulls platforms, stores, tags, developers, publishers, ESRB
  and series)
- **Manual `custom` entries**

API keys are stored in the OS keychain via `keyring`, never in SQLite or the repo. On Android the
keys are stored with the Android Keystore via `android-native-keyring-store` (keyring's desktop
store has no Android backend).

## Imported metadata tags

Full detail lookups save tags in `media_tags` (kind + name), separate from personal `tags` /
`entry_tags`. The detail view groups them (Genres, Directors, Cast, Studios, Platforms, Authors, …)
and each tag is clickable, opening the Library filtered to entries with that tag (`metaTag` /
`metaTagKind` on `LibraryFilter`). Personal tags and collections can also be picked directly from
the Library toolbar; `LibraryFilter.collectionId` filters by collection (including nested
collections). Local metadata edits never overwrite non-genre imported tags; edited genres update
only the `genre` tag kind. **Refresh from source** (Edit dialog) pulls the newer rich metadata for
existing library entries; Reset restores them after local edits.

## Personal tags

A **Tags** action in the detail hero (and the About tab's Personal tags row) opens a search-or-create
picker: existing personal tags are suggested, choosing one reuses it, and typing a new name creates
and attaches it; attached tags can be removed. Tag names live in the shared `tags` table while
attachments belong to each library entry (`entry_tags`), separate from imported metadata tags.
Clicking a personal tag opens the Library filtered by `personalTag`; the backend command is
`set_entry_tags`.

## Types

TypeScript types and typed command wrappers are generated from the Rust structs with `tauri-specta`
into `src/lib/bindings.ts` on every debug build; `src/lib/api.ts` wraps them.

## Collections and seasons

Any library title has a **Collection** action on its detail page that shows attached collections
(with roll-up counts and remove buttons) and a search-or-create picker: choosing an existing
collection links it, while typing a new name creates a new collection containing the title. A
collection's **Children** tab adds existing titles from the library or creates new child titles
(movie/TV/anime/manga/book/game/comic), unlinks them again, and reorders items by dragging them.
Deleting a title from the library also removes it from its collections.

TV/anime detail pages get an **Add season** form in **Children** (optional season number, title,
episodes): seasons are created as custom `season` media rows linked with `structure` edges and
behave like imported seasons (pointer, *Watched through…*, *Finish season*, auto-advance,
auto-finish). Locally added seasons can be removed; API seasons are managed by *Reset to imported
data*. Edges live in `edges` (`kind = 'collection' | 'structure'`, `position`, `chrono_position`),
linking runs in a transaction and cycles are blocked with a recursive CTE. Backend commands:
`link_child`, `unlink_child`, `reorder_collection`, `add_season`, `create_collection_with_child`,
`create_collection_child`, `list_collections`.

### Collection roll-up

Collection progress (`done/total` of children with entries) and status are derived at query time
and used on library cards and the detail page. The collection timeline aggregates events from its
children (recursively through nested collections), labelled with the child title. Status rules: all
children completed → completed; otherwise any active child or a partially finished set → active;
then paused → dropped → planned. A manual status override (`status_override`) wins over the derived
status; progress always stays rolled up. Nothing is stored on the parent.

## Device sync

PC ↔ Android sync over the LAN is covered in [`SYNC.md`](./SYNC.md).

## Not done yet

Imports from Letterboxd/MAL/AniList/Goodreads, smart lists, command palette, and Android
initialization are intentionally deferred. Tables for lists/goals/tags exist and lists + goals +
per-title personal tags are wired.
