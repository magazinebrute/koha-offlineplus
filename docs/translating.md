# Translating Koha OfflinePlus

Koha OfflinePlus has three pieces that people see, and two sets of strings:

| Piece | Strings | Language comes from |
|---|---|---|
| Koha plugin pages, import messages, weekly email | `plugin/Koha/Plugin/Pro/Koha/OfflinePlus/i18n/<lang>.json` | The staff user's Koha language (`LANG`). The email uses the language set for each library on the plugin's **Configure** page |
| Web app | `webapp/ui/src/i18n/<lang>.json` | The language menu in the app, then the browser's language. The choice is remembered on each computer |
| Windows app | Same files as the web app (it runs the same interface) | Same as the web app. The start-up splash follows Windows' language |

## Shipped languages

| Code | Language | State |
|---|---|---|
| `en` | English | Source text |
| `es` | Español | Draft, needs review by a native speaker |
| `fr` | Français | Draft, needs review by a native speaker |
| `cy` | Cymraeg (Welsh) | Draft, needs review by a native speaker |
| `gd` | Gàidhlig (Scottish Gaelic) | Draft, needs careful review by a native speaker |
| `ga` | Gaeilge (Irish) | Draft, needs careful review by a native speaker |

## The file format

Each file is one flat JSON object: `"key": "text"`. `en.json` holds every key and is the source.

- `_language` is the language's own name, shown in menus. `_dir` may be `"rtl"` for right-to-left
  languages.
- `{name}` is a placeholder. Keep every placeholder from the English text, in whatever order the
  sentence needs. The tests fail if one is lost or added.
- A key you leave out, or leave empty, shows in English. Partial translations are fine.
- Some placeholders become links or code in the page (`{app_link}`, `{windows_link}`, `{koc}`,
  `{cron}`, `{smtp_link}`, `{pref}`). Place them where the link belongs in your sentence.
- `{windows_link}` reads as the key `windows_app` ("Windows app"), so write the surrounding
  sentence to fit it (for example French "dans l'{windows_link}").

How a language is picked: `fr-CA` uses `fr-ca.json` if it exists, otherwise `fr.json`, otherwise
English. So `fr.json` covers every French-speaking region, and a regional file can override just
the keys that differ.

## Adding a language

1. Copy `en.json` to `<code>.json` in both folders, using the base language code (`de`, `pt`) or a
   full tag if the variant matters (`pt-br`). Use lower case.
2. Translate the values. Leave the keys alone.
3. Run the tests: `cd plugin && prove -I. -It/lib t/` and `cd webapp/ui && npm test`.
4. Add the language to the splash text in `webapp/desktop/splash/index.html`.

## Money

Amounts use the currency of the export file (Koha's active currency, see
[format.md](format.md)) and the number style of the chosen language and the browser's region:
£12.50 in the UK, 12,50 € in France, €12.50 on Irish-language screens. Staff may type
a decimal comma when recording a payment. Files from plugins older than 0.3.0 carry no currency,
so amounts show without a sign.

## What is not translated yet

- The plugin's name and one-line description in Koha's plugin list (Koha reads them from the
  plugin's metadata, which has one language).
- Plural forms use neutral wording such as "transaction(s)". Welsh, Gaelic and Irish have several
  plural forms; if reviewers find the wording awkward, the next step is gettext-style plurals.
