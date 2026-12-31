# Cloud sync plan

Clauth cryptography makes sync *safe by default*: the only thing that
ever leaves the device is the ciphertext-only vault envelope
(format `clauth-vault` v1 — see SECURITY.md). Sync providers never see
passwords, TOTP secrets, or the master password, and never hold a key.

## v0.1 (shipped): encrypted backup files

- **Export** writes `vault.clauth.json` (ciphertext only) to a
  user-chosen location.
- **Import** replaces the local vault file with a chosen backup; the
  user then unlocks with *that* vault's master password/recovery code.
- Point the export at a Google Drive / iCloud / Dropbox *synced folder*
  today and you effectively have manual multi-device sync. The Settings
  UI says exactly this.

## Shipped: Google Drive backups

Desktop builds with Google credentials can upload the envelope to the
Drive `appDataFolder` after every save: one file per day and installation,
newest 14 kept. A new device can restore from the list. The refresh token
lives inside the encrypted vault. See SECURITY.md.

To build with it, create a Google Cloud project with the Drive API enabled
and an OAuth client of type **Desktop app**, then set
`CLAUTH_GOOGLE_CLIENT_ID` and `CLAUTH_GOOGLE_CLIENT_SECRET` in `.env` or the
environment (release builds read them from repository secrets). While the
consent screen is in **Testing**, only listed test users can sign in and the
sign-in expires after 7 days.

## Next: two-way sync

| Provider | Mechanism | Scope | Notes |
|---|---|---|---|
| Google Drive | Drive API v3, `appDataFolder` | App-private (invisible in My Drive) | OAuth installed-app flow; client IDs via env (see `.env.example`). Backups shipped; sync pending. |
| iCloud (Apple) | ubiquity container (`NSUbiquitousKeyValueStore` / iCloud Documents) | Per-Apple-ID container | macOS/iOS only; needs entitlements in the generated native projects. |
| Generic folder | User-picked synced folder (Drive desktop, Dropbox, Syncthing…) | User-visible folder | Zero OAuth; recommended fallback everywhere, incl. Linux. |

### Conflict policy (must-have)

Password vaults must never silently merge. Design:

1. Every save increments `revision`; `updated_at` is informational.
2. Before upload, fetch the remote envelope's `revision` (metadata
   only — no decryption needed) and compare:
   - remote == local → upload.
   - remote is ancestor (older revision, same lineage) → download, then
     let the user unlock normally; their next save continues the chain.
   - **diverged** (both sides advanced) → stop, keep both files, ask
     the user which vault wins. The loser is kept as
     `vault-conflict-rev{N}.clauth.json` for manual recovery.
3. Lineage: include a random `vault_id` in the v2 envelope (v1 files
   derive lineage from `created_at` + first wrapped-DEK fingerprint)
   so "different vault imported on device B" is detected as a fork,
   not a rollback.

### Rollback protection caveat

The payload AAD binds ciphertext to its revision, so a provider (or
attacker with provider write access) cannot *forge* old plaintext, but
they can *replay* a whole older envelope file. Revision monotonicity
checks above mitigate this for honest providers; detecting malicious
rollback requires remembering the highest-seen revision locally (and
across devices, a transparency log) — tracked as a follow-up, documented
honestly in SECURITY.md rather than oversold.

## Importers (separate from sync)

Planned one-time importers that write *directly* into the encrypted
vault (no plaintext file ever hits disk): Proton Pass export,
Google Authenticator migration QR/phone export, 1Password/Bitwarden CSV,
KeePass XML/KDBX. Each importer = parser + field mapping + tests with
synthetic fixtures only.
