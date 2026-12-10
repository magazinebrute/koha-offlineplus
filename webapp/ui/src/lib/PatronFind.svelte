<script>
  import { app, getLedger } from './store.svelte.js';
  import { t, formatMoney } from './i18n.svelte.js';
  import { cents } from './circ.js';

  let { id, onpick, inputEl = $bindable() } = $props();
  let value = $state('');
  let matches = $state([]);
  let message = $state('');

  function submit(e) {
    e.preventDefault();
    const r = getLedger().lookup(value);
    message = ''; matches = [];
    if (r.kind === 'card') { value = ''; onpick(r.card); }
    else if (r.kind === 'pick') matches = r.matches;
    else if (r.kind === 'none') message = t('no_match', { query: r.query });
  }

  function pick(card) { value = ''; matches = []; onpick(card); }
</script>

<form onsubmit={submit}>
  <div>
    <label class="big" for={id}>{t('patron')}</label>
    <div class="scan">
      <input {id} bind:this={inputEl} bind:value placeholder={t('patron_placeholder')} autocomplete="off" autofocus />
      <button class="btn">{t('find')}</button>
    </div>
  </div>
  {#if message}<div class="note warn" role="alert">{message}</div>{/if}
  {#if matches.length}
    <div class="muted small" style="margin-top:10px">{matches.length === 25 ? t('first_25') : t('n_matches', { count: matches.length })}</div>
    <ul class="picks">
      {#each matches as p (p.cardnumber)}
        <li><button type="button" onclick={() => pick(p.cardnumber)}>
          <strong>{p.display_name}</strong>
          <span class="muted small">{t('card_category', { card: p.cardnumber, category: p.category })}{#if p.blocks?.length} · {t('blocked')}{/if}{#if Number(p.fines_total) > 0} · {t('owes', { amount: formatMoney(cents(p.fines_total), app.session?.currency) })}{/if}</span>
        </button></li>
      {/each}
    </ul>
  {/if}
</form>
