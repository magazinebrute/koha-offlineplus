import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { readExport, gzip, FileError, MAX_KEEP_DAYS } from './exportfile.js';

const example = JSON.parse(readFileSync(new URL('../../../../examples/export.example.kohaplus.json', import.meta.url)));
const enc = (o) => new TextEncoder().encode(JSON.stringify(o));
const DAY = 86400000;

function fresh(patch = {}) {
  const now = Date.now();
  return { ...example, created_at: new Date(now - DAY).toISOString(), expires_at: new Date(now + 3 * DAY).toISOString(), ...patch };
}

async function code(p) {
  try { await p; } catch (e) { assert.ok(e instanceof FileError, e); return e.code; }
  assert.fail('expected an error');
}

test('reads a plain export and drops its access key', async () => {
  const { session, doc } = await readExport(enc(fresh()));
  assert.equal(doc.access_key, undefined);
  assert.equal(session.branch.code, 'CPL');
  assert.equal(session.serial, example.serial);
  assert.deepEqual(session.counts, { patrons: example.patrons.length, items: example.items.length });
});

test('reads a gzipped export', async () => {
  const { session } = await readExport(await gzip(enc(fresh())));
  assert.equal(session.export_id, example.export_id);
});

test('reads the shipped .gz example when it is still valid', async () => {
  const bytes = readFileSync(new URL('../../../../examples/CPL-2026-12-08.kohaplus.json.gz', import.meta.url));
  const created = Date.parse('2026-12-08T12:00:00Z');
  const { session } = await readExport(new Uint8Array(bytes), created + DAY);
  assert.equal(session.branch.code, 'CPL');
});

test('keeps data until the file expires, but never past the cap', async () => {
  const now = Date.now();
  const long = fresh({ created_at: new Date(now).toISOString(), expires_at: new Date(now + 90 * DAY).toISOString() });
  const { session } = await readExport(enc(long), now);
  assert.equal(Date.parse(session.expires_at), now + MAX_KEEP_DAYS * DAY);
});

test('rejects bad files with a reason staff can act on', async () => {
  assert.equal(await code(readExport(new Uint8Array([0x1f, 0x8b, 1, 2, 3]))), 'gunzip');
  assert.equal(await code(readExport(new TextEncoder().encode('nope'))), 'not_json');
  assert.equal(await code(readExport(enc({ format: 'kohaplus-transactions' }))), 'is_transactions');
  assert.equal(await code(readExport(enc({ format: 'other' }))), 'not_export');
  assert.equal(await code(readExport(enc(fresh({ version: 9 })))), 'newer');
  assert.equal(await code(readExport(enc(fresh({ serial: 'x' })))), 'invalid');
  assert.equal(await code(readExport(enc(fresh({ items: null })))), 'invalid');
  assert.equal(await code(readExport(enc(fresh({ expires_at: new Date(Date.now() - 1000).toISOString() })))), 'expired');
});

test('every file error has text', () => {
  const en = JSON.parse(readFileSync(new URL('../i18n/en.json', import.meta.url)));
  for (const c of ['gunzip', 'not_json', 'is_transactions', 'not_export', 'newer', 'invalid', 'expired']) assert.ok(en[`file_${c}`], c);
});

test('keeps the currency when it is a valid ISO code', async () => {
  assert.equal((await readExport(enc(fresh()))).session.currency, 'USD');
  assert.equal((await readExport(enc(fresh({ currency: 'GBP' })))).session.currency, 'GBP');
  const { currency: _c, ...old } = fresh();
  assert.equal((await readExport(enc(old))).session.currency, null, 'older plugins send none');
  assert.equal((await readExport(enc(fresh({ currency: 'pounds' })))).session.currency, null);
});
