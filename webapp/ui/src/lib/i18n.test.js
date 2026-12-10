import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync, readdirSync } from 'node:fs';
import { pickLanguage, fill, lookup, formatAmount } from './i18n.js';

const dir = new URL('../i18n/', import.meta.url);
const catalogues = Object.fromEntries(
  readdirSync(dir).filter((f) => f.endsWith('.json')).map((f) => [f.slice(0, -5), JSON.parse(readFileSync(new URL(f, dir)))]),
);
const codes = Object.keys(catalogues);

test('ships English, Spanish, French, Welsh, Scottish Gaelic and Irish', () => {
  assert.deepEqual(codes.sort(), ['cy', 'en', 'es', 'fr', 'ga', 'gd']);
});

test('picking a language', () => {
  assert.equal(pickLanguage(['es-ES'], codes), 'es');
  assert.equal(pickLanguage(['de-DE', 'fr-CA'], codes), 'fr', 'first supported tag wins');
  assert.equal(pickLanguage(['en-GB', 'cy'], codes), 'en', 'English is a real choice, not only a fallback');
  assert.equal(pickLanguage([null, 'ga-IE'], codes), 'ga', 'a missing saved choice is skipped');
  assert.equal(pickLanguage(['de'], codes), 'en');
  assert.equal(pickLanguage([], codes), 'en');
});

test('placeholders and fallback', () => {
  assert.equal(fill('Due {date} ({days} days)', { date: 'Mon', days: 14 }), 'Due Mon (14 days)');
  assert.equal(fill('{a} {b}', { a: 1 }), '1 {b}', 'missing values stay visible');
  const cats = { en: { a: 'A {x}', b: 'B' }, xx: { a: 'Ä {x}' } };
  assert.equal(lookup(cats, 'xx', 'a', { x: 1 }), 'Ä 1');
  assert.equal(lookup(cats, 'xx', 'b'), 'B', 'missing key falls back to English');
  assert.equal(lookup(cats, 'xx', 'zz'), 'zz', 'unknown key shows the key');
});

test('every catalogue matches English', () => {
  const en = catalogues.en;
  const ph = (s) => [...String(s).matchAll(/\{(\w+)\}/g)].map((m) => m[1]).sort().join(',');
  for (const code of codes.filter((c) => c !== 'en')) {
    const cat = catalogues[code];
    assert.deepEqual(Object.keys(cat).filter((k) => !(k in en)), [], `${code} has no keys English lacks`);
    assert.deepEqual(Object.keys(en).filter((k) => !k.startsWith('_') && !(k in cat)), [], `${code} translates every key`);
    for (const k of Object.keys(cat).filter((k) => !k.startsWith('_'))) {
      assert.equal(ph(cat[k]), ph(en[k]), `${code} ${k} keeps its placeholders`);
    }
  }
});

test('every key the screens use exists in English', () => {
  const src = new URL('../', import.meta.url);
  const files = ['App.svelte', ...readdirSync(new URL('screens/', src)).map((f) => `screens/${f}`), ...readdirSync(new URL('lib/', src)).map((f) => `lib/${f}`)]
    .filter((f) => /\.(svelte|js)$/.test(f) && !f.endsWith('.test.js') && !f.startsWith('lib/i18n'));
  const used = new Set();
  for (const f of files) {
    for (const m of readFileSync(new URL(f, src), 'utf8').matchAll(/\bt\('([a-z0-9_]+)'/g)) used.add(m[1]);
  }
  assert.ok(used.size > 100, `found ${used.size} keys`);
  assert.deepEqual([...used].filter((k) => !(k in catalogues.en)), []);
  for (const prefix of ['warning_', 'block_', 'tab_']) {
    assert.ok(Object.keys(catalogues.en).some((k) => k.startsWith(prefix)), prefix);
  }
});

test('money in the file\'s currency and the chosen language', () => {
  const nb = (s) => s.replace(/\u00a0|\u202f/g, ' ');
  assert.equal(formatAmount(1250, 'GBP', ['en']), '£12.50');
  assert.equal(nb(formatAmount(1250, 'EUR', ['fr'])), '12,50 €');
  assert.equal(nb(formatAmount(1250, 'EUR', ['es'])), '12,50 €');
  assert.equal(formatAmount(1250, 'EUR', ['ga', 'en']), '€12.50');
  assert.equal(formatAmount(123456, 'USD', ['en']), '$1,234.56');
  assert.equal(formatAmount(1250, null, ['en']), '12.50', 'no currency, no sign');
  assert.equal(formatAmount(1250, 'XYZZ', ['en']), '12.50', 'bad code, no sign');
});
