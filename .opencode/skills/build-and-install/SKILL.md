---
name: build-and-install
description: Build the rciv desktop app without installer bundles, build the Android release APK, and install it on a connected phone with adb.
---

# Build and install

Use this skill when asked to build the app without bundles and deploy the Android APK to a connected phone.

Run all commands from the repository root.

## 1. Check the phone first

```bash
adb devices
```

- The phone must be listed as `device`.
- If it shows `unauthorized`, ask the user to unlock the phone and accept the USB debugging prompt, then re-run `adb devices`.
- If it shows `offline`, ask the user to reconnect/unlock it.
- If multiple devices are connected, pick the intended serial and use `adb -s <serial>` for the install step.
- If no device is connected, stop and tell the user to connect a phone with USB debugging enabled.

## 2. Build the desktop app without bundles

```bash
npm run tauri build -- --no-bundle
```

Output binary:

```text
src-tauri/target/release/rciv
```

Do not omit `--no-bundle`; this command is specifically for building without `.deb`/AppImage/etc. installers.

## 3. Build the Android release APK

```bash
npm run tauri android build -- --target aarch64 --apk
```

Output APK:

```text
src-tauri/gen/android/app/build/outputs/apk/universal/release/app-universal-release.apk
```

Notes:
- `--apk` builds the APK without producing an Android App Bundle (`.aab`).
- Release Android builds rely on the local debug-keystore signing config and `usesCleartextTraffic=true` in `src-tauri/gen/android/app/build.gradle.kts`. Those settings live under the gitignored `src-tauri/gen/` directory; if the Android project was regenerated, re-apply them as documented in `README.md`.

## 4. Install on the connected phone

```bash
adb install -r src-tauri/gen/android/app/build/outputs/apk/universal/release/app-universal-release.apk
```

If multiple devices are connected:

```bash
adb -s <serial> install -r src-tauri/gen/android/app/build/outputs/apk/universal/release/app-universal-release.apk
```

`-r` replaces/upgrades an existing install in place.

## 5. Verify and report

Optionally confirm the installed app:

```bash
adb shell pm path dev.rciv.app
```

Report:
- The desktop binary path.
- The Android APK path.
- Whether the install succeeded, or the exact adb/build error if it failed.
