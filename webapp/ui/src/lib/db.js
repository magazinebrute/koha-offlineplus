// This browser's own storage (IndexedDB). Patron, item and circulation data live only here:
// nothing is sent to any server.
//
// exports: one row per loaded file { export_id, session, payload (gzipped JSON Blob or null
//          once expired), loaded_at, downloaded: [transaction ids already downloaded] }
// txs:     every scan made on this computer { ...transaction, export_id }

const NAME = 'koha-offlineplus';
const VERSION = 1;

let opening = null;

function req(r) {
  return new Promise((resolve, reject) => {
    r.onsuccess = () => resolve(r.result);
    r.onerror = () => reject(r.error);
  });
}

export function open() {
  opening ??= new Promise((resolve, reject) => {
    const r = indexedDB.open(NAME, VERSION);
    r.onupgradeneeded = () => {
      const db = r.result;
      if (!db.objectStoreNames.contains('exports')) db.createObjectStore('exports', { keyPath: 'export_id' });
      if (!db.objectStoreNames.contains('txs')) db.createObjectStore('txs', { keyPath: 'id' }).createIndex('export_id', 'export_id');
    };
    r.onsuccess = () => resolve(r.result);
    r.onerror = () => { opening = null; reject(r.error); };
    r.onblocked = () => { opening = null; reject(new Error('blocked')); };
  });
  return opening;
}

async function tx(stores, mode, fn) {
  const db = await open();
  const t = db.transaction(stores, mode);
  const done = new Promise((resolve, reject) => {
    t.oncomplete = resolve;
    t.onerror = () => reject(t.error);
    t.onabort = () => reject(t.error || new Error('aborted'));
  });
  const out = await fn(t);
  await done;
  return out;
}

// No id (nothing loaded yet) is not a valid IndexedDB key, so answer "no such file" without asking.
export const getExport = async (id) => (id ? tx(['exports'], 'readonly', (t) => req(t.objectStore('exports').get(id))) : undefined);
export const listExports = () => tx(['exports'], 'readonly', (t) => req(t.objectStore('exports').getAll()));
export const putExport = (row) => tx(['exports'], 'readwrite', (t) => req(t.objectStore('exports').put(row)));

export const txsFor = (exportId) =>
  tx(['txs'], 'readonly', (t) => req(t.objectStore('txs').index('export_id').getAll(exportId)));

export const addTx = (exportId, t0) =>
  tx(['txs'], 'readwrite', (t) => req(t.objectStore('txs').put({ ...t0, export_id: exportId })));

// Removes a file and every scan made from it.
export const deleteExport = (exportId) =>
  tx(['exports', 'txs'], 'readwrite', async (t) => {
    t.objectStore('exports').delete(exportId);
    const keys = await req(t.objectStore('txs').index('export_id').getAllKeys(exportId));
    for (const k of keys) t.objectStore('txs').delete(k);
  });

// Wipes the patron and item lists but keeps the scans, for files that expired before
// all their work was downloaded.
export const dropPayload = (exportId) =>
  tx(['exports'], 'readwrite', async (t) => {
    const row = await req(t.objectStore('exports').get(exportId));
    if (row) t.objectStore('exports').put({ ...row, payload: null });
  });

export const markDownloaded = (exportId, ids) =>
  tx(['exports'], 'readwrite', async (t) => {
    const row = await req(t.objectStore('exports').get(exportId));
    if (row) t.objectStore('exports').put({ ...row, downloaded: [...new Set([...(row.downloaded || []), ...ids])] });
  });
