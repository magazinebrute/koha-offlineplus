# Koha OfflinePlus for Windows and Mac

A one-click Windows and Mac app for library staff. It shows the OfflinePlus web app in its own window and
works with no internet at all. As on the web, library data is kept in the window's own browser
storage on this computer and nothing is sent anywhere. Works on Windows 10 and 11 (installs without
admin rights) and on macOS 11 or later, on both Apple Silicon and Intel Macs.

## For staff (Windows)

1. Run `Koha OfflinePlus_<version>_x64-setup.exe` and click through the installer.
   The installer isn't code-signed yet, so Windows may say "Windows protected your PC":
   click **More info**, then **Run anyway**.
2. Open **Koha OfflinePlus** from the Start menu or desktop.
3. Load the KohaPlus file, circulate, then download the transactions file for the Koha plugin.

Downloads go to the Windows Downloads folder. Data stays on this PC and is deleted when the file expires
(7 days by default; the library sets this in the Koha plugin).

## For staff (Mac)

1. Open `Koha OfflinePlus_<version>_universal.dmg` and drag **Koha OfflinePlus** into **Applications**.
2. Open it from Applications. The app isn't signed by Apple yet, so the first time macOS says it
   can't check the app: click **Done**, open **System Settings > Privacy & Security**, scroll down,
   click **Open Anyway** and confirm. (On macOS 14 or older, right-click the app and choose **Open**
   instead.) After that it opens normally.
3. Load the KohaPlus file, circulate, then download the transactions file for the Koha plugin.

The transactions file is saved in the Mac's Downloads folder, and Finder opens to show it.

## How it works

- `src/main.rs` starts the same small file server as the hosted app (`../server`) on
  `127.0.0.1:47615` (only this PC can reach it) and opens a window on it. The fixed port keeps the
  page's address the same between runs, so the window's storage is found again (Windows: WebView2's
  profile under `%LOCALAPPDATA%\pro.koha.offlineplus`; Mac: WebKit's store under
  `~/Library/WebKit/pro.koha.offlineplus`). A log, `offlineplus.log`, is kept in
  `%LOCALAPPDATA%\pro.koha.offlineplus` or `~/Library/Application Support/pro.koha.offlineplus`.
- On a Mac the window needs a download handler (`mac_downloads` in `src/main.rs`), or WebKit
  silently drops the page's downloads. Windows uses WebView2's own download bubble.
- Mac settings live in `tauri.macos.conf.json`: a `.dmg`, macOS 11+, and an ad-hoc signature
  (`signingIdentity: "-"`), which Apple Silicon Macs need to run the app at all. Proper signing and
  notarisation need an Apple Developer account.
- Versions before 0.2 kept data in `offlineplus.db` in the same folder. 0.2 no longer reads it.
- Opening the app a second time brings the open window forward instead of starting another copy.
- The built UI (`../ui/dist`) ships as a resource next to the app.

## Building

The `desktop` GitHub workflow builds both apps on every push that touches `webapp/` and uploads
them as the `koha-offlineplus-windows-setup` and `koha-offlineplus-mac-dmg` artifacts. Branch
pushes refresh the `desktop-preview` pre-release; version tags (`v*`) attach both to the GitHub
release.

Locally, on Windows (Rust and Node 22 installed):

```sh
cd webapp/ui && npm ci && npm run build
cd ../desktop && npm ci && npx tauri build      # installer in target/release/bundle/nsis/
```

On a Mac (Rust with both Mac targets, and Node 22):

```sh
rustup target add aarch64-apple-darwin x86_64-apple-darwin
cd webapp/ui && npm ci && npm run build
cd ../desktop && npm ci && npx tauri build --target universal-apple-darwin
# disk image in target/universal-apple-darwin/release/bundle/dmg/
```

`npx tauri dev` is not used: the window always loads the app from the built-in server.
To change the icon: `npx tauri icon <1024px.png> -o icons`, then remove the android/ios folders.
