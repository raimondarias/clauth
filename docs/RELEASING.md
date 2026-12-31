# Releasing

## Cut a release

1. Set the same version in `Cargo.toml`, `package.json` and
   `src-tauri/tauri.conf.json`.
2. Merge `dev` into `main`. CI does not run on ordinary commits; to check
   before tagging, start it by hand (`gh workflow run CI --ref dev`).
3. Tag and push:

   ```bash
   git tag v0.2.1
   git push origin v0.2.1
   ```

4. `.github/workflows/release.yml` runs CI and, if it passes, builds the installers and attaches them
   to a **draft** release. Test them, then publish the draft.

The browser extension is attached as `Clauth-extension-<version>.zip`. When
building a release by hand, package and upload it too:

```bash
git archive --format=zip -o Clauth-extension-0.2.1.zip v0.2.1:extension
gh release upload v0.2.1 Clauth-extension-0.2.1.zip
```

| Platform | Artifacts | Built on |
|---|---|---|
| Linux x86_64 | `.deb`, `.rpm`, `.AppImage` | Ubuntu 22.04 |
| Windows x86_64 | `.msi`, `.exe` (NSIS) | Windows latest |
| macOS 11+ universal (Intel + Apple Silicon) | `.dmg`, `.app.tar.gz` | macOS latest |

To build the universal macOS app locally:

```bash
rustup target add aarch64-apple-darwin x86_64-apple-darwin
npm run tauri build -- --target universal-apple-darwin
```

## In-app updates

Desktop builds check
`releases/latest/download/latest.json` and install only packages signed with
the updater key (public half in `tauri.conf.json`). Before the first release:

- add the private key as the `TAURI_SIGNING_PRIVATE_KEY` repository secret
  (and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` if it has one);
- keep an offline copy. Without it, installed apps can never be updated.

Updates are seen only once the draft release is **published**, and only if
the repository (or wherever the endpoint points) is public. Local builds do
not need the key.

## Code signing

Releases are **not** signed with a paid certificate yet, so operating
systems will warn on first launch.

- **macOS:** the app is ad-hoc signed (`signingIdentity: "-"`). Users must
  allow it under System Settings → Privacy & Security. To remove the
  warning, join the Apple Developer Program, add the `APPLE_CERTIFICATE`,
  `APPLE_CERTIFICATE_PASSWORD`, `APPLE_SIGNING_IDENTITY`, `APPLE_ID`,
  `APPLE_PASSWORD` and `APPLE_TEAM_ID` repository secrets, pass them as
  `env` to the release step and remove the ad-hoc identity. See
  <https://v2.tauri.app/distribute/sign/macos/>.
- **Windows:** SmartScreen shows "unknown publisher" until the installers
  are signed. See <https://v2.tauri.app/distribute/sign/windows/>.
