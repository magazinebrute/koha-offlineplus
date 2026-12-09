<script>
  import { app, getLedger, record } from '../lib/store.svelte.js';
  import { addDays, localYMD, prettyDate, money, checkoutWarnings, WARNING_TEXT, BLOCK_TEXT } from '../lib/circ.js';

  let cardInput = $state('');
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

  function findPatron(e) {
    e.preventDefault();
    const c = cardInput.trim();
    if (!c) return;
    card = c; cardInput = ''; accepted = false; done = []; confirm = null; message = '';
    setTimeout(() => (blocked && !accepted ? null : itemEl?.focus()));
  }

  function scanItem(e) {
    e.preventDefault();
    const b = itemInput.trim();
    if (!b) return;
    itemInput = '';
    message = '';
    if (!card) { message = 'Scan the patron card first.'; return; }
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
    done = [{ barcode, title: item?.title || 'Not in the file', author: item?.author, due, renew, warnings }, ...done];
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
    <form class="panel" onsubmit={findPatron}>
      <div>
        <label class="big" for="card">Patron card</label>
        <div class="scan">
          <input id="card" bind:this={cardEl} bind:value={cardInput} placeholder="Scan or type a card number" autocomplete="off" autofocus />
          <button class="btn">Find</button>
        </div>
      </div>
    </form>

    {#if card}
      <div class="panel">
        {#if patron}
          <div style="display:flex; justify-content:space-between; gap:12px; align-items:flex-start">
            <div><div class="name">{patron.display_name}</div><div class="muted small">Card {patron.cardnumber} · {patron.category}</div></div>
            {#if blocked}<span class="pill bad">Blocked</span>{:else}<span class="pill ok">Good to go</span>{/if}
          </div>
          <dl class="stats">
            <div><dt>Checked out</dt><dd>{current}</dd></div>
            <div><dt>Fines and fees</dt><dd>${money(balance)}</dd></div>
            <div><dt>Card expires</dt><dd style="font-size:18px">{patron.expiry_date ? prettyDate(patron.expiry_date) : 'Never'}</dd></div>
          </dl>
          {#if blocked}
            <div class="note bad" role="alert">
              <div>
                <strong>{patron.blocks.map((b) => BLOCK_TEXT[b] || b).join(', ')}.</strong>
                {#if !accepted}
                  Check with a supervisor before lending.
                  <div style="margin-top:8px"><button class="btn quiet" onclick={() => { accepted = true; setTimeout(() => itemEl?.focus()); }}>Lend anyway</button></div>
                {:else} Lending anyway; Koha will note it.{/if}
              </div>
            </div>
          {/if}
        {:else}
          <div class="name">Card {card}</div>
          <div class="note warn">This card is not in the file. It may be from another branch. You can still lend; Koha matches the card when the file is imported.</div>
        {/if}
      </div>
    {/if}
  </section>

  <section class="panel wide">
    <div style="display:flex; flex-wrap:wrap; justify-content:space-between; align-items:baseline; gap:8px">
      <h2>{patron ? `Checking out to ${patron.display_name}` : card ? `Checking out to card ${card}` : 'Check out'}</h2>
      <span class="muted small">Due {prettyDate(due)} ({app.settings.loanDays} days) · <a href="#settings" onclick={(e) => { e.preventDefault(); app.tab = 'finish'; }}>change</a></span>
    </div>
    <form onsubmit={scanItem}>
      <label class="big" for="item">Item barcode</label>
      <div class="scan">
        <input id="item" bind:this={itemEl} bind:value={itemInput} placeholder={card ? 'Scan an item' : 'Scan a patron card first'} autocomplete="off" disabled={!card || (blocked && !accepted) || !!confirm} />
        <button class="btn" disabled={!card || (blocked && !accepted) || !!confirm}>Add</button>
      </div>
    </form>
    {#if message}<div class="note bad" role="alert">{message}</div>{/if}

    {#if confirm}
      <div class="note warn" role="alert">
        <div>
          {#if confirm.renew}
            <strong>{confirm.barcode} is already checked out to this patron.</strong> Renew it until {prettyDate(due)}?
          {:else}
            <strong>{confirm.barcode}:</strong> {confirm.warnings.filter((w) => !['patron_blocked','unknown_patron'].includes(w)).map((w) => WARNING_TEXT[w]).join(' ')}
          {/if}
          <div style="display:flex; gap:8px; margin-top:10px; flex-wrap:wrap">
            <button class="btn" onclick={() => commit(confirm.barcode, confirm.warnings, confirm.renew)}>{confirm.renew ? 'Renew' : 'Check out anyway'}</button>
            <button class="btn quiet" onclick={() => { confirm = null; itemEl?.focus(); }}>Cancel</button>
          </div>
        </div>
      </div>
    {/if}

    <div class="scroll">
      <table>
        <thead><tr><th>Title</th><th>Barcode</th><th class="r">Due</th></tr></thead>
        <tbody>
          {#each done as d (d.barcode + d.due + d.renew)}
            <tr>
              <td><strong>{d.title}</strong>{#if d.author}<div class="muted small">{d.author}</div>{/if}
                {#if d.renew}<span class="pill ok">Renewed</span>{/if}{#if d.warnings.length}<span class="pill warn">Override</span>{/if}</td>
              <td>{d.barcode}</td>
              <td class="r">{prettyDate(d.due)}</td>
            </tr>
          {:else}
            <tr><td colspan="3" class="empty">Items you scan appear here.</td></tr>
          {/each}
        </tbody>
      </table>
    </div>
    <div class="row-end">
      <button class="btn quiet" disabled={!done.length} onclick={() => window.print()}>Print receipt</button>
      <button class="btn go" disabled={!card} onclick={nextPatron}>Done, next patron</button>
    </div>
  </section>
</div>

<div class="receipt">
  <h2>{app.session.branch.name}</h2>
  <p>{patron?.display_name || `Card ${card}`}<br />{new Date().toLocaleString()}</p>
  <table>
    <tbody>{#each done as d}<tr><td>{d.title}<br />{d.barcode}</td><td class="r">Due {prettyDate(d.due)}</td></tr>{/each}</tbody>
  </table>
  <p>Thank you!</p>
</div>
