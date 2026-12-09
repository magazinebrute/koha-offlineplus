// Pure circulation logic, shared by the screens and tested in circ.test.js.

const pad = (n) => String(n).padStart(2, '0');

export function localYMD(d = new Date()) {
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
}

// RFC 3339 in the browser's local time, e.g. 2026-12-09T09:14:02-06:00
export function localStamp(d = new Date()) {
  const off = -d.getTimezoneOffset();
  const sign = off >= 0 ? '+' : '-';
  const a = Math.abs(off);
  return `${localYMD(d)}T${pad(d.getHours())}:${pad(d.getMinutes())}:${pad(d.getSeconds())}${sign}${pad(Math.floor(a / 60))}:${pad(a % 60)}`;
}

export function addDays(ymd, days) {
  const [y, m, d] = ymd.split('-').map(Number);
  const dt = new Date(Date.UTC(y, m - 1, d + days));
  return `${dt.getUTCFullYear()}-${pad(dt.getUTCMonth() + 1)}-${pad(dt.getUTCDate())}`;
}

export function prettyDate(ymd) {
  if (!ymd) return '';
  const [y, m, d] = ymd.slice(0, 10).split('-').map(Number);
  return new Date(Date.UTC(y, m - 1, d)).toLocaleDateString(undefined, {
    weekday: 'short', month: 'short', day: 'numeric', timeZone: 'UTC',
  });
}

export function cents(s) {
  return Math.round(parseFloat(s || '0') * 100);
}

export function money(c) {
  return (c / 100).toFixed(2);
}

export function uuid() {
  if (crypto.randomUUID) return crypto.randomUUID();
  const b = crypto.getRandomValues(new Uint8Array(16));
  b[6] = (b[6] & 0x0f) | 0x40;
  b[8] = (b[8] & 0x3f) | 0x80;
  const h = [...b].map((x) => x.toString(16).padStart(2, '0')).join('');
  return `${h.slice(0, 8)}-${h.slice(8, 12)}-${h.slice(12, 16)}-${h.slice(16, 20)}-${h.slice(20)}`;
}

function fold(s) {
  return s.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase();
}

// Live state on top of the export: who has what, and what has been paid offline.
export class Ledger {
  constructor(exportDoc) {
    this.patrons = new Map(exportDoc.patrons.map((p) => [p.cardnumber, p]));
    this.items = new Map(exportDoc.items.map((i) => [i.barcode, i]));
    this.paymentTypes = exportDoc.payment_types?.length ? exportDoc.payment_types : [{ code: 'CASH', description: 'Cash' }];
    this.overlay = new Map();   // barcode -> { checked_out_to, due_date, hold_for, status }
    this.paid = new Map();      // charge id -> cents paid offline
    this.extraPaid = new Map(); // cardnumber -> cents paid without a specific charge
    this.ids = new Set();
    this.txs = [];
  }

  item(barcode) {
    const base = this.items.get(barcode);
    const o = this.overlay.get(barcode);
    if (!base && !o) return null;
    return { barcode, title: '', status: 'available', ...base, ...o, known: !!base };
  }

  patron(card) {
    return this.patrons.get(card) || null;
  }

  // Patrons whose name holds every word typed, in any order ("maria garcia" finds "Garcia, Maria").
  searchName(query, limit = 25) {
    const words = fold(query).split(/[\s,]+/).filter(Boolean);
    if (!words.length) return [];
    const out = [];
    for (const p of this.patrons.values()) {
      const name = fold(p.display_name || '');
      if (words.every((w) => name.includes(w))) out.push(p);
    }
    out.sort((a, b) => (a.display_name || '').localeCompare(b.display_name || ''));
    return out.slice(0, limit);
  }

  // What a typed or scanned value means: a card, a list of name matches, or nothing.
  lookup(query) {
    const q = query.trim();
    if (!q) return { kind: 'empty' };
    if (this.patrons.has(q)) return { kind: 'card', card: q };
    if (!/\p{L}/u.test(q)) return { kind: 'card', card: q }; // unknown card; Koha matches it on import
    const matches = this.searchName(q);
    if (matches.length === 1) return { kind: 'card', card: matches[0].cardnumber };
    if (!matches.length) return !/\s/.test(q) && /\d/.test(q) ? { kind: 'card', card: q } : { kind: 'none', query: q };
    return { kind: 'pick', matches };
  }

  // Outstanding charges after offline payments, oldest first.
  charges(card) {
    const p = this.patrons.get(card);
    if (!p) return [];
    let loose = this.extraPaid.get(card) || 0;
    const out = [];
    for (const c of p.charges || []) {
      let left = cents(c.amount_outstanding) - (this.paid.get(c.id) || 0);
      const take = Math.min(left, loose);
      left -= take;
      loose -= take;
      if (left > 0) out.push({ ...c, left });
    }
    return out;
  }

  balance(card) {
    return this.charges(card).reduce((s, c) => s + c.left, 0);
  }

  checkoutsFor(card) {
    const out = [];
    for (const [barcode] of this.overlay) {
      const i = this.item(barcode);
      if (i.checked_out_to === card) out.push(i);
    }
    return out;
  }

  // Current checkouts: Koha's count at export time, adjusted by what happened offline.
  checkoutCount(card) {
    let n = this.patrons.get(card)?.checkouts_count ?? 0;
    for (const [barcode] of this.overlay) {
      const before = this.items.get(barcode)?.checked_out_to === card;
      const now = this.item(barcode).checked_out_to === card;
      if (now && !before) n++;
      if (before && !now) n--;
    }
    return Math.max(0, n);
  }

  // Applies a transaction once. Returns false if it was already known.
  apply(t) {
    if (this.ids.has(t.id)) return false;
    this.ids.add(t.id);
    this.txs.push(t);
    const cur = this.item(t.barcode) || {};
    if (t.type === 'checkout' || t.type === 'renew') {
      this.overlay.set(t.barcode, { ...this.overlay.get(t.barcode), status: 'checked_out', checked_out_to: t.cardnumber, due_date: t.due_date,
        hold_for: cur.hold_for === t.cardnumber ? null : cur.hold_for });
    } else if (t.type === 'return') {
      this.overlay.set(t.barcode, { ...this.overlay.get(t.barcode), checked_out_to: null, due_date: null,
        status: cur.hold_for ? 'on_hold_shelf' : 'available' });
    } else if (t.type === 'payment') {
      let left = cents(t.amount);
      const owed = this.charges(t.cardnumber);
      const targets = t.charge_ids?.length ? owed.filter((c) => t.charge_ids.includes(c.id)) : owed;
      for (const c of targets) {
        const take = Math.min(left, c.left);
        this.paid.set(c.id, (this.paid.get(c.id) || 0) + take);
        left -= take;
      }
      if (left > 0) this.extraPaid.set(t.cardnumber, (this.extraPaid.get(t.cardnumber) || 0) + left);
    }
    return true;
  }
}

// Warnings for checking an item out to a card, per docs/format.md.
export function checkoutWarnings(ledger, card, barcode) {
  const w = [];
  const p = ledger.patron(card);
  const i = ledger.item(barcode);
  if (!p) w.push('unknown_patron');
  else if (p.blocks?.length) w.push('patron_blocked');
  if (!i) w.push('unknown_barcode');
  else {
    if (i.hold_for && i.hold_for !== card) w.push('item_on_hold_for_other');
    if (['lost', 'withdrawn', 'not_for_loan', 'in_transit', 'damaged'].includes(i.status)) w.push('item_not_available');
  }
  return w;
}

export const WARNING_TEXT = {
  unknown_patron: 'This card is not in the file. It may be from another branch; Koha will match it on import.',
  patron_blocked: 'This patron has a block.',
  unknown_barcode: 'This barcode is not in the file.',
  item_on_hold_for_other: 'This item is on hold for another patron.',
  item_not_available: 'Koha lists this item as not available.',
  payment_over_balance: 'This is more than the patron owes. Koha will keep the extra as a credit.',
};

export const BLOCK_TEXT = {
  expired: 'Card expired',
  debarred: 'Restricted',
  lost_card: 'Card reported lost',
  gone_no_address: 'Address unknown',
  fines_over_limit: 'Fines over the limit',
};

// The transactions file for the Koha plugin, from this workstation's own transactions.
export function transactionsFile(session, workstation, txs, generatedAt = localStamp()) {
  const strip = ({ seq, workstation: _w, ...t }) => t;
  const mine = txs.filter((t) => !t.workstation || t.workstation.id === workstation.id).map(strip);
  mine.sort((a, b) => Date.parse(a.at) - Date.parse(b.at));
  const counts = { checkout: 0, return: 0, renew: 0, payment: 0 };
  for (const t of mine) counts[t.type]++;
  return {
    format: 'kohaplus-transactions',
    version: 1,
    serial: session.serial,
    export_id: session.export_id,
    branch: session.branch,
    workstation: { id: workstation.id, name: workstation.name },
    generated_at: generatedAt,
    generator: { name: 'Koha OfflinePlus web', version: '0.1.0' },
    transactions: mine,
    counts,
  };
}
