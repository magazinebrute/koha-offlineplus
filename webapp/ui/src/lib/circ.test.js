import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { gunzipSync } from 'node:zlib';
import { Ledger, addDays, checkoutWarnings, transactionsFile, uuid, localStamp, money } from './circ.js';

const exp = JSON.parse(gunzipSync(readFileSync(new URL('../../../../examples/CPL-2026-12-08.kohaplus.json.gz', import.meta.url))));
const MARIA = '21000000012345';
const SAM = '21000000067890';
const tx = (o) => ({ id: uuid(), at: localStamp(), ...o });

test('dates', () => {
  assert.equal(addDays('2026-12-09', 14), '2026-12-23');
  assert.equal(addDays('2026-12-25', 14), '2027-01-08');
  assert.match(localStamp(new Date()), /^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}[+-]\d{2}:\d{2}$/);
});

test('checkout, return and hold shelf', () => {
  const l = new Ledger(exp);
  assert.equal(l.item('31000000222222').checked_out_to, MARIA);
  l.apply(tx({ type: 'return', barcode: '31000000222222' }));
  assert.equal(l.item('31000000222222').status, 'available');
  l.apply(tx({ type: 'checkout', cardnumber: MARIA, barcode: '31000000111111', due_date: '2026-12-23' }));
  assert.equal(l.item('31000000111111').checked_out_to, MARIA);
  assert.deepEqual(l.checkoutsFor(MARIA).map((i) => i.barcode), ['31000000111111']);
  assert.equal(l.checkoutCount(MARIA), 2, 'export said 2; one returned, one new');
  // Sam's hold item checked out to Sam clears the hold
  l.apply(tx({ type: 'checkout', cardnumber: SAM, barcode: '31000000333333', due_date: '2026-12-23' }));
  assert.equal(l.item('31000000333333').hold_for, null);
});

test('same transaction applied twice counts once', () => {
  const l = new Ledger(exp);
  const t = tx({ type: 'return', barcode: '31000000222222' });
  assert.equal(l.apply(t), true);
  assert.equal(l.apply({ ...t }), false);
  assert.equal(l.txs.length, 1);
});

test('warnings', () => {
  const l = new Ledger(exp);
  assert.deepEqual(checkoutWarnings(l, MARIA, '31000000111111'), []);
  assert.deepEqual(checkoutWarnings(l, MARIA, '31000000333333'), ['item_on_hold_for_other']);
  assert.deepEqual(checkoutWarnings(l, SAM, '31000000333333'), ['patron_blocked']);
  assert.deepEqual(checkoutWarnings(l, '999', 'nope'), ['unknown_patron', 'unknown_barcode']);
});

test('payments reduce charges', () => {
  const l = new Ledger(exp);
  assert.equal(money(l.balance(SAM)), '3.50');
  l.apply(tx({ type: 'payment', cardnumber: SAM, amount: '1.00', payment_type: 'CASH', charge_ids: [77140] }));
  assert.deepEqual(l.charges(SAM).map((c) => c.id), [77012]);
  l.apply(tx({ type: 'payment', cardnumber: SAM, amount: '2.00', payment_type: 'CASH' }));
  assert.equal(money(l.balance(SAM)), '0.50');
});

test('transactions file holds only this workstation', () => {
  const me = { id: uuid(), name: 'Front desk 1' };
  const other = { id: uuid(), name: 'Desk 2' };
  const txs = [
    { ...tx({ type: 'return', barcode: 'A', at: '2026-12-09T10:00:00-06:00' }), workstation: me, seq: 2 },
    { ...tx({ type: 'return', barcode: 'B' }), workstation: other, seq: 3 },
    tx({ type: 'return', barcode: 'C', at: '2026-12-09T09:00:00-06:00' }),
  ];
  const f = transactionsFile({ serial: exp.serial, export_id: exp.export_id, branch: exp.branch }, me, txs);
  assert.deepEqual(f.transactions.map((t) => t.barcode), ['C', 'A'], 'sorted by time, other desk left out');
  assert.equal(f.transactions[0].seq, undefined);
  assert.equal(f.counts.return, 2);
});

test('find patrons by card or name', () => {
  const l = new Ledger(exp);
  assert.deepEqual(l.lookup(MARIA), { kind: 'card', card: MARIA });
  assert.deepEqual(l.lookup('maria garcia'), { kind: 'card', card: MARIA });
  assert.deepEqual(l.lookup('GARCÍA'), { kind: 'card', card: MARIA });
  assert.deepEqual(l.lookup('99999'), { kind: 'card', card: '99999' }, 'unknown card still lends');
  assert.equal(l.lookup('Zebediah').kind, 'none');
  assert.equal(l.lookup('a').kind, 'pick');
  assert.equal(l.lookup('   ').kind, 'empty');
});
