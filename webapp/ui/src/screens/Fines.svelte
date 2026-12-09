<script>
  import { app, getLedger, record } from '../lib/store.svelte.js';
  import { money, cents, prettyDate, BLOCK_TEXT, WARNING_TEXT } from '../lib/circ.js';

  let cardInput = $state('');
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
  let amountCents = $derived(cents(amount));
  let valid = $derived(/^\d+(\.\d{1,2})?$/.test(amount.trim()) && amountCents > 0 && !!type);

  function find(e) {
    e.preventDefault();
    card = cardInput.trim();
    cardInput = '';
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
    done = `Recorded $${money(amountCents)} (${types.find((t) => t.code === type)?.description || type}).`;
    note = '';
    confirmOver = false;
    const left = getLedger().charges(card);
    picked = Object.fromEntries(left.map((c) => [c.id, true]));
    amount = money(left.reduce((s, c) => s + c.left, 0));
  }
</script>

<div class="cols">
  <section class="panel wide">
    <form onsubmit={find}>
      <label class="big" for="fcard">Patron card</label>
      <div class="scan">
        <input id="fcard" bind:value={cardInput} placeholder="Scan or type a card number" autocomplete="off" autofocus />
        <button class="btn">Find</button>
      </div>
    </form>

    {#if card}
      <div style="display:flex; flex-wrap:wrap; justify-content:space-between; align-items:flex-start; gap:12px">
        <div><div class="name">{patron?.display_name || `Card ${card}`}</div>
          <div class="muted small">{patron ? `Card ${card} · ${patron.category}` : 'Not in the file. Koha matches the card on import.'}</div></div>
        {#each patron?.blocks || [] as b}<span class="pill bad">{BLOCK_TEXT[b] || b}</span>{/each}
      </div>
      <fieldset style="border:0; margin:0; padding:0">
        <legend style="font-weight:600; margin-bottom:6px">Outstanding fines and fees</legend>
        {#each charges as c (c.id)}
          <label class="charge">
            <input type="checkbox" checked={!!picked[c.id]} onchange={() => toggle(c.id)} />
            <span style="flex:1"><strong>{c.description}</strong><span class="muted small" style="display:block">Charged {prettyDate(c.date)}{c.barcode ? ` · ${c.barcode}` : ''}</span></span>
            <span style="font-weight:600; white-space:nowrap">${money(c.left)}</span>
          </label>
        {:else}
          <p class="muted">Nothing owed{patron ? '' : ' that this file knows about'}.</p>
        {/each}
        {#if charges.length}
          <div class="total"><span>Selected</span><span>${money(selected)}</span></div>
        {/if}
      </fieldset>
    {/if}
  </section>

  <aside class="panel side">
    <h2>Record a payment</h2>
    <div><label class="big" for="amt">Amount</label>
      <input id="amt" class="field" style="font-size:24px" inputmode="decimal" bind:value={amount} disabled={!card} oninput={() => (confirmOver = false)} /></div>
    <div><span class="big">Paid by</span>
      <div class="types">
        {#each types as t (t.code)}
          <button type="button" class="btn quiet" class:on={type === t.code} aria-pressed={type === t.code} disabled={!card} onclick={() => (type = t.code)}>{t.description}</button>
        {/each}
      </div></div>
    <div><label class="big" for="note">Note (optional)</label>
      <input id="note" class="field" maxlength="255" placeholder="e.g. Paid by parent" bind:value={note} disabled={!card} /></div>
    {#if confirmOver}<div class="note warn" role="alert">{WARNING_TEXT.payment_over_balance} Press the button again to record it.</div>{/if}
    <button class="btn go" disabled={!card || !valid} onclick={pay}>Record ${valid ? money(amountCents) : '0.00'} payment</button>
    {#if done}<div class="note info" role="status">{done}</div>{/if}
    <p class="muted small" style="margin:0">Payments go back to Koha with everything else and are applied to the charges ticked here.</p>
  </aside>
</div>

<style>
  .charge { display: flex; align-items: center; gap: 12px; padding: 12px 4px; border-bottom: 1px solid var(--line); min-height: 44px; cursor: pointer; }
  .charge input { width: 20px; height: 20px; accent-color: var(--green); }
  .total { display: flex; justify-content: space-between; padding: 14px 4px 0; font-weight: 700; font-size: 18px; }
  .types { display: grid; grid-template-columns: repeat(auto-fit, minmax(110px, 1fr)); gap: 8px; }
  .types .on { border: 2px solid var(--navy); background: #e7f0fc; }
</style>
