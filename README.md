# Clauth

Passwords and two-factor authentication (2FA) in one encrypted vault —
for Windows, macOS, Linux, Android and iOS.

Clauth replaces the pair of apps most people juggle today (a password
manager *plus* a separate authenticator app) with a single,
locally-encrypted vault that keeps logins, cards, secure notes and
TOTP one-time codes together, protected by one master password.

> **Status:** early development (v0.2.0) and not yet independently audited.
> Desktop builds target Windows, Linux and macOS (universal: Intel and
> Apple Silicon); mobile targets build from the same codebase (see
> [docs/MOBILE.md](docs/MOBILE.md)).

## Why Clauth

- **One app, not two.** Passwords and 2FA codes live in the same vault,
  attached to the same login when they belong together.
- **Really encrypted.** Argon2id key derivation (OWASP-recommended
  parameters), a random per-vault data key, and XChaCha20-Poly1305 for
  every byte. There is no Clauth server and no account — your master
  password never leaves your device.
- **Yours to back up anywhere.** The vault file contains only ciphertext
  and KDF parameters, so it is safe to keep in Google Drive, iCloud,
  Dropbox or a USB stick. (Desktop can also back up to Google Drive directly, see docs/SYNC.md; two-way sync is on the roadmap; the
  encrypted-backup export/import flow already works.)
- **Free and open.** GPL-3.0. No premium tiers, no feature locks.

## Features

- Logins (username, password, URL), payment cards, secure notes
- Built-in TOTP authenticator: codes for standalone 2FA entries *and*
  codes linked to a login; paste `otpauth://` URIs or enter base32 secrets
  manually; SHA1/SHA256/SHA512, 6–8 digits
- Password & passphrase generator (CSPRNG), strength meter with entropy estimate
- Folders, tags, favorites, full-text search (Ctrl/Cmd+K), trash with restore
- Copy-to-clipboard kept out of clipboard history, cleared after a delay, on lock and on exit
- Keyboard shortcuts for new item, search, lock and list navigation
- Auto-lock on inactivity; lock on demand
- Recovery code (256-bit, shown once) to regain access and set a new password
- Encrypted backup export/import (`.clauth.json`)
- **Importers** (parsed in Rust, written straight into the encrypted vault):
  - Proton Pass: encrypted **ZIP + PGP passphrase**, plain ZIP (`data.json`), and CSV (current + legacy schemas; logins, notes, cards, aliases, identities, `totp` column)
  - Generic CSV: Chrome/Edge/Firefox, Bitwarden, 1Password, KeePass
  - 2FA: Google Authenticator `otpauth-migration://` QR payloads, `otpauth://` URIs, and bare base32 secrets
- Tauri 2 + Vue 3 + Rust — one codebase for desktop and mobile
- Dark, consistent UI in English (more languages later)

### Roadmap

- [ ] Biometric unlock (platform keystore: Windows Hello / Touch ID / Android Keystore / iOS Keychain)
- [x] Encrypted Google Drive backups (desktop)
- [ ] Two-way Google Drive / iCloud sync with conflict detection via vault revision
- [ ] QR-code scanning for `otpauth://` enrollment (camera-based; pasting the QR text/URI already works)
- [ ] Browser extensions, autofill, attachments, credit-card autofill
- [ ] Shared family vaults

## Quick start

### Prerequisites

- Rust ≥ 1.92 (`rustup default stable`)
- Node.js ≥ 20 + npm
- Platform Tauri prerequisites (WebKitGTK on Linux, Xcode on macOS, MSVC
  on Windows) — see <https://v2.tauri.app/start/prerequisites/>

### Run the desktop app

```bash
npm install
npm run tauri:dev      # dev mode with hot reload
npm run tauri:build    # production bundles for the current platform
```

Published installers and signing are described in
[docs/RELEASING.md](docs/RELEASING.md).

### Browser demo (no native deps)

```bash
npm run dev            # sample data in memory; NOT encrypted storage
```

### Tests

```bash
npm run build               # typecheck + frontend (needed by the Rust app crate)
cargo test --workspace      # crypto, vault, TOTP, importers, vault storage
```

## How it works

```
┌──────────────────────────── Clauth ────────────────────────────┐
│ Vue 3 frontend (Tauri WebView)                                 │
│  Unlock · Vault · Authenticator · Generator · Settings         │
│  Lists are redacted: passwords/secrets stay in Rust memory     │
└──────────────▲──────────────────────────────┬──────────────────┘
               │  invoke (typed commands)     │
┌──────────────┴──────────────────────────────▼──────────────────┐
│ Rust: Tauri command layer (src-tauri)                          │
│  owns vault file path, unlocked session, atomic saves          │
├────────────────────────────────────────────────────────────────┤
│ clauth-core (pure Rust, no UI/OS assumptions)                  │
│  Argon2id · XChaCha20-Poly1305 · TOTP · generator · vault model│
└────────────────────────────────────────────────────────────────┘
        vault.clauth.json — ciphertext only, safe for any cloud
```

See [SECURITY.md](SECURITY.md) for the threat model and the exact
cryptographic construction, and [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md)
for the codebase map. Mobile builds: [docs/MOBILE.md](docs/MOBILE.md).

## Project layout

```
crates/clauth-core/   Platform-independent vault, crypto, TOTP, generator
src-tauri/            Tauri 2 shell (desktop commands; also Android/iOS entry)
src/                  Vue 3 + TypeScript + Tailwind frontend
  views/              Unlock, Vault, Authenticator, Generator, Settings
  stores/             Pinia stores (vault, settings, ui)
  lib/                Tauri bridge, demo mode, clipboard, TOTP (browser only)
docs/                 Architecture, mobile, sync design notes
.github/workflows/    CI (tests on Linux, Windows, macOS, Android check) and releases
```

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md). All commits, pull requests and
code comments are in English.

## License

GPL-3.0-or-later — see [LICENSE](LICENSE).
