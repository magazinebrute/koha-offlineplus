<script>
  import { app, getLedger, record } from '../lib/store.svelte.js';
  import { t, shortTime, formatMoney } from '../lib/i18n.svelte.js';

  let input = $state('');
  let returned = $state([]);
  let alert = $state(null);

  let mine = $derived.by(() => {
    app.version;
    const s = { checkout: 0, return: 0, renew: 0, payment: 0, cents: 0, overrides: 0 };
    for (const t of getLedger().txs) {
      if (t.workstation?.id !== app.workstation.id) continue;
      s[t.type]++;
      if (t.type === 'payment') s.cents += Math.round(parseFloat(t.amount) * 100);
      if (t.override) s.overrides++;
    }
    return s;
  });

  function nameFor(card) {
    if (!card) return null;
    return getLedger().patron(card)?.display_name || t('card_lower', { card });
  }

  function checkIn(e) {
    e.preventDefault();
    const b = input.trim();
    if (!b) return;
    input = '';
    const l = getLedger();
    const before = l.item(b);
    record({ type: 'return', barcode: b, warnings: before ? undefined : ['unknown_barcode'] });
    const holdFor = before?.hold_for;
    alert = holdFor ? { title: before.title, who: nameFor(holdFor), card: holdFor } : null;
    returned = [{ barcode: b, title: before?.title || t('not_in_file'), was: nameFor(before?.checked_out_to), known: !!before,
      time: shortTime() }, ...returned];
  }
</script>

<div class="cols">
  <section class="panel wide">
    <h2>{t('tab_checkin')}</h2>
    <form onsubmit={checkIn}>
      <label class="big" for="ret">{t('item_barcode')}</label>
      <div class="scan">
        <input id="ret" bind:value={input} placeholder={t('checkin_placeholder')} autocomplete="off" autofocus />
        <button class="btn">{t('checkin_button')}</button>
      </div>
    </form>
    {#if alert}
      <div class="note info" role="alert"><strong>{t('hold_shelf')}</strong>&nbsp;{t('hold_waiting', { title: alert.title, who: alert.who })}</div>
    {/if}
    <div class="scroll">
      <table>
        <thead><tr><th>{t('col_title')}</th><th>{t('col_barcode')}</th><th>{t('col_was_out_to')}</th><th class="r">{t('col_time')}</th></tr></thead>
        <tbody>
          {#each returned as r, i (i + r.barcode)}
            <tr><td><strong>{r.title}</strong></td><td>{r.barcode}</td>
              <td>{#if r.was}{r.was}{:else if !r.known}<span style="color:var(--amber)">{t('not_in_this_file')}</span>{:else}<span class="muted">{t('not_checked_out')}</span>{/if}</td>
              <td class="r">{r.time}</td></tr>
          {:else}
            <tr><td colspan="4" class="empty">{t('checkin_empty')}</td></tr>
          {/each}
        </tbody>
      </table>
    </div>
  </section>

  <aside class="panel side">
    <strong>{t('on_this_workstation')}</strong>
    <dl class="stats">
      <div><dt>{t('stat_checked_out')}</dt><dd>{mine.checkout}</dd></div>
      <div><dt>{t('stat_checked_in')}</dt><dd>{mine.return}</dd></div>
      <div><dt>{t('stat_payments')}</dt><dd>{formatMoney(mine.cents, app.session.currency)}</dd></div>
      <div><dt>{t('stat_overrides')}</dt><dd style="color:var(--amber)">{mine.overrides}</dd></div>
    </dl>
    <p class="muted small" style="margin:0">{t('saved_locally')}</p>
  </aside>
</div>
