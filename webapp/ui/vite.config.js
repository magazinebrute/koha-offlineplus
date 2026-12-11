import { defineConfig } from 'vite';
import { svelte } from '@sveltejs/vite-plugin-svelte';
import { createHash } from 'node:crypto';
import { readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join, relative, sep } from 'node:path';

// Tells the offline cache (public/sw.js) which files make up this build, so it can copy them all
// on the first visit, and gives it a version name that changes whenever any file changes.
// Older .woff fonts are left out: every browser that can install the app uses the .woff2 ones.
function offlineFiles() {
  let outDir;
  return {
    name: 'offlineplus-offline-files',
    apply: 'build',
    configResolved(c) { outDir = c.build.outDir; },
    writeBundle() {
      const walk = (d) => readdirSync(d, { withFileTypes: true }).flatMap((e) => (e.isDirectory() ? walk(join(d, e.name)) : [join(d, e.name)]));
      const files = walk(outDir)
        .map((f) => relative(outDir, f).split(sep).join('/'))
        .filter((f) => f !== 'sw.js' && !f.endsWith('.woff'))
        .sort();
      const hash = createHash('sha256');
      for (const f of files) hash.update(f).update(readFileSync(join(outDir, f)));
      const sw = join(outDir, 'sw.js');
      writeFileSync(sw, `self.__OFFLINEPLUS_FILES__ = ${JSON.stringify(files)};\nself.__OFFLINEPLUS_VERSION__ = '${hash.digest('hex').slice(0, 12)}';\n\n${readFileSync(sw, 'utf8')}`);
    },
  };
}

// base './' keeps every URL relative, so the app works under any path (e.g. /offlineplus/).
export default defineConfig({
  base: './',
  plugins: [svelte(), offlineFiles()],
});
