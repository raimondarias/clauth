# Clauth architecture

## Layers

### 1. `crates/clauth-core` — pure Rust, platform-independent

Everything security-critical, with **no** UI, OS or filesystem
assumptions (that is what makes the same code runnable on Android/iOS):

| Module | Responsibility |
|---|---|
| `kdf` | Argon2id parameters + master-key derivation, base64 helpers |
| `crypto` | Envelope format, DEK wrapping, `VaultSession` (create/unlock/save/lock, password rotation, revision AAD) |
| `vault` | Plaintext data model (items, trash, merge-preserving-secrets, redacted views, search) |
| `totp` | RFC 4226/6238 HOTP/TOTP, base32, `otpauth://` parsing |
| `import` | Parsers for Proton Pass (CSV, ZIP, PGP-encrypted ZIP via rPGP), generic CSV (Chrome/Bitwarden/1Password/KeePass), Google Authenticator migration URIs (protobuf decoder), `otpauth://` / bare-secret text |
| `generator` | CSPRNG password/passphrase generation, entropy estimate |
| `error` | Error taxonomy (wrong-password ≡ corrupt, by design) |

`VaultSession` zeroizes key material on lock/drop. The plaintext
`VaultData` exists only inside the session.

### 2. `src-tauri` — Tauri 2 command layer

Owns what is genuinely OS-specific:

- Resolving the app-data directory and the vault file path per platform
- The in-memory `AppState { Mutex<Option<VaultSession>> }`
- Atomic envelope writes (temp file + rename in the same directory)
- Commands exposed to the frontend (see below)

The same `lib.rs` compiles for desktop and for mobile
(`#[cfg_attr(mobile, tauri::mobile_entry_point)]`); Android/iOS native
projects are generated beside it under `src-tauri/gen/` with the Tauri
CLI (see [MOBILE.md](MOBILE.md)).

### 3. `src/` — Vue 3 frontend

- `stores/vault.ts` — single source of truth for vault state. In Tauri
  mode it talks to Rust commands and holds **redacted** items; in
  browser mode it runs against an in-memory demo dataset (TOTP/generator
  implemented in TS via WebCrypto for preview only). The branching is
  confined to this store + `lib/api.ts`, so views never care which
  backend is behind them.
- `stores/settings.ts` — auto-lock minutes, clipboard-clear timeout,
  list order; persisted in `localStorage` (non-secret UI prefs only).
- `stores/ui.ts` — search query, sidebar filter, editor modal state.
- `lib/api.ts` — typed `invoke()` wrappers + snake_case↔camelCase mapping.
- `lib/clipboard.ts` — asks Rust to copy; `src-tauri/src/clipboard.rs`
  owns the timed clearing. `src-tauri/src/storage.rs` owns vault writes
  and the local copies.
- `lib/totp.ts`, `lib/generator.ts` — demo-mode mirrors of the Rust
  implementations. **Not** used in the shipped app.

## Command surface (frontend → Rust)

| Command | Auth | Returns | Notes |
|---|---|---|---|
| `vault_status` | – | exists/unlocked/needsNewPassword/revision | Routing + UI state |
| `vault_create` | – | recovery code (once) | Creates + writes envelope |
| `vault_unlock` | password | – | Argon2id happens here, synchronously |
| `vault_unlock_recovery` | code | – | Forces `needsNewPassword` |
| `vault_set_password` | unlocked | – | Also used for normal rotation |
| `vault_lock` | unlocked | – | Zeroizes session |
| `vault_get` | unlocked | **redacted** items + presence flags | List-safe payload |
| `vault_save` | unlocked | new revision | Merge-preserving-secrets on the Rust side |
| `vault_reveal` | unlocked | one item's secrets | On-demand, per item |
| `totp_now` | unlocked | current code + countdown | Computed in Rust |
| `totp_parse_uri` | – | parsed config | QR/paste enrollment |
| `password_generate` / `passphrase_generate` / `password_entropy` | – | string/bits | Generator view |
| `vault_export_backup` | exists | – | Writes ciphertext-only envelope to chosen path |
| `vault_import_backup` | – | revision | Replaces local file; still needs that vault's password |
| `import_file` | unlocked | added/skipped/warnings/revision | Reads CSV or Proton ZIP from a user-chosen path in Rust, merges items, saves immediately |
| `import_totp_text_cmd` | unlocked | added/skipped/warnings/revision | Parses pasted 2FA lines (migration URIs, otpauth URIs, bare secrets) and saves |
| `import_migration_uri` | – | preview report | Decodes one `otpauth-migration://` payload |

## Data flows worth knowing

- **Unlock:** frontend sends password → Rust derives key (Argon2id,
  ~0.5–1s) → unwraps DEK → decrypts payload → session holds plaintext.
  Frontend then calls `vault_get` and receives the redacted view.
- **Edit:** editor loads an item; if secrets are redacted it calls
  `vault_reveal` once to prefill fields. On save, empty/absent secret
  fields mean *"preserve what is stored"* (merge happens in Rust), so a
  redacted save can never wipe a password by accident.
- **Copy:** reveal → `clipboard_copy` command → scheduled clear (see
  `src-tauri/src/clipboard.rs`).
- **TOTP tick:** Authenticator view calls `totp_now` per item every
  second; codes roll over on the period boundary, progress ring shows
  countdown.
- **Auto-lock:** main-window inactivity timer (`src/main.ts`) calls
  `vault_lock`. System-wide idle/lock-screen detection is a follow-up
  (needs per-OS APIs; on mobile the OS already backgrounds the app).

## Sync design (next milestone)

Backups already work as *files*. Automatic cloud sync will:

1. Upload the ciphertext-only envelope to the provider (Google Drive
   `app_data` folder / iCloud container — app-private by default).
2. Compare `revision` + `updated_at` before downloading; on divergence
   (two devices edited offline), keep both envelopes and let the user
   pick — no silent merge of password vaults.
3. Never encrypt with anything but the local master key: the cloud
   transport adds convenience, zero trust.

See `docs/SYNC.md` for the provider-by-provider plan, including the
OAuth client-ID requirements (`.env.example`).

## Extending

- **New item kind:** add a variant in `clauth-core::vault::ItemKind`,
  fields on `VaultItem`, redaction rules, editor + detail UI.
- **New crypto parameters:** bump `ENVELOPE_VERSION`, keep old-version
  read support in `check_envelope`, document in SECURITY.md.
- **New platform:** Tauri targets already cover Windows/macOS/Linux/
  Android/iOS from this tree; anything OS-specific goes in `src-tauri`,
  never in `clauth-core`.
