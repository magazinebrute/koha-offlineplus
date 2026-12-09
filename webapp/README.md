# Koha OfflinePlus web app

The app at https://koha.pro/offlineplus, which redirects to its own virtual server (e.g. https://offlineplus.koha.pro). Staff drop in a KohaPlus export (from the Koha plugin or
the weekly email), circulate while Koha is down, and download a transactions file for the plugin.

- `server/` Rust (axum + sqlx) API and static file server, PostgreSQL storage.
- `ui/` Svelte 5 single-page app.
- `Containerfile` builds one ~21 MB image with both.
- `virtualmin/offlineplus.json` the Virtualmin recipe: Postgres + this image.

## How data is handled

- No logins. Loading a file sets an HttpOnly cookie holding the branch serial and the export's
  access key. The server stores only a SHA-256 hash of the key, and every request needs both.
- Each export is deleted, with all its transactions, when it expires: 7 days after export at most
  (`RETENTION_DAYS`). A cleanup runs every 15 minutes.
- Several workstations can load the same file. Each one's scans are saved in the browser first and
  sent to the server every few seconds, so desks see each other's checkouts and a dropped connection
  loses nothing.
- "Download this workstation's file" is built in the browser from its own record, so it works even
  if the server can't be reached. "Download all workstations" comes from the server.

## Settings (environment variables)

| Variable | Default | Meaning |
|---|---|---|
| `PORT` | `8080` | Listen port |
| `BASE_PATH` | `/` | Path the app is served under, e.g. `/offlineplus` |
| `DATABASE_URL` or `PGHOST`, `PGPORT`, `PGUSER`, `PGPASSWORD`, `PGDATABASE` | | PostgreSQL connection |
| `RETENTION_DAYS` | `7` | Longest time an export is kept |
| `COOKIE_SECURE` | `true` | Set `false` only for local testing over plain HTTP |
| `STATIC_DIR` | `/app/ui` | Built UI files |

`offlineplus healthcheck` exits 0 when the server answers; the recipe uses it as the ready check.

## Build and run

```sh
podman build -t docker.io/texasman35/koha-offlineplus:latest -f webapp/Containerfile .   # from the repo root
podman push docker.io/texasman35/koha-offlineplus:latest
```

Local development:

```sh
cd webapp/server && DATABASE_URL=postgres://localhost/offlineplus COOKIE_SECURE=false STATIC_DIR=../ui/dist cargo run
cd webapp/ui && npm install && npm run dev      # proxies /api to :8080
cargo test            # in server/
npm test              # in ui/
```

## Deploying next to Koha.pro

Virtualmin Podman won't put two public web recipes at the root of one virtual server, so OfflinePlus
runs on its own virtual server (e.g. `offlineplus.koha.pro`) with `BASE_PATH=/`. To keep the
`koha.pro/offlineplus` address that the plugin shows, add this to the koha.pro Apache config
(both the port 80 and 443 VirtualHosts), above its existing `ProxyPass` lines:

```apache
ProxyPass /offlineplus !
Redirect 302 /offlineplus https://offlineplus.koha.pro/
```

Then `sudo apachectl configtest && sudo systemctl reload apache2` (or `httpd` on RHEL-family systems).
