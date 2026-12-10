# Koha OfflinePlus plugin

Requires Koha 24.05 or later.

## Install

1. Build the package: `./build.sh` (writes `dist/koha-offlineplus-<version>.kpz`), or download it from a release.
2. In Koha, make sure plugins are enabled (`enable_plugins` in `koha-conf.xml`).
3. Go to **Administration › Manage plugins › Upload plugin** and upload the `.kpz`.
4. Open **Configure** to set the weekly email addresses and the day for each library.

The weekly email goes out through `misc/cronjobs/plugins_nightly.pl`, which is in Koha's standard
crontab. If your server doesn't run it, add it:

```
0 2 * * * koha-foreach --chdir --enabled /usr/share/koha/bin/cronjobs/plugins_nightly.pl
```

## Use

Open **Tools › Koha OfflinePlus**:

1. **Choose a library.**
2. **Export** downloads `<branch>-<date>.kohaplus.json.gz` for any app that reads the KohaPlus format.
3. **Import** takes the transactions files from one or more workstations (or old `.koc` files) and
   replays them through Koha's circulation. Anything already imported is skipped, and anything that
   needs a person (conflicts, unknown barcodes) is listed in the results.

## Languages

The plugin's pages follow the language each staff member picks in Koha's staff interface
(Koha's `LANG`). Spanish, French, Welsh, Scottish Gaelic and Irish ship with it; a region such as
`es-ES` or `fr-CA` uses the base language, and anything without a translation shows in English.
The weekly email has its own language for each library, set on the **Configure** page; it starts
as the first language in Koha's `language` system preference. See
[docs/translating.md](../docs/translating.md) to add or fix a language.

## What it stores

| Table | Purpose |
|---|---|
| `branches` | Each library's permanent serial. Kept on uninstall, so serials never change |
| `processed` | Every imported transaction ID and its result, so nothing is applied twice |
| `log` | Exports downloaded or emailed |

## Develop

```
cd plugin
prove -I. -It/lib t/        # format and translation tests, no Koha needed
./build.sh
```
