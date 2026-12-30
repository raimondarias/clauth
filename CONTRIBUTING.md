# Contributing to Clauth

Thanks for helping build an open, encrypted password + 2FA app.

**Language:** everything in this repository — code, comments, commits,
pull requests, issues — is in **English**.

## Setup

```bash
git clone <this-repo> clauth && cd clauth
npm install
cargo test -p clauth-core       # crypto/vault/TOTP test suite
npm run typecheck               # Vue/TypeScript checks
npm run tauri:dev               # desktop app in dev mode
```

Prerequisites: Rust ≥ 1.92, Node ≥ 20, and the platform deps from
<https://v2.tauri.app/start/prerequisites/> (WebKitGTK on Linux, Xcode
on macOS, MSVC on Windows). Android/iOS: see [docs/MOBILE.md](docs/MOBILE.md).

## Ground rules

1. **Crypto changes are security changes.** Any change touching
   `crates/clauth-core/src/crypto.rs`, `kdf.rs`, or the envelope format
   must: keep SECURITY.md accurate, add/adjust tests (including
   tamper/rollback cases), and be flagged in the PR description.
2. **Secrets stay in Rust.** New list/detail payloads must use the
   redacted-view pattern; a secret may cross to the frontend only via
   an explicit per-item command. Never log secrets, passwords or keys.
3. **No plaintext at rest, ever.** New features (importers, attachments)
   must write only ciphertext to disk.
4. **Small, focused PRs.** One concern per PR; describe what and why.
5. **Tests for new logic.** Core logic in `clauth-core` needs unit
   tests; UI behavior should at minimum typecheck and be manually
   verified in `tauri:dev` (state how in the PR).

## Commits

Conventional Commits, English, imperative mood:

```
feat(vault): add trash restore action
fix(totp): handle SHA-256 issuers in otpauth parsing
docs(security): document revision AAD rationale
test(core): cover recovery-code password rotation
```

## Code style

- Rust: `cargo fmt`, `cargo clippy --all-targets` clean.
- TypeScript/Vue: strict mode, no `any` without a comment explaining why.
- Prefer the existing patterns (`lib/api.ts` store branching, Tailwind
  theme tokens in `src/assets/main.css`) over new abstractions.

## Reporting bugs / security issues

- Bugs: open an issue with repro steps, OS/app version, vault format.
- Security: follow SECURITY.md "Reporting" — never attach a real vault
  file together with its password.
