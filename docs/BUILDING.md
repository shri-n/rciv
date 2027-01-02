# Building and packaging

Detailed build and release instructions. For the short version, see the main
[`README.md`](../README.md).

## Icons

App icons come from `src-tauri/icons/rciv-mark.svg`. After changing the mark, regenerate the desktop
and Android icon sets (this writes `src-tauri/icons/` and, when the Android project exists, the
launcher mipmaps under `src-tauri/gen/android`):

```bash
npx tauri icon src-tauri/icons/rciv-mark.svg
```

## Linux desktop

Prerequisites: Node 20+, Rust 1.92+ (Tauri 2.13 requires it), and the usual Tauri system packages
(`webkit2gtk-4.1`, `gtk3`, `libsoup-3.0`, `librsvg2`, `openssl`, build tools).

### Development

```bash
npm install
npm run tauri dev
```

Sample data on an empty database (debug builds only):

```bash
RCIV_DEMO=1 npm run tauri dev
```

The first launch creates `rciv.db` in the OS app-data directory
(`~/.local/share/dev.rciv.app/` on Linux).

### Release binary (no installer bundles)

```bash
npm run tauri build -- --no-bundle
# binary: src-tauri/target/release/rciv
```

Use `npm run tauri build` instead if you also want Linux `.deb`/AppImage/etc. bundles under
`src-tauri/target/release/bundle/`.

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

## Android

Android release APK (arm64, universal APK):

```bash
npm run tauri android build -- --target aarch64 --apk
# APK: src-tauri/gen/android/app/build/outputs/apk/universal/release/app-universal-release.apk
adb install -r src-tauri/gen/android/app/build/outputs/apk/universal/release/app-universal-release.apk
```

Prerequisites include the Android SDK/NDK (Android Studio), a JDK, Rust's Android targets, and a
connected phone with USB debugging enabled.

Release notes for Android: unsigned release APKs are produced by default, so the generated
`src-tauri/gen/android/app/build.gradle.kts` is configured to sign release builds with the local
debug keystore (lets `adb install -r` upgrade the debug app in place) and to set
`usesCleartextTraffic=true` so LAN HTTP sync works in release. That file lives under the gitignored
`src-tauri/gen/` directory — re-apply those two settings if you regenerate the Android project. For
store or public distribution, use your own release keystore instead.

## Windows

Build on a native Windows machine (or a Windows CI runner). Cross-compiling from Linux is not
supported for Tauri desktop apps because of the WebView2/MSVC toolchain.

Prerequisites:

- Node 20+ and Rust ≥ 1.92 with the `stable-x86_64-pc-windows-msvc` toolchain
  (`rustup default stable-msvc`)
- Visual Studio Build Tools with the **Desktop development with C++** workload
- WebView2 Runtime (preinstalled on Windows 10/11; the installer can bundle it)
- Git, and a Developer PowerShell / "x64 Native Tools" prompt if needed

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
