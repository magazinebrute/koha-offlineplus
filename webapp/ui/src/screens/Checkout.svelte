<script>
  import { app, getLedger, record } from '../lib/store.svelte.js';
  import PatronFind from '../lib/PatronFind.svelte';
  import { addDays, localYMD, checkoutWarnings } from '../lib/circ.js';
  import { t, prettyDate, dateTime, formatMoney } from '../lib/i18n.svelte.js';

  let itemInput = $state('');
  let card = $state('');          // current patron card
  let accepted = $state(false);   // staff chose to go ahead despite a patron block
  let confirm = $state(null);     // { barcode, warnings, renew }
  let message = $state('');
  let done = $state([]);          // checkouts for this patron in this visit
  let itemEl = $state();
  let cardEl = $state();

  let patron = $derived.by(() => { app.version; return card ? getLedger().patron(card) : null; });
  let balance = $derived.by(() => { app.version; return card ? getLedger().balance(card) : 0; });
  let current = $derived.by(() => { app.version; return card ? getLedger().checkoutCount(card) : 0; });
  let due = $derived(addDays(localYMD(), Number(app.settings.loanDays) || 14));
  let blocked = $derived(!!patron?.blocks?.length);

  function findPatron(c) {
    card = c; accepted = false; done = []; confirm = null; message = '';
    setTimeout(() => (blocked && !accepted ? null : itemEl?.focus()));
  }

  function scanItem(e) {
    e.preventDefault();
    const b = itemInput.trim();
    if (!b) return;
    itemInput = '';
    message = '';
    if (!card) { message = t('find_patron_first'); return; }
    const item = getLedger().item(b);
    if (item?.checked_out_to === card) { confirm = { barcode: b, warnings: [], renew: true }; return; }
    const warnings = checkoutWarnings(getLedger(), card, b);
    const needsOk = warnings.filter((w) => !['patron_blocked', 'unknown_patron'].includes(w));
    if (needsOk.length) { confirm = { barcode: b, warnings }; return; }
    commit(b, warnings);
  }

  function commit(barcode, warnings, renew = false) {
    const item = getLedger().item(barcode);
    record({
      type: renew ? 'renew' : 'checkout', cardnumber: card, barcode, due_date: due,
      override: warnings.length ? true : undefined, warnings: warnings.length ? warnings : undefined,
    });
    done = [{ barcode, title: item?.title || t('not_in_file'), author: item?.author, due, renew, warnings }, ...done];
    confirm = null;
    itemEl?.focus();
  }

  function nextPatron() {
    card = ''; done = []; confirm = null; message = ''; accepted = false;
    cardEl?.focus();
  }
</script>

<div class="cols">
  <section class="side">
    <div class="panel"><PatronFind id="card" bind:inputEl={cardEl} onpick={findPatron} /></div>

    {#if card}
      <div class="panel">
        {#if patron}
          <div style="display:flex; justify-content:space-between; gap:12px; align-items:flex-start">
            <div><div class="name">{patron.display_name}</div><div class="muted small">{t('card_category', { card: patron.cardnumber, category: patron.category })}</div></div>
            {#if blocked}<span class="pill bad">{t('blocked')}</span>{:else}<span class="pill ok">{t('good_to_go')}</span>{/if}
          </div>
          <dl class="stats">
            <div><dt>{t('stat_checked_out')}</dt><dd>{current}</dd></div>
            <div><dt>{t('tab_fines')}</dt><dd>{formatMoney(balance, app.session.currency)}</dd></div>
            <div><dt>{t('card_expires')}</dt><dd style="font-size:18px">{patron.expiry_date ? prettyDate(patron.expiry_date) : t('never')}</dd></div>
          </dl>
          {#if blocked}
            <div class="note bad" role="alert">
              <div>
                <strong>{patron.blocks.map((b) => t(`block_${b}`)).join(', ')}.</strong>
                {#if !accepted}
                  {t('check_supervisor')}
                  <div style="margin-top:8px"><button class="btn quiet" onclick={() => { accepted = true; setTimeout(() => itemEl?.focus()); }}>{t('lend_anyway')}</button></div>
                {:else} {t('lending_anyway')}{/if}
              </div>
            </div>
          {/if}
        {:else}
          <div class="name">{t('card_title', { card })}</div>
          <div class="note warn">{t('card_not_in_file')}</div>
        {/if}
      </div>
    {/if}
  </section>

  <section class="panel wide">
    <div style="display:flex; flex-wrap:wrap; justify-content:space-between; align-items:baseline; gap:8px">
      <h2>{patron ? t('checking_out_to', { name: patron.display_name }) : card ? t('checking_out_to_card', { card }) : t('tab_checkout')}</h2>
      <span class="muted small">{t('due_days', { date: prettyDate(due), days: app.settings.loanDays })} · <a href="#settings" onclick={(e) => { e.preventDefault(); app.tab = 'finish'; }}>{t('change')}</a></span>
    </div>
    <form onsubmit={scanItem}>
      <label class="big" for="item">{t('item_barcode')}</label>
      <div class="scan">
        <input id="item" bind:this={itemEl} bind:value={itemInput} placeholder={card ? t('scan_item') : t('find_patron_placeholder')} autocomplete="off" disabled={!card || (blocked && !accepted) || !!confirm} />
        <button class="btn" disabled={!card || (blocked && !accepted) || !!confirm}>{t('add')}</button>
      </div>
    </form>
    {#if message}<div class="note bad" role="alert">{message}</div>{/if}

    {#if confirm}
      <div class="note warn" role="alert">
        <div>
          {#if confirm.renew}
            <strong>{t('already_out_to_patron', { barcode: confirm.barcode })}</strong> {t('renew_until', { date: prettyDate(due) })}
          {:else}
            <strong>{confirm.barcode}:</strong> {confirm.warnings.filter((w) => !['patron_blocked','unknown_patron'].includes(w)).map((w) => t(`warning_${w}`)).join(' ')}
          {/if}
          <div style="display:flex; gap:8px; margin-top:10px; flex-wrap:wrap">
            <button class="btn" onclick={() => commit(confirm.barcode, confirm.warnings, confirm.renew)}>{confirm.renew ? t('renew') : t('checkout_anyway')}</button>
            <button class="btn quiet" onclick={() => { confirm = null; itemEl?.focus(); }}>{t('cancel')}</button>
          </div>
        </div>
      </div>
    {/if}

    <div class="scroll">
      <table>
        <thead><tr><th>{t('col_title')}</th><th>{t('col_barcode')}</th><th class="r">{t('col_due')}</th></tr></thead>
        <tbody>
          {#each done as d (d.barcode + d.due + d.renew)}
            <tr>
              <td><strong>{d.title}</strong>{#if d.author}<div class="muted small">{d.author}</div>{/if}
                {#if d.renew}<span class="pill ok">{t('renewed')}</span>{/if}{#if d.warnings.length}<span class="pill warn">{t('override')}</span>{/if}</td>
              <td>{d.barcode}</td>
              <td class="r">{prettyDate(d.due)}</td>
            </tr>
          {:else}
            <tr><td colspan="3" class="empty">{t('checkout_empty')}</td></tr>
          {/each}
        </tbody>
      </table>
    </div>
    <div class="row-end">
      <button class="btn quiet" disabled={!done.length} onclick={() => window.print()}>{t('print_receipt')}</button>
      <button class="btn go" disabled={!card} onclick={nextPatron}>{t('next_patron')}</button>
    </div>
  </section>
</div>

<div class="receipt">
  <h2>{app.session.branch.name}</h2>
  <p>{patron?.display_name || t('card_title', { card })}<br />{dateTime()}</p>
  <table>
    <tbody>{#each done as d}<tr><td>{d.title}<br />{d.barcode}</td><td class="r">{t('due_date', { date: prettyDate(d.due) })}</td></tr>{/each}</tbody>
  </table>
  <p>{t('thank_you')}</p>
</div>
