# Clauth security model

This document describes *what is promised*, *what is not*, and exactly
how the cryptography is constructed in v0.2.0. It is the contract users
can audit. If the code and this document disagree, treat the code as a
bug and report it (see [Reporting](#reporting)).

## Promises

1. **Your master password is never stored, transmitted or logged.**
   It exists only in memory while a command runs. It is used once to
   derive a key with Argon2id and then discarded by the caller.
2. **Vault contents are encrypted before they touch disk.**
   The on-disk file (`vault.clauth.json`) contains only ciphertext,
   nonces and Argon2id parameters. Anyone holding the file — a cloud
   provider, a stolen laptop disk image — sees nothing without the
   master password or recovery code.
3. **Cloud backups are safe by construction.**
   Export produces the same ciphertext-only envelope. Google Drive,
   iCloud, Dropbox etc. only ever receive encrypted bytes.
4. **No account, no Clauth server.** There is nothing to breach on our
   side because there is no "our side".
5. **Secrets are not sprayed into the UI.** Vault list payloads sent to
   the WebView are *redacted* (passwords, card numbers/CVCs and TOTP
   secrets are stripped; only presence flags remain). A secret crosses
   into the frontend only through an explicit, per-item reveal/copy/TOTP
   command, computed in Rust.
6. **Key material is zeroized.** Data-encryption and master keys are
   held in `Zeroizing` buffers and wiped on lock/drop.

## Explicit non-promises

- **A forgotten master password is unrecoverable** unless you kept the
  one-time recovery code. That is the design: nobody — including us —
  can open your vault. Brute-force resistance comes from Argon2id
  (see below), not from hiding the algorithm.
- **Malware on the device defeats everything.** If the OS is
  compromised (keylogger, screen capture, patched binary), no password
  manager can protect you. Clauth protects data *at rest* and minimizes
  exposure *in use*; it cannot protect an unlocked vault on a hostile
  machine.
- **Browser demo mode is not secure storage.** `npm run dev` serves a
  preview with sample data in browser memory. It exists for UI work
  only and must never be used with real secrets.
- **Source files used for imports are plaintext** (a Proton CSV, an
  exported Google Authenticator QR screenshot, etc.). Clauth parses them
  in memory and stores the result only inside the encrypted vault; it
  never writes plaintext intermediates. Deleting the source file after
  importing is the user's responsibility and the UI reminds them.
  PGP-encrypted Proton ZIP exports are decrypted locally with the
  passphrase the user types; the passphrase is used once and not stored.
- **Clipboard risk is reduced, not eliminated.** Copied secrets are
  written by the Rust process, flagged so that clipboard history tools
  that honour the flag skip them (desktop), and cleared after a
  configurable delay (default 45s), on lock and on exit, provided the
  clipboard still holds what Clauth copied. Other apps may read the
  clipboard meanwhile.
- **Local copies.** Next to the vault, Clauth keeps the previous save
  (`vault.clauth.json.bak`) and the vaults replaced by a backup import
  (`backups/`). They are encrypted envelopes, but an older copy still
  opens with the password it was saved under. Changing the password or
  recovery code overwrites `.bak`; it does not rewrite `backups/` or
  backups you exported.

## PIN unlock

Optional, 4 to 8 digits. A PIN that short cannot protect data at rest, so the
key it wraps is held only in memory: the master password is required each
time the app starts, five wrong tries discard the PIN key, and nothing about
it is written outside the encrypted vault (where the PIN is stored so it can
be re-armed). While Clauth is running and locked, someone able to read its
memory can brute-force the PIN; leave it off if that matters to you.

## Updates

Desktop builds ask GitHub for the newest release at startup (can be turned
off) and on demand. That request reveals the IP address to GitHub. A package
is installed only when the user asks, and only if its signature matches the
public key built into the app; whoever holds the private key can ship code to
every installation.

## Readable exports

PGP and CSV exports contain every secret and ask for the master password
again. PGP files are sealed with a separate passphrase (AES-256, iterated
SHA-256 S2K for GnuPG compatibility, which is far weaker against guessing
than the vault's Argon2id, so choose a long one). CSV files are plaintext;
the interface says so. Nothing is written unless the user picks the format.

## Google Drive backups (optional, desktop)

- Off until the user signs in. It does not replace the master password.
- OAuth for installed apps: system browser, loopback redirect on
  `127.0.0.1`, PKCE (S256) and a per-attempt `state`.
- The only Drive permission is `drive.appdata`, a folder private to Clauth.
- Only the encrypted envelope is uploaded, so anyone with access to the
  Google account gets the same thing as someone holding the vault file and
  can attack the master password offline. They can also delete backups.
- The refresh token is stored inside the encrypted vault and never reaches
  the WebView. An upload started just before locking finishes with its
  in-memory copy.
- The OAuth client secret of an installed app is embedded in the binary and
  is not treated as a secret.
- Changing the master password does not rewrite older backups: each opens
  with the credentials it was made with.
- This is backup, not sync: installations never merge.

## Cryptographic construction (vault format v1)

### Key hierarchy

```
master password ──Argon2id(salt, m=64MiB, t=3, p=4)──▶ master key ─┐
recovery code (256-bit random) ─────────────────────▶ recovery key ─┤
                                                                     ▼
                                            DEK (random 256-bit, per vault)
                                                                     │
        payload  = XChaCha20-Poly1305(DEK,         vault-data JSON)
        wrappedM = XChaCha20-Poly1305(master key,   DEK)
        wrappedR = XChaCha20-Poly1305(recovery key, DEK)
```

- **KDF:** Argon2id (RFC 9106), OWASP second-recommended parameters:
  memory 64 MiB, iterations 3, parallelism 4, output 32 bytes, fresh
  128-bit random salt per vault and per password change. Parameters
  live in the envelope so they can be raised later without breaking old
  vaults.
- **AEAD:** XChaCha20-Poly1305 with a fresh random 192-bit nonce for
  every encryption. Nonce reuse is cryptographically negligible at
  these sizes; no counter state needs to survive crashes.
- **Associated data:**
  - Payload: `clauth-vault:v1:payload:rev:{revision}` binds each
    ciphertext to the format version and revision number, so editing the
    revision field fails authentication. It does **not** detect the whole
    file being replaced by an older, internally consistent copy.
  - Wrapped DEK: `clauth-vault:v1:wrap:master` / `:wrap:recovery`.
- **Recovery code:** 256 bits from the OS CSPRNG, base32-encoded in
  groups of four (e.g. `K7QX-…`). Shown once at vault creation, and can
  be replaced from Settings with the master password; only
  its wrapped-DEK copy is ever persisted. Unlocking with it forces a
  new master password before any save is allowed, and the same code
  keeps working afterwards (it wraps the unchanged DEK).
- **Password change:** requires the current password. Fresh salt + freshly derived master key +
  re-wrapped DEK. The vault payload key never changes, so rotation is
  instant and safe to interrupt (the old envelope remains valid until
  the new one is atomically renamed into place).
- **Saves are atomic and durable:** write an owner-only temp file, fsync,
  then rename. Only one instance of the desktop app runs at a time.
- **Untrusted files:** KDF costs read from a vault are bounded (1 GiB,
  16 iterations, 16 lanes) and decompressed import data is capped.
- **Revision counter:** incremented on every save, solely to support
  sync conflict detection (`updated_at` is informational only).

### On-disk format

```jsonc
{
  "format": "clauth-vault", "version": 1, "revision": 42,
  "created_at": 0, "updated_at": 0,
  "kdf": { "salt_b64": "…", "m_cost_kib": 65536, "t_cost": 3, "p_cost": 4 },
  "wrapped_dek_master":   { "nonce_b64": "…", "ciphertext_b64": "…" },
  "wrapped_dek_recovery": { "nonce_b64": "…", "ciphertext_b64": "…" },
  "nonce_b64": "…", "ciphertext_b64": "…"   // vault payload under the DEK
}
```

The plaintext payload is the vault JSON (logins, cards, notes, TOTP
secrets). TOTP secrets inside it are base32 strings per RFC 4226/6238;
codes are computed in Rust (HMAC-SHA1/256/512 + dynamic truncation),
verified against the RFC test vectors in the test suite.

### Error behavior

Wrong password, wrong recovery code, tampered ciphertext and corrupted
files all produce **the same** user-facing error
("Invalid master password, or the vault file is corrupted"). AEAD
verification failure is deliberately the only signal — there is no
oracle distinguishing "wrong password" from "file modified".

## Threat model (summary)

**Defends against:** stolen/cloud-copied vault files, shoulder-surfed
or shoulder-surfable secret lists, casual clipboard snooping after the
timeout, accidental plaintext backups, other apps reading the vault
file.

**Does not defend against:** a compromised endpoint (malware,
keyloggers, malicious OS updates), a user who reveals the master
password to phishing, weak master passwords combined with a stolen
vault file (Argon2id slows this drastically but a weak password is
still weak — hence the 12-character minimum and strength meter),
or physical coercion.

## Reporting

Until the public launch, report issues privately to the maintainers.
After launch: `security@clauth.app` (placeholder — update at release).
Please do not open public issues for vulnerabilities. Include the
vault format version and steps to reproduce; never attach a real vault
file *plus* its password.
