# rciv

A personal, local-first tracker for **movies, TV, anime, manga, books and games**. Your library
stays on your device in SQLite, with native desktop and Android apps and optional sync over your
local network.

## What it does

- **Track anything you watch, read or play** — add titles from TMDB, AniList, Google Books / Open
  Library or RAWG, or add them manually.
- **Keep your place** — episode/season progress, page/chapter progress, quick `+1` logging, rewatches,
  ratings, reviews and notes.
- **Organise your library** — collections, custom seasons, personal tags, favourites, sorting,
  filters and search.
- **See your history** — a diary/timeline of what you finished and when, plus stats with charts,
  streaks, goals, a daily activity heatmap and period comparisons.
- **Use it anywhere** — desktop and Android apps; optional PC ↔ phone sync over your LAN.
- **Back up anytime** — export your whole library as JSON.

Everything is local-first: no account, no cloud, and API keys are kept in the OS keychain.

## Demo

[demo.webm](https://github.com/user-attachments/assets/5e651989-ad1d-4ecb-823d-2e4682b2c332)

## Syncing between Android and PC

While the desktop app is open, it serves sync on your local network (default port `47800`). In
**Settings → Device sync** on the desktop, copy the address, port and pairing token; on the phone,
open **Settings → Device sync**, enter them, tap **Save connection**, then **Sync now**. Both
devices must be on the same network — sync is plain HTTP over LAN, not cloud. See
[`docs/SYNC.md`](./docs/SYNC.md) for firewall tips and details.

## Quick start (development)

Prerequisites: Node 20+, Rust 1.92+ and the usual Tauri desktop dependencies for your OS (on Linux:
`webkit2gtk-4.1`, `gtk3`, `libsoup-3.0`, `librsvg2`, `openssl` and build tools).

```bash
npm install
npm run tauri dev
```

The library starts empty; use **Search** to add titles. To try the app with sample data on an
empty database (debug builds only):

```bash
RCIV_DEMO=1 npm run tauri dev
```

## Build for your platform

### Linux desktop

```bash
npm install
npm run tauri build -- --no-bundle   # binary: src-tauri/target/release/rciv
```

Run `npm run tauri build` instead if you also want installer bundles (`.deb`, AppImage, etc.).

### Windows

Build on a native Windows machine with Node 20+, Rust `stable-x86_64-pc-windows-msvc`, Visual
Studio Build Tools (Desktop development with C++) and WebView2.

```powershell
npm install
npm run tauri build
```

This produces `src-tauri\target\release\rciv.exe` plus NSIS/MSI installers under
`src-tauri\target\release\bundle\`.

### Android

You need the Android toolchain (Android Studio/SDK + NDK, JDK 17+, Rust Android targets) and a
phone with USB debugging enabled.

```bash
npm run tauri android build -- --target aarch64 --apk
adb install -r src-tauri/gen/android/app/build/outputs/apk/universal/release/app-universal-release.apk
```

The APK is at
`src-tauri/gen/android/app/build/outputs/apk/universal/release/app-universal-release.apk`.

For signing notes, release details, Windows prerequisites, icons and the Linux desktop launcher,
see [`docs/BUILDING.md`](./docs/BUILDING.md).

## API keys

**TMDB** (movies & TV) and **RAWG** (games) need free API keys, entered in **Settings → API keys**.
**AniList** (anime & manga), **Google Books** and **Open Library** (books) work without keys.
Keys are stored in the OS keychain (Android Keystore on Android).

## Documentation

- [`docs/FEATURES.md`](./docs/FEATURES.md) — detailed feature behaviour, metadata, tags and collections.
- [`docs/SYNC.md`](./docs/SYNC.md) — PC ↔ phone sync setup, firewall tips and troubleshooting.
- [`docs/BUILDING.md`](./docs/BUILDING.md) — release builds, Android signing, Windows notes and desktop entry.
- [`docs/DEVELOPMENT.md`](./docs/DEVELOPMENT.md) — dev commands, project layout, architecture notes and known limitations.
- [`design.md`](./design.md) — product/architecture design and roadmap.
- [`AGENTS.md`](./AGENTS.md) — rules for coding agents working on the repository.
