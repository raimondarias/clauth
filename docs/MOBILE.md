# Clauth on Android & iOS

Clauth uses a single codebase for all five platforms:

- **Frontend:** the same Vue 3 app (`src/`)
- **Backend:** the same Rust library (`crates/clauth-core` + the Tauri
  command layer in `src-tauri`). The entry point is selected with
  `#[cfg_attr(mobile, tauri::mobile_entry_point)]`.
- **Native shells:** generated per-platform by the Tauri CLI into
  `src-tauri/gen/android` and `src-tauri/gen/apple` (git-ignored build
  output; regenerate on each machine with its SDKs — see below).

## Android

### Prerequisites (one-time, per machine)

```bash
# JDK 17+, Android SDK + NDK. With Android Studio installed this is easiest:
#   1. Install Android Studio (bundles JDK + SDK manager).
#   2. In the SDK manager install: platform-tools, the latest platform,
#      NDK (side-by-side), and accept licenses.
export ANDROID_HOME="$HOME/Android/Sdk"
export NDK_HOME="$ANDROID_HOME/ndk/<version>"
rustup target add aarch64-linux-android armv7-linux-androideabi i686-linux-android x86_64-linux-android
```

### Generate + build

```bash
npx tauri android init     # creates src-tauri/gen/android
npm run tauri:android:dev  # or: npx tauri android dev
npx tauri android build    # APK/AAB under src-tauri/gen/android/app/build/outputs
```

> The committed tree intentionally does **not** vendor the generated
> Android project (it is machine/SDK-specific). `android init` is a
> one-time step per checkout; CI (`.github/workflows/ci.yml`) runs the
> same init+build check on Linux runners with the Android SDK.

### Mobile-specific behavior already in the app

- Responsive layout: bottom tab bar (Vault / 2FA / Generate / Settings),
  slide-over drawer for folders/tags/trash, full-width editor sheets.
- `viewport-fit=cover` + safe-area padding so content respects notches.
- Clipboard auto-clear runs in Rust through the Tauri clipboard plugin,
  with the same "only clear what we copied" guard.

### Planned mobile follow-ups

- Biometric unlock via the platform keystore (Android Keystore /
  iOS Keychain + LocalAuthentication), with the master-key-derived DEK
  wrapped by a keystore key — the master password remains the root.
- QR scanning for `otpauth://` enrollment (camera permission flows).

## iOS

### Prerequisites

- macOS with full Xcode (not just Command Line Tools).
- `rustup target add aarch64-apple-ios aarch64-apple-ios-sim x86_64-apple-ios`
- A free or paid Apple Developer signing identity for device builds.

### Generate + build

```bash
npx tauri ios init         # creates src-tauri/gen/apple (Xcode project)
npm run tauri:ios:dev      # or: npx tauri ios dev
```

Notes:

- iOS builds **must** run on macOS (Apple toolchains are macOS-only).
  GitHub Actions `macos-*` runners are used in CI to at least verify the
  Rust library + frontend compile for iOS targets
  (`.github/workflows/ci.yml`, `mobile-lib-check` job).
- App icons for iOS (`AppIcon-…png`) and Android mipmaps were already
  generated into `src-tauri/icons/` by `tauri icon` and are copied into
  the native projects during `init`.
- Bundle identifier is `io.github.raimondarias.clauth` (change before any store listing).

## What does *not* change per platform

- Vault format, cryptography, KDF parameters — identical everywhere,
  which is what makes an encrypted backup file interchangeable between
  a Windows desktop and an Android phone.
- The frontend commands/store API — platform differences stay behind
  `src/lib/api.ts` and the Rust command layer.
