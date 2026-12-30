## What

<!-- One or two sentences: what changes and why. -->

## Type

- [ ] feat
- [ ] fix
- [ ] docs
- [ ] refactor / chore
- [ ] security-relevant (crypto, vault format, secret handling)

## Checklist

- [ ] `cargo test -p clauth-core` passes (or N/A with reason)
- [ ] `npm run typecheck` passes
- [ ] Manually verified in `npm run tauri:dev` (describe below)
- [ ] No secrets logged or persisted in plaintext
- [ ] SECURITY.md updated if crypto/format/threat model changed
- [ ] Commit messages follow Conventional Commits (English)

## Verification notes

<!-- Steps you ran, screenshots for UI changes, test output. -->
