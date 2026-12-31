# Clauth — project guidance

Encrypted password manager + TOTP authenticator. Rust core, Tauri 2
shell, Vue 3 frontend. Desktop (Win/macOS/Linux) and mobile
(Android/iOS) from one codebase. Code, docs and commits are in
**English**. UI text goes through vue-i18n: English (`src/locales/en.json`)
is the source, every other locale must have the same keys (`npm run
check:locales`), and new backend error messages need an entry in
`src/lib/errors.ts`.

## Layout

- `crates/clauth-core/` — pure Rust: Argon2id KDF, XChaCha20-Poly1305
  envelope, vault model, TOTP, generator, importers (`import.rs`:
  Proton Pass CSV/ZIP/PGP-ZIP, generic CSV, Google Authenticator
  migration URIs). **No platform/OS code here.**
- `src-tauri/` — Tauri commands + app state only. Same `lib.rs` for
  desktop and mobile (`mobile_entry_point`).
- `src/` — Vue 3 + TS + Tailwind. `stores/vault.ts` is the single
  backend-branching point (Tauri vs. browser demo).
- `docs/` — ARCHITECTURE.md (map), MOBILE.md (Android/iOS builds),
  SYNC.md (cloud plan). `SECURITY.md` is the crypto contract.

## Non-negotiable invariants

1. Vault file = ciphertext only (proven by
   `crates/clauth-core/tests/vault_e2e.rs`). Never persist plaintext.
2. List payloads to the WebView are **redacted**; secrets cross only via
   `vault_reveal` / `totp_now`.
3. Wrong password ≡ corrupted file error (no oracle).
4. Saves are atomic (temp + rename); revision is monotonic and bound
   into payload AAD (editing it fails; replacing the whole file with an
   older copy is not detected). The previous file is kept as `.bak`.
5. Key material lives in `Zeroizing` buffers; lock/drop wipes it.
6. Empty/absent secret field on save = "preserve stored secret"
   (merge in Rust). Explicit clear must be a deliberate, tested path.
7. Browser demo mode (`npm run dev`) is preview-only sample data —
   never present it as secure storage.

## Commands

```bash
cargo test --workspace         # needs `npm run build` first
cargo clippy --workspace --all-targets -- -D warnings
npm run typecheck && npm run build
npm run tauri:dev             # desktop app
npm run tauri:android:dev     # needs JDK + Android SDK (docs/MOBILE.md)
```

Rust ≥ 1.92, Node ≥ 20. Tauri prerequisites per platform:
<https://v2.tauri.app/start/prerequisites/>.

## Branches and CI

Work on `dev`; `main` holds what gets released. CI runs only for release
tags (`v*`) or by hand, never on ordinary commits or pull requests.

## Roadmap order

Biometric unlock (keystore-wrapped DEK) → Drive/iCloud sync
(`docs/SYNC.md`) → camera QR scanner → browser extensions/autofill.
