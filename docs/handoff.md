# Koha OfflinePlus: where things stand (Dec 8, 2026)

## Decided
- Two parts: a Koha plugin (.kpz) and a web app (Rust API, Svelte, PostgreSQL, Podman container, set up through a Virtualmin YAML file).
- Plugin: branch dropdown, Export, Import. Each branch gets a constant serial (`kp-<uuid>`). The export is gzip JSON with home-branch patrons only. There's a weekly emailed export, sent through Koha's nightly plugin cron on a chosen weekday.
- Web app: no login. A cookie remembers the branch. Data is wiped after 7 days. Many workstations can load one file. The loan period is set per session, 14 days by default. Fines and fees payments sync back on import.
- Logo: "Signal Plus", with Koha in navy #002f65, Offline in blue #1667c9 and Plus in green #1f9a55.

## Where everything is
- Repo: https://github.com/magazinebrute/koha-offlineplus (private, saved to this project)
  - docs/format.md: the file format spec. schemas/ and examples/ hold the JSON schemas and sample files.
  - brand/: logo SVG and PNG files.
- Logo canvas: https://claude.ai/artifact/7wc964A7Shc51JmB5b6pBU
- Web app screen designs: https://claude.ai/artifact/37GuZCePzWGfFkYuDTfkoL

## Open
- Access key next to the serial (recommended, assumed in the spec): waiting on Rudy's answer.
- Virtualmin YAML: need an example file or the plugin's repo.
- Exact koha.pro colours, if different from the ones above.

## Next steps
1. Build the Koha plugin (step 2).
2. Build the web app (step 3).
3. Launch: .kpz release, landing page, hosted app (step 4).
