# Releasing

## Cut a release

1. Set the same version in `Cargo.toml`, `package.json` and
   `src-tauri/tauri.conf.json`.
2. Merge to `main` with CI green.
3. Tag and push:

   ```bash
   git tag v0.2.0
   git push origin v0.2.0
   ```

4. `.github/workflows/release.yml` builds the installers and attaches them
   to a **draft** release. Test them, then publish the draft.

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
