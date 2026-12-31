# Clauth browser extension

Fills passwords and 2FA codes from the Clauth desktop app. One codebase for
Chrome, Edge, Brave and Firefox (Manifest V3).

## Try it locally

1. In Clauth: **Settings → Browser extension → Connect browsers**.
2. Load this folder:
   - **Chrome, Edge, Brave:** `chrome://extensions` → enable *Developer mode*
     → *Load unpacked* → select `extension/`.
   - **Firefox:** `about:debugging#/runtime/this-firefox` → *Load Temporary
     Add-on* → select `extension/manifest.json`.
3. Restart the browser, open the extension and choose **Connect to Clauth**.

## Security model

- The extension stores only a random pairing token; no passwords.
- It talks to the app through the browser's native messaging, then a local
  socket. No network port is opened.
- The app answers only paired browsers, only while unlocked, and releases a
  password only when the page matches the saved website. Lookalike domains,
  public suffixes and plain `http` are refused.
- Permissions are `activeTab`, `scripting`, `nativeMessaging` and `storage`.
  Nothing runs on a page until you click *Fill*.
- Software already running as your user could read the pairing token; that is
  outside what any desktop password manager can defend against.

## Publishing

The `key` in `manifest.json` fixes the extension id for unpacked installs.
Store releases get their own id, which must be added to
`src-tauri/src/extension/install.rs`.
