# Koha OfflinePlus web app

The app at https://offlineplus.koha.pro. Staff drop in a KohaPlus export (from the Koha plugin or
the weekly email), circulate while Koha is down, and download a transactions file for the plugin.

- `ui/` Svelte 5 single-page app. It does all the work, in the browser.
- `server/` a small Rust (axum) server for the built UI. It has no database and no data API.
- `Containerfile` builds one small image with both.
- `virtualmin/offlineplus.json` the Virtualmin recipe: just this image.
- `desktop/` the one-click Windows and Mac apps: the same UI and server in their own window. See
  [desktop/README.md](desktop/README.md).
- Chromebooks need no separate build: the hosted site is an installable web app (see below).

## Chromebooks (installable web app)

`ui/public/manifest.webmanifest` and the icons in `ui/public/icons/` let Chrome install the hosted
site as an app on ChromeOS (and in Chrome or Edge anywhere): its own window, launcher and shelf icon,
and it opens with no internet thanks to the service worker below. Installed, it also registers for
`.gz` and `.json` files, so an export file can be opened from the Files app with
**Open with › Koha OfflinePlus** (`launchQueue` in `ui/src/main.js`). Chrome keeps an installed app's
storage persistent. Staff steps are in the [main README](../README.md#2-open-the-app-on-each-desk-computer).

To redraw the icons from the brand mark: `cd ui && node scripts/make-icons.cjs ../../brand/offlineplus-mark.svg public/icons`
(needs Playwright).

A Play Store (Android) or Linux build was not made: they would wrap the same page, need signing and
store upkeep, and add nothing that the installed web app doesn't already do offline.

## How data is handled

Patron, item and circulation data never leave the computer that loaded the file.

- **Loading.** The export file is unpacked and checked in the browser (`ui/src/lib/exportfile.js`),
  then kept in the browser's IndexedDB (`ui/src/lib/db.js`), compressed, without its access key.
  The app asks the browser to keep this storage persistent, so it isn't cleared when the disk runs low.
- **Scanning.** Every checkout, check-in, renewal and payment is written to IndexedDB as it happens,
  so closing the browser or losing power loses nothing.
- **Sending back to Koha.** "Download this workstation's file" builds the transactions file in the
  browser. Each computer at the desk keeps its own record and downloads its own file; the Koha plugin
  merges the files from every workstation, sorts them by time and flags conflicts.
- **Deleting.** When the export expires (the plugin's "days each exported file stays valid" setting,
  7 by default, 30 at most; the app never keeps a file more than 31 days), the patron and item lists
  are deleted from the browser. Scans not yet downloaded are kept, and the start screen offers
  "Download and remove" for them. "Forget this library" deletes everything once the work is downloaded.
- **Proof.** Every page is served with a Content-Security-Policy of `connect-src 'none'` and
  `form-action 'none'`, so the browser itself blocks the app from sending data anywhere. Fonts are
  bundled, so opening the page contacts no third party. Check it in the browser's developer tools.
- **No internet.** On the hosted site a service worker (`ui/public/sw.js`) copies every file of the
  app into the browser's cache on the first visit (the build writes the file list into it; see
  `vite.config.js`), so the page opens without a connection from then on. The page itself is fetched
  from the network first, for at most 4 seconds, so a new version arrives when the site can be reached
  and a network that is up but not working still gets the saved copy. Library data is never put in
  that cache.
- **Limits.** Browser storage belongs to one browser profile on one computer. Clearing site data,
  a private window, or a different browser or profile starts empty, and anything not yet downloaded
  in the old one is lost. Data at rest is protected by the computer's own disk encryption
  (e.g. BitLocker), like any other file in the user's profile.

## Settings (environment variables)

| Variable | Default | Meaning |
|---|---|---|
| `PORT` | `8080` | Listen port |
| `BASE_PATH` | `/` | Path the app is served under, e.g. `/offlineplus` |
| `STATIC_DIR` | `/app/ui` | Built UI files |

`offlineplus healthcheck` exits 0 when the server answers; the recipe uses it as the ready check.

## Build and run

```sh
podman build -t docker.io/texasman35/koha-offlineplus:latest -f webapp/Containerfile .   # from the repo root
podman push docker.io/texasman35/koha-offlineplus:latest
```

Local development:

```sh
cd webapp/ui && npm install && npm run dev      # the whole app; no server needed
cd webapp/ui && npm run build && cd ../server && STATIC_DIR=../ui/dist cargo run   # as deployed
cargo test            # in server/
npm test              # in ui/
```

## Deploying

Publishing a GitHub release tagged `v*` builds the image and pushes it to
`ghcr.io/magazinebrute/koha-offlineplus`. The Virtualmin recipe pulls from Docker Hub
(`docker.io/texasman35/koha-offlineplus`), because Virtualmin can't pull from ghcr.io, and CI pushes
there only when the `DOCKERHUB_USERNAME` and `DOCKERHUB_TOKEN` repository secrets are set. Without
them, push the image to Docker Hub by hand after each release.

Virtualmin Podman won't put two public web recipes at the root of one virtual server, so OfflinePlus
runs on its own virtual server (`offlineplus.koha.pro`) with `BASE_PATH=/`.
