<script>
  import { i18n, languages, setLanguage, t } from './i18n.svelte.js';

  let { dark = false } = $props();
</script>

{#if languages.length > 1}
  <label class="lang" class:dark>
    <span class="sr-only">{t('language')}</span>
    <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" aria-hidden="true"><circle cx="12" cy="12" r="9"/><path d="M3 12h18M12 3c2.5 2.5 3.5 5.5 3.5 9s-1 6.5-3.5 9c-2.5-2.5-3.5-5.5-3.5-9s1-6.5 3.5-9z"/></svg>
    <select value={i18n.lang} onchange={(e) => setLanguage(e.currentTarget.value)}>
      {#each languages as l (l.code)}<option value={l.code}>{l.name}</option>{/each}
    </select>
  </label>
{/if}

<style>
  .lang { display: inline-flex; align-items: center; gap: 6px; color: var(--navy); }
  .lang.dark { color: #d4deeb; }
  select { border: 1px solid var(--line); border-radius: 8px; padding: 6px 8px; background: #fff; color: var(--ink); font-size: 14px; min-height: 36px; }
  .dark select { background: rgba(255,255,255,.1); color: #fff; border-color: rgba(255,255,255,.25); }
  .dark select option { color: var(--ink); }
</style>
