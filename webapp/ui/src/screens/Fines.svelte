<script>
  import PatronFind from '../lib/PatronFind.svelte';
  import { app, getLedger, record } from '../lib/store.svelte.js';
  import { money, cents } from '../lib/circ.js';
  import { t, prettyDate, formatMoney } from '../lib/i18n.svelte.js';

  let card = $state('');
  let picked = $state({});      // charge id -> true
  let amount = $state('');
  let type = $state('');
  let note = $state('');
  let confirmOver = $state(false);
  let done = $state('');

  let patron = $derived.by(() => { app.version; return card ? getLedger().patron(card) : null; });
  let charges = $derived.by(() => { app.version; return card ? getLedger().charges(card) : []; });
  let types = $derived(getLedger().paymentTypes);
  let selected = $derived(charges.filter((c) => picked[c.id]).reduce((s, c) => s + c.left, 0));
  let owed = $derived(charges.reduce((s, c) => s + c.left, 0));
  // Staff may type a decimal comma (12,50), as most of Europe writes money.
  let typed = $derived(amount.trim().replace(',', '.'));
  let amountCents = $derived(cents(typed));
  let valid = $derived(/^\d+(\.\d{1,2})?$/.test(typed) && amountCents > 0 && !!type);
  const fmt = (c) => formatMoney(c, app.session.currency);

  function find(c) {
    card = c;
    done = '';
    confirmOver = false;
    const list = getLedger().charges(card);
    picked = Object.fromEntries(list.map((c) => [c.id, true]));
    amount = money(list.reduce((s, c) => s + c.left, 0));
    type = types[0]?.code || 'CASH';
  }

  function toggle(id) {
    picked = { ...picked, [id]: !picked[id] };
    const sum = charges.filter((c) => picked[c.id]).reduce((s, c) => s + c.left, 0);
    amount = money(sum);
  }

  function pay() {
    if (!valid) return;
    const over = amountCents > owed;
    if (over && !confirmOver) { confirmOver = true; return; }
    const ids = charges.filter((c) => picked[c.id]).map((c) => c.id);
    const warnings = [];
    if (over) warnings.push('payment_over_balance');
    if (!patron) warnings.push('unknown_patron');
    record({
      type: 'payment', cardnumber: card, amount: money(amountCents), payment_type: type,
      charge_ids: ids.length ? ids : undefined, note: note.trim() || undefined,
      warnings: warnings.length ? warnings : undefined, override: warnings.length ? true : undefined,
    });
    done = t('payment_recorded', { amount: fmt(amountCents), type: types.find((p) => p.code === type)?.description || type });
    note = '';
    confirmOver = false;
    const left = getLedger().charges(card);
    picked = Object.fromEntries(left.map((c) => [c.id, true]));
    amount = money(left.reduce((s, c) => s + c.left, 0));
  }
</script>

<div class="cols">
  <section class="panel wide">
    <PatronFind id="fcard" onpick={find} />

    {#if card}
      <div style="display:flex; flex-wrap:wrap; justify-content:space-between; align-items:flex-start; gap:12px">
        <div><div class="name">{patron?.display_name || t('card_title', { card })}</div>
          <div class="muted small">{patron ? t('card_category', { card, category: patron.category }) : t('patron_not_in_file')}</div></div>
        {#each patron?.blocks || [] as b}<span class="pill bad">{t(`block_${b}`)}</span>{/each}
      </div>
      <fieldset style="border:0; margin:0; padding:0">
        <legend style="font-weight:600; margin-bottom:6px">{t('outstanding')}</legend>
        {#each charges as c (c.id)}
          <label class="charge">
            <input type="checkbox" checked={!!picked[c.id]} onchange={() => toggle(c.id)} />
            <span style="flex:1"><strong>{c.description}</strong><span class="muted small" style="display:block">{t('charged_on', { date: prettyDate(c.date) })}{c.barcode ? ` · ${c.barcode}` : ''}</span></span>
            <span style="font-weight:600; white-space:nowrap">{fmt(c.left)}</span>
          </label>
        {:else}
          <p class="muted">{patron ? t('nothing_owed') : t('nothing_owed_in_file')}</p>
        {/each}
        {#if charges.length}
          <div class="total"><span>{t('selected')}</span><span>{fmt(selected)}</span></div>
        {/if}
      </fieldset>
    {/if}
  </section>

  <aside class="panel side">
    <h2>{t('record_payment')}</h2>
    <div><label class="big" for="amt">{t('amount')}</label>
      <input id="amt" class="field" style="font-size:24px" inputmode="decimal" bind:value={amount} disabled={!card} oninput={() => (confirmOver = false)} /></div>
    <div><span class="big">{t('paid_by')}</span>
      <div class="types">
        {#each types as t (t.code)}
          <button type="button" class="btn quiet" class:on={type === t.code} aria-pressed={type === t.code} disabled={!card} onclick={() => (type = t.code)}>{t.description}</button>
        {/each}
      </div></div>
    <div><label class="big" for="note">{t('note_optional')}</label>
      <input id="note" class="field" maxlength="255" placeholder={t('note_placeholder')} bind:value={note} disabled={!card} /></div>
    {#if confirmOver}<div class="note warn" role="alert">{t('warning_payment_over_balance')} {t('press_again')}</div>{/if}
    <button class="btn go" disabled={!card || !valid} onclick={pay}>{t('record_amount', { amount: fmt(valid ? amountCents : 0) })}</button>
    {#if done}<div class="note info" role="status">{done}</div>{/if}
    <p class="muted small" style="margin:0">{t('payments_note')}</p>
  </aside>
</div>

<style>
  .charge { display: flex; align-items: center; gap: 12px; padding: 12px 4px; border-bottom: 1px solid var(--line); min-height: 44px; cursor: pointer; }
  .charge input { width: 20px; height: 20px; accent-color: var(--green); }
  .total { display: flex; justify-content: space-between; padding: 14px 4px 0; font-weight: 700; font-size: 18px; }
  .types { display: grid; grid-template-columns: repeat(auto-fit, minmax(110px, 1fr)); gap: 8px; }
  .types .on { border: 2px solid var(--navy); background: #e7f0fc; }
</style>
