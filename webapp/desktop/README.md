# Koha OfflinePlus for Windows

A one-click Windows app for library staff. It shows the OfflinePlus web app in its own window and
works with no internet at all. As on the web, library data is kept in the window's own browser
storage on this PC and nothing is sent anywhere. Works on Windows 10 and 11 and installs without
admin rights.

## For staff

1. Run `Koha OfflinePlus_<version>_x64-setup.exe` and click through the installer.
   The installer isn't code-signed yet, so Windows may say "Windows protected your PC":
   click **More info**, then **Run anyway**.
2. Open **Koha OfflinePlus** from the Start menu or desktop.
3. Load the KohaPlus file, circulate, then download the transactions file for the Koha plugin.

Downloads go to the Windows Downloads folder. Data stays on this PC and is deleted when the file expires
(7 days by default; the library sets this in the Koha plugin).

## How it works

- `src/main.rs` starts the same small file server as the hosted app (`../server`) on
  `127.0.0.1:47615` (only this PC can reach it) and opens a window on it. The fixed port keeps the
  page's address the same between runs, so the window's storage (WebView2's profile under
  `%LOCALAPPDATA%\pro.koha.offlineplus`) is found again. A log, `offlineplus.log`, is kept there too.
- Versions before 0.2 kept data in `offlineplus.db` in the same folder. 0.2 no longer reads it.
- Opening the app a second time brings the open window forward instead of starting another copy.
- The built UI (`../ui/dist`) ships as a resource next to the app.

## Building

The `desktop` GitHub workflow builds the installer on every push that touches `webapp/` and
uploads it as the `koha-offlineplus-windows-setup` artifact. Version tags (`v*`) also attach it
to the GitHub release.

Locally, on Windows (Rust and Node 22 installed):

```sh
cd webapp/ui && npm ci && npm run build
cd ../desktop && npm ci && npx tauri build      # installer in target/release/bundle/nsis/
```

`npx tauri dev` is not used: the window always loads the app from the built-in server.
To change the icon: `npx tauri icon <1024px.png> -o icons`, then remove the android/ios folders.
