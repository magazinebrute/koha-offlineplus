// App state: the loaded export, this workstation, and every scan made here.
// All library data stays in this browser (see db.js). Nothing is sent to any server.

import { Ledger, localStamp, localYMD, transactionsFile, uuid } from './circ.js';
import { readExport, gzip, gunzip, FileError } from './exportfile.js';
import * as db from './db.js';
import { t } from './i18n.svelte.js';

const WS_KEY = 'kp-workstation';
const SETTINGS_KEY = 'kp-settings';
const ACTIVE_KEY = 'kp-active';

function read(key, fallback) {
  try { return JSON.parse(localStorage.getItem(key)) ?? fallback; } catch { return fallback; }
}
function write(key, value) {
  try {
    if (value === null) localStorage.removeItem(key);
    else localStorage.setItem(key, JSON.stringify(value));
  } catch { /* storage full or blocked */ }
}

function loadWorkstation() {
  let ws = read(WS_KEY, null);
  if (!ws?.id) {
    ws = { id: uuid(), name: `Workstation ${Math.floor(1000 + Math.random() * 9000)}` };
    write(WS_KEY, ws);
  }
  return ws;
}

export const app = $state({
  phase: 'starting',   // starting | load | ready
  tab: 'checkout',
  session: null,
  error: '',
  busy: false,
  pending: 0,          // scans on this computer not yet in a downloaded file
  leftovers: [],       // other files with scans not yet downloaded: { session, count, expired }
  version: 0,          // bumped whenever the ledger changes, so views recompute
  workstation: loadWorkstation(),
  settings: { loanDays: 14, ...read(SETTINGS_KEY, {}) },
});

let ledger = null;
let timer = null;

export const getLedger = () => ledger;

const expired = (session, now = Date.now()) => Date.parse(session.expires_at) <= now;

function unsent(row, txs) {
  const done = new Set(row.downloaded || []);
  return txs.filter((x) => !done.has(x.id));
}

// Deletes what has expired. A file's patron and item lists go when it expires; its scans
// stay until they have been downloaded, so no work is lost.
async function housekeeping() {
  const left = [];
  for (const row of await db.listExports()) {
    const txs = await db.txsFor(row.export_id);
    const count = unsent(row, txs).length;
    const gone = expired(row.session);
    if (gone && !count) { await db.deleteExport(row.export_id); continue; }
    if (gone && row.payload) await db.dropPayload(row.export_id);
    if (row.export_id !== app.session?.export_id && count) left.push({ session: row.session, count, expired: gone });
  }
  app.leftovers = left;
}

// Settles once start() has finished, so a file opened from the Files app waits for it.
let markStarted;
export const started = new Promise((r) => (markStarted = r));

export async function start() {
  try {
    await db.open();
    await housekeeping();
    const row = await db.getExport(read(ACTIVE_KEY, null));
    if (row?.payload && !expired(row.session)) await enter(row);
    else app.phase = 'load';
  } catch {
    app.phase = 'load';
    app.error = t('storage_blocked');
  } finally {
    markStarted();
  }
}

export async function loadFile(file) {
  app.busy = true;
  app.error = '';
  try {
    const { session, doc } = await readExport(new Uint8Array(await file.arrayBuffer()));
    const payload = new Blob([await gzip(new TextEncoder().encode(JSON.stringify(doc)))]);
    const old = await db.getExport(session.export_id);
    await db.putExport({ export_id: session.export_id, session, payload, loaded_at: new Date().toISOString(), downloaded: old?.downloaded || [] });
    write(ACTIVE_KEY, session.export_id);
    // Ask the browser not to clear this site's data when the disk runs low.
    navigator.storage?.persist?.().catch(() => {});
    await enter(await db.getExport(session.export_id));
  } catch (e) {
    app.error = e instanceof FileError ? t(`file_${e.code}`) : t('storage_blocked');
  } finally {
    app.busy = false;
  }
}

async function enter(row) {
  const doc = JSON.parse(new TextDecoder().decode(await gunzip(new Uint8Array(await row.payload.arrayBuffer()))));
  ledger = new Ledger(doc);
  const txs = (await db.txsFor(row.export_id)).sort((a, b) => Date.parse(a.at) - Date.parse(b.at));
  for (const { export_id: _e, ...x } of txs) ledger.apply({ ...x, workstation: app.workstation });
  app.session = row.session;
  app.pending = unsent(row, txs).length;
  app.phase = 'ready';
  app.version++;
  await housekeeping();
  clearInterval(timer);
  timer = setInterval(checkExpiry, 60_000);
}

async function checkExpiry() {
  if (!app.session || !expired(app.session)) return;
  stop();
  write(ACTIVE_KEY, null);
  await housekeeping().catch(() => {});
  app.error = t('data_expired');
}

// Records a transaction in memory and in this browser's storage.
export function record(tx) {
  const full = { id: uuid(), at: localStamp(), ...tx };
  for (const k of Object.keys(full)) if (full[k] === undefined || full[k] === null || full[k] === '') delete full[k];
  ledger.apply({ ...full, workstation: app.workstation });
  db.addTx(app.session.export_id, full).catch(() => { app.error = t('save_failed'); });
  app.pending++;
  app.version++;
  return full;
}

function save(doc, filename) {
  const url = URL.createObjectURL(new Blob([JSON.stringify(doc, null, 2)], { type: 'application/json' }));
  const a = Object.assign(document.createElement('a'), { href: url, download: filename });
  document.body.append(a);
  a.click();
  a.remove();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
}

export function fileName(session, workstation) {
  const slug = workstation.name.toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, '') || 'workstation';
  return `${session.branch.code}-${slug}-${localYMD()}.kohaplus-tx.json`;
}

// The transactions file for the Koha plugin, from this computer's own record.
export async function download() {
  const txs = getLedger().txs;
  save(transactionsFile(app.session, app.workstation, txs), fileName(app.session, app.workstation));
  await db.markDownloaded(app.session.export_id, txs.map((x) => x.id)).catch(() => {});
  app.pending = 0;
}

// Work left from another file (usually one that has expired): download it, then remove it.
export async function downloadLeftover(exportId) {
  const row = await db.getExport(exportId);
  if (!row) return;
  const txs = (await db.txsFor(exportId)).map(({ export_id: _e, ...x }) => x);
  save(transactionsFile(row.session, app.workstation, txs), fileName(row.session, app.workstation));
  await db.deleteExport(exportId);
  await housekeeping();
}

export function saveWorkstation(name) {
  app.workstation = { ...app.workstation, name: name.trim() || app.workstation.name };
  write(WS_KEY, app.workstation);
}

export function saveSettings(patch) {
  app.settings = { ...app.settings, ...patch };
  write(SETTINGS_KEY, app.settings);
}

function stop() {
  clearInterval(timer);
  app.session = null;
  app.phase = 'load';
  app.pending = 0;
  ledger = null;
}

// Deletes this library's data from this computer.
export async function forget() {
  if (app.pending) {
    app.error = t('forget_pending', { count: app.pending });
    return;
  }
  await db.deleteExport(app.session.export_id).catch(() => {});
  write(ACTIVE_KEY, null);
  stop();
  app.error = '';
  await housekeeping().catch(() => {});
}
