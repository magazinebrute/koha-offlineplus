<picture>
  <source media="(prefers-color-scheme: dark)" srcset="brand/offlineplus-logo-dark.svg">
  <img src="brand/offlineplus-logo-light.svg" alt="Koha OfflinePlus" width="460">
</picture>

# Koha OfflinePlus

Offline circulation for Koha that anyone at the desk can use. It replaces the Windows-only
offline circulation tool with two parts:

- **Koha plugin.** Pick a branch, then **Export** a KohaPlus file for offline use, or **Import**
  the transactions recorded while offline.
- **Web app.** Load the export file in any browser, scan patrons and items while the network is
  down, then download a transactions file for the plugin. Patron and circulation data stay in that
  browser only and never reach the server, which just serves the app (Rust, Svelte, one small Podman
  container set up through Virtualmin, no database). The browser deletes the data when the file expires.

## Status

| Step | State |
|---|---|
| 1. File format | Draft: [docs/format.md](docs/format.md), [schemas](schemas), [examples](examples) |
| 2. Koha plugin | First version: [plugin/](plugin), not yet tested on a live Koha |
| 3. Web app | Not started |
| 4. Launch | Not started |

The files in `examples/` are made-up sample data.

## Validating a file

```sh
pip install check-jsonschema
check-jsonschema --schemafile schemas/kohaplus-export.schema.json examples/export.example.kohaplus.json
check-jsonschema --schemafile schemas/kohaplus-transactions.schema.json examples/transactions.example.kohaplus-tx.json
```
