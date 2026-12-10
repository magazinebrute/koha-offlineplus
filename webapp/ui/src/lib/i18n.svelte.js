// The interface language: picked from the browser, changeable in the header, remembered on
// this computer. Every screen gets its text through t('key', { vars }).

import { pickLanguage, lookup, formatAmount } from './i18n.js';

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
// The browser's own regional tag goes first when it is the same language, so English in the UK
// gets "Fri 20 Nov" and "£", and French in Canada gets Canadian formats.
const regional = typeof navigator === 'undefined' ? [] : navigator.languages || [navigator.language];
const locales = () => [...regional.filter((tag) => String(tag).toLowerCase().split('-')[0] === i18n.lang), i18n.lang, 'en'];
export function prettyDate(ymd) {
  if (!ymd) return '';
  const [y, m, d] = ymd.slice(0, 10).split('-').map(Number);
  return new Date(Date.UTC(y, m - 1, d)).toLocaleDateString(locales(), {
    weekday: 'short', month: 'short', day: 'numeric', timeZone: 'UTC',
  });
}

// Money for people, from cents: "£12.50" in English, "12,50 €" in French. The currency comes
// from the export file (Koha's active currency); without one, the amount has no sign.
export function formatMoney(cents, currency) {
  return formatAmount(cents, currency, locales());
}

export function shortTime(date = new Date()) {
  return date.toLocaleTimeString(locales(), { hour: 'numeric', minute: '2-digit' });
}

export function dateTime(date = new Date()) {
  return date.toLocaleString(locales());
}
