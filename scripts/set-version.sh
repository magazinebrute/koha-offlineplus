#!/bin/sh
# Sets the version everywhere it is written: the Koha plugin and the desktop apps.
#   scripts/set-version.sh 0.3.2      (a leading "v", as in a tag name, is dropped)
# The release workflows run this with the release's tag name, so the files attached to a
# release always carry that release's number even if nobody bumped it by hand.
# Needs Node (works the same on Linux, Mac and Windows runners).
set -eu
cd "$(dirname "$0")/.."
exec node - "${1:-}" <<'JS'
const fs = require('fs');
const v = String(process.argv[2]).replace(/^v/, '');
if (!/^\d+\.\d+\.\d+$/.test(v)) { console.error(`not a version: ${process.argv[2]}`); process.exit(1); }
const edit = (file, fn) => {
  const before = fs.readFileSync(file, 'utf8'), after = fn(before);
  if (after === before && !before.includes(v)) throw new Error(`no version found in ${file}`);
  fs.writeFileSync(file, after);
};
edit('plugin/Koha/Plugin/Pro/Koha/OfflinePlus.pm', (s) => s.replace(/^our \$VERSION = '[^']*';/m, `our $VERSION = '${v}';`));
edit('webapp/desktop/Cargo.toml', (s) => s.replace(/^version = "[^"]*"/m, `version = "${v}"`));
edit('webapp/desktop/Cargo.lock', (s) => s.replace(/(name = "offlineplus-desktop"\r?\nversion = ")[^"]*"/, `$1${v}"`));
for (const f of ['package.json', 'tauri.conf.json', 'package-lock.json']) {
  edit(`webapp/desktop/${f}`, (s) => {
    const j = JSON.parse(s);
    j.version = v;
    if (j.packages && j.packages['']) j.packages[''].version = v;
    return JSON.stringify(j, null, 2) + '\n';
  });
}
console.log(`version set to ${v}`);
JS
