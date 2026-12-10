// The interface language: picked from the browser, changeable in the header, remembered on
// this computer. Every screen gets its text through t('key', { vars }).

import { pickLanguage, lookup } from './i18n.js';

const files = import.meta.glob('../i18n/*.json', { eager: true, import: 'default' });
export const catalogues = Object.fromEntries(
  Object.entries(files).map(([path, cat]) => [path.match(/([^/]+)\.json$/)[1].toLowerCase(), cat]),
);

// For the language menu: English first, then the rest by their own names.
export const languages = Object.entries(catalogues)
  .map(([code, cat]) => ({ code, name: cat._language || code }))
  .sort((a, b) => (a.code === 'en' ? -1 : b.code === 'en' ? 1 : a.name.localeCompare(b.name)));

const KEY = 'kp-lang';

function saved() {
  try { return localStorage.getItem(KEY); } catch { return null; }
}

export const i18n = $state({
  lang: pickLanguage([saved(), ...(typeof navigator === 'undefined' ? [] : navigator.languages || [navigator.language])], Object.keys(catalogues)),
});

function apply() {
  if (typeof document === 'undefined') return;
  document.documentElement.lang = i18n.lang;
  document.documentElement.dir = catalogues[i18n.lang]?._dir === 'rtl' ? 'rtl' : 'ltr';
}
apply();

export function setLanguage(code) {
  if (!catalogues[code]) return;
  i18n.lang = code;
  try { localStorage.setItem(KEY, code); } catch { /* storage blocked */ }
  apply();
}

export function t(key, vars) {
  return lookup(catalogues, i18n.lang, key, vars);
}

// Dates and times in the chosen language. Reading i18n.lang keeps them reactive.
// If the browser has no date names for it (some trimmed browser builds lack Welsh, Gaelic or
// Irish), English is used rather than the computer's own language.
const locales = () => [i18n.lang, 'en'];
export function prettyDate(ymd) {
  if (!ymd) return '';
  const [y, m, d] = ymd.slice(0, 10).split('-').map(Number);
  return new Date(Date.UTC(y, m - 1, d)).toLocaleDateString(locales(), {
    weekday: 'short', month: 'short', day: 'numeric', timeZone: 'UTC',
  });
}

export function shortTime(date = new Date()) {
  return date.toLocaleTimeString(locales(), { hour: 'numeric', minute: '2-digit' });
}

export function dateTime(date = new Date()) {
  return date.toLocaleString(locales());
}

// The server answers in English. Messages staff can meet are translated here by their exact
// English text; anything else is shown as the server sent it.
const SERVER = {
  'Load a KohaPlus file to start.': 'srv_load_first',
  'Something went wrong on the server. Please try again.': 'srv_internal',
  'This file has expired. Export a fresh one from Koha.': 'srv_expired',
  'This file does not match the copy already loaded. Export a fresh one from Koha.': 'srv_mismatch',
  'The file looks compressed but could not be unpacked.': 'srv_gunzip',
  'This is not a KohaPlus file (it is not valid JSON).': 'srv_not_json',
  'This is a transactions file. Import it in Koha with the OfflinePlus plugin.': 'srv_is_transactions',
  'This is not a KohaPlus export file.': 'srv_not_export',
  'This file was made by a newer plugin. Please update OfflinePlus.': 'srv_newer',
  'Give this workstation a name first.': 'srv_name_workstation',
};

export function serverMessage(msg) {
  const key = SERVER[msg];
  return key ? t(key) : msg;
}
