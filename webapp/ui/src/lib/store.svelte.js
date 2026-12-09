// App state: the loaded export, this workstation, and syncing transactions with the server.
// Every scan is saved in this browser first, so a dropped connection loses nothing.

import { Ledger, localStamp, uuid } from './circ.js';

const WS_KEY = 'kp-workstation';
const SETTINGS_KEY = 'kp-settings';
const pendingKey = (exportId) => `kp-pending-${exportId}`;

function read(key, fallback) {
  try { return JSON.parse(localStorage.getItem(key)) ?? fallback; } catch { return fallback; }
}
function write(key, value) {
  try { localStorage.setItem(key, JSON.stringify(value)); } catch { /* storage full or blocked */ }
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
  online: true,
  pending: 0,
  version: 0,          // bumped whenever the ledger changes, so views recompute
  workstation: loadWorkstation(),
  settings: { loanDays: 14, ...read(SETTINGS_KEY, {}) },
});

let ledger = null;
let lastSeq = 0;
let timer = null;

export const getLedger = () => ledger;

async function api(path, opts = {}) {
  const r = await fetch(`api/${path}`, { credentials: 'same-origin', ...opts });
  if (!r.ok) {
    let msg = `The server answered ${r.status}.`;
    try { msg = (await r.json()).error || msg; } catch { /* not JSON */ }
    const e = new Error(msg);
    e.status = r.status;
    throw e;
  }
  return r.status === 204 ? null : r.json();
}

export async function start() {
  try {
    const s = await api('session');
    await enter(s);
  } catch (e) {
    app.phase = 'load';
    if (e.status !== 401) app.error = 'Cannot reach the server. Check the connection and reload.';
  }
}

export async function loadFile(file) {
  app.busy = true;
  app.error = '';
  try {
    const s = await api('load', { method: 'POST', body: file, headers: { 'Content-Type': 'application/octet-stream' } });
    await enter(s);
  } catch (e) {
    app.error = e.message;
  } finally {
    app.busy = false;
  }
}

async function enter(session) {
  const doc = await api('dataset');
  ledger = new Ledger(doc);
  lastSeq = 0;
  app.session = session;
  for (const t of read(pendingKey(session.export_id), [])) ledger.apply({ ...t, workstation: app.workstation });
  app.pending = read(pendingKey(session.export_id), []).length;
  app.phase = 'ready';
  app.version++;
  await sync();
  clearInterval(timer);
  timer = setInterval(sync, 5000);
}

export async function sync() {
  if (!app.session) return;
  const key = pendingKey(app.session.export_id);
  const pending = read(key, []);
  try {
    if (pending.length) {
      await api('transactions', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ workstation: app.workstation, transactions: pending }),
      });
      const now = read(key, []);
      const sent = new Set(pending.map((t) => t.id));
      write(key, now.filter((t) => !sent.has(t.id)));
    }
    const res = await api(`transactions?since=${lastSeq}`);
    let changed = false;
    for (const t of res.transactions) changed = ledger.apply(t) || changed;
    lastSeq = res.last_seq;
    app.online = true;
    if (changed) app.version++;
  } catch (e) {
    app.online = false;
    if (e.status === 401) { stop(); app.error = 'This library’s data has expired on the server. Load a fresh file.'; }
  }
  app.pending = read(key, []).length;
}

// Records a transaction locally, then sends it in the background.
export function record(t) {
  const full = { id: uuid(), at: localStamp(), ...t };
  for (const k of Object.keys(full)) if (full[k] === undefined || full[k] === null || full[k] === '') delete full[k];
  ledger.apply({ ...full, workstation: app.workstation });
  const key = pendingKey(app.session.export_id);
  write(key, [...read(key, []), full]);
  app.pending++;
  app.version++;
  sync();
  return full;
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
  ledger = null;
}

export async function forget() {
  await sync();
  if (app.pending) {
    app.error = `${app.pending} scan(s) have not reached the server yet. Download your file before forgetting this library.`;
    return;
  }
  await api('forget', { method: 'POST' }).catch(() => {});
  stop();
}
