// Pure translation helpers, shared by i18n.svelte.js and tested in i18n.test.js.
//
// Catalogues are flat JSON objects, one per language, in src/i18n/<code>.json. en.json has
// every key; other languages may leave keys out and English fills the gaps. "{name}" in a
// string is a placeholder. The Koha plugin uses the same format for its own strings.

// The best shipped catalogue for a list of wanted language tags, e.g. ['fr-CA', 'en-GB'].
// Tries each tag, then its base language ("fr-CA" -> "fr"); English if nothing matches.
export function pickLanguage(wanted, available) {
  const have = new Set(available.map((c) => c.toLowerCase()));
  for (const tag of wanted) {
    if (!tag) continue;
    let code = String(tag).toLowerCase().replace(/_/g, '-');
    while (code) {
      if (have.has(code)) return code;
      code = code.includes('-') ? code.slice(0, code.lastIndexOf('-')) : '';
    }
  }
  return 'en';
}

export function fill(s, vars = {}) {
  return String(s).replace(/\{(\w+)\}/g, (m, k) => (k in vars ? String(vars[k] ?? '') : m));
}

// Looks a key up in one language, falling back to English, then to the key itself.
export function lookup(catalogues, code, key, vars) {
  const own = catalogues[code]?.[key];
  return fill(own || catalogues.en?.[key] || key, vars);
}

// Cents as money in the given locales: formatAmount(1250, 'GBP', ['en']) -> "£12.50",
// formatAmount(1250, 'EUR', ['fr']) -> "12,50 €". No currency, or an unknown one: no sign.
export function formatAmount(cents, currency, locales) {
  const n = (Number(cents) || 0) / 100;
  if (currency) {
    try { return new Intl.NumberFormat(locales, { style: 'currency', currency }).format(n); } catch { /* unknown code */ }
  }
  return new Intl.NumberFormat(locales, { minimumFractionDigits: 2, maximumFractionDigits: 2 }).format(n);
}
