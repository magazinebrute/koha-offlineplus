// Reading a KohaPlus export file in the browser: unpack, check, and describe it.
// Pure apart from the browser's built-in (De)CompressionStream; tested in exportfile.test.js.
// The same checks the server used to make before this data stayed on the computer.

export const EXPORT_FORMAT = 'kohaplus-export';
export const TX_FORMAT = 'kohaplus-transactions';
export const VERSION_MAX = 1;

// Longest a loaded file is kept in this browser, whatever its own expiry says.
export const MAX_KEEP_DAYS = 31;

// A problem with the file. `code` is an i18n key ("file_<code>") for staff.
export class FileError extends Error {
  constructor(code) {
    super(code);
    this.code = code;
  }
}

const UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i;
const SERIAL = /^kp-[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/;

async function pipe(bytes, stream) {
  return new Uint8Array(await new Response(new Blob([bytes]).stream().pipeThrough(stream)).arrayBuffer());
}

export const gzip = (bytes) => pipe(bytes, new CompressionStream('gzip'));
export const gunzip = (bytes) => pipe(bytes, new DecompressionStream('gzip'));

function isGzip(b) {
  return b.length > 2 && b[0] === 0x1f && b[1] === 0x8b;
}

const str = (v) => (typeof v === 'string' && v.trim() ? v : null);
const time = (v) => {
  const ms = str(v) && v.includes('T') ? Date.parse(v) : NaN;
  return Number.isNaN(ms) ? null : ms;
};

// Unpacks and checks an export. Returns { session, doc }: `doc` is the export without its
// access key, `session` the small summary the screens use.
export async function readExport(bytes, now = Date.now()) {
  let plain = bytes instanceof Uint8Array ? bytes : new Uint8Array(bytes);
  if (isGzip(plain)) {
    try { plain = await gunzip(plain); } catch { throw new FileError('gunzip'); }
  }
  let doc;
  try { doc = JSON.parse(new TextDecoder().decode(plain)); } catch { throw new FileError('not_json'); }
  if (!doc || typeof doc !== 'object') throw new FileError('not_export');
  if (doc.format === TX_FORMAT) throw new FileError('is_transactions');
  if (doc.format !== EXPORT_FORMAT) throw new FileError('not_export');
  if ((Number(doc.version) || 0) > VERSION_MAX) throw new FileError('newer');
  if (!str(doc.serial) || !SERIAL.test(doc.serial)) throw new FileError('invalid');
  if (!str(doc.export_id) || !UUID.test(doc.export_id)) throw new FileError('invalid');
  const created = time(doc.created_at);
  const expires = time(doc.expires_at);
  if (created === null || expires === null) throw new FileError('invalid');
  const code = str(doc.branch?.code);
  if (!code) throw new FileError('invalid');
  if (!Array.isArray(doc.patrons) || !Array.isArray(doc.items)) throw new FileError('invalid');

  const keepUntil = Math.min(expires, created + MAX_KEEP_DAYS * 86400000);
  if (keepUntil <= now) throw new FileError('expired');

  const { access_key: _key, ...clean } = doc;
  const session = {
    export_id: doc.export_id.toLowerCase(),
    serial: doc.serial,
    branch: { code, name: str(doc.branch.name) || code },
    library_name: str(doc.library_name) || str(doc.branch.name) || code,
    timezone: str(doc.timezone) || 'UTC',
    // ISO 4217, from Koha's active currency. Optional: older plugins don't send it.
    currency: /^[A-Z]{3}$/.test(str(doc.currency) || '') ? doc.currency : null,
    created_at: new Date(created).toISOString(),
    expires_at: new Date(keepUntil).toISOString(),
    counts: { patrons: doc.patrons.length, items: doc.items.length },
  };
  return { session, doc: clean };
}
